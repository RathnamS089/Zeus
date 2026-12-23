//! Muse's name and picture.
//!
//! Muse has no contact card and no profile picture to look up. WhatsApp hands
//! every client the ones it starts with in a server setting, and Muse sends
//! its own as a message no one sees when the person renames it or changes its
//! look. Its own win from then on, the newest one by its time.

use super::*;
use crate::model::MUSE;
use whatsapp_rust::download::DownloadLimits;
use whatsapp_rust::{HatchIdentityUpdate, HatchSecureMedia, parse_hatch_identity_update};

/// Archive marker: the time (ms) of the newest identity Muse sent.
const IDENTITY_AT: &str = "muse_identity_at";
/// Archive marker: the cached picture is the one Muse sent, which the server
/// setting must not replace.
const OWN_PICTURE: &str = "muse_own_picture";
/// The largest picture accepted, in bytes.
const PICTURE_LIMIT: u64 = 5 * 1024 * 1024;

impl Worker {
    /// Takes an identity Muse sent, when `base` carries one. Returns whether
    /// it was one of Muse's messages about itself, which are never shown.
    pub(super) fn ingest_muse_identity(&mut self, base: &wa::Message) -> bool {
        use wa::message::protocol_message::Type;
        let Some(protocol) = base
            .protocol_message
            .as_option()
            .filter(|protocol| protocol.r#type == Some(Type::AI_METADATA_OPERATION))
        else {
            return false;
        };
        let Some(sync) = protocol
            .ai_metadata_operation
            .as_option()
            .and_then(|operation| operation.hatch_metadata_sync.as_option())
        else {
            return true;
        };
        match parse_hatch_identity_update(
            sync.data.as_deref().unwrap_or_default(),
            sync.timestamp_ms,
        ) {
            Ok(Some(identity)) => self.muse_identity(identity),
            Ok(None) => {}
            Err(_) => log::debug!("could not read a Muse identity"),
        }
        true
    }

    fn muse_identity(&mut self, identity: HatchIdentityUpdate) {
        let at = identity.timestamp_ms.unwrap_or_default();
        let newest = self
            .archive
            .meta(IDENTITY_AT)
            .ok()
            .flatten()
            .and_then(|at| at.parse::<i64>().ok());
        if newest.is_some_and(|newest| at < newest) {
            return;
        }
        let _ = self.archive.set_meta(IDENTITY_AT, &at.to_string());
        if let Some(name) = identity.name {
            self.name_muse(&name);
        }
        if let Some(picture) = identity.secure_image {
            self.fetch_muse_own_picture(picture, at);
        }
    }

    /// Files the name Muse goes by, as the phone's name for it.
    fn name_muse(&mut self, name: &str) {
        let name = name.trim();
        if name.is_empty() {
            return;
        }
        let Some(contact) = self.contacts.edit(MUSE, |contact| {
            if contact.full_name.as_deref() == Some(name) {
                return None;
            }
            Arc::make_mut(contact).full_name = Some(name.to_owned());
            Some(Arc::clone(contact))
        }) else {
            return;
        };
        if let Err(error) = self.archive.upsert_contact(&contact) {
            log::warn!("could not save Muse's name: {error}");
        }
        self.emit(Event::Contacts(vec![contact]));
        self.refresh_chat_name(MUSE);
    }

    /// The name from the server setting, until Muse has sent its own.
    pub(super) fn muse_default_name(&mut self, name: &str) {
        if matches!(self.archive.meta(IDENTITY_AT), Ok(None)) {
            self.name_muse(name);
        }
    }

    fn fetch_muse_own_picture(&mut self, picture: HatchSecureMedia, at: i64) {
        if picture
            .file_length
            .is_none_or(|length| length == 0 || length > PICTURE_LIMIT)
        {
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        let commands = self.commands.clone();
        tokio::spawn(async move {
            // It is sent once, so a dropped connection gets another try.
            for wait in [0, 5, 30] {
                tokio::time::sleep(std::time::Duration::from_secs(wait)).await;
                let limits = DownloadLimits::new(PICTURE_LIMIT + 1024, PICTURE_LIMIT);
                if let Ok(bytes) = client.download(&picture, limits).await {
                    let _ = commands.send(Command::MusePicture { at, bytes });
                    return;
                }
            }
            log::warn!("could not download Muse's picture");
        });
    }

    /// Shows the picture Muse sent, unless a newer identity came meanwhile.
    pub(super) fn muse_picture(&mut self, at: i64, bytes: Vec<u8>) {
        if self.archive.meta(IDENTITY_AT).ok().flatten() != Some(at.to_string())
            || image::guess_format(&bytes).is_err()
        {
            return;
        }
        let _ = self.archive.set_meta(OWN_PICTURE, "1");
        self.show_sent_picture(MUSE.to_owned(), bytes);
    }

    /// Shows the picture Muse starts with (`None` if there is none), unless
    /// Muse's own arrived while it was fetched.
    pub(super) fn muse_default_picture(&mut self, full: bool, fetched: Option<PathBuf>) {
        let id = MUSE.to_owned();
        let path = self.avatar_file(&id, full);
        if self.archive.meta(OWN_PICTURE).ok().flatten().is_some() && path.exists() {
            if let Some(fetched) = fetched {
                let _ = std::fs::remove_file(fetched);
            }
            return;
        }
        let shown = match fetched {
            Some(fetched) if std::fs::rename(&fetched, &path).is_ok() => Some(path),
            Some(fetched) => {
                let _ = std::fs::remove_file(fetched);
                *self.pending_avatars.entry((id, full)).or_insert(0) += 1;
                return;
            }
            None => {
                let _ = std::fs::remove_file(path);
                None
            }
        };
        self.emit(Event::Avatar {
            id,
            full,
            path: shown,
        });
    }

    /// Fetches the picture Muse starts with, once the server settings are in.
    /// One that Muse sent stays however old it is: nothing sends it again.
    pub(super) fn fetch_muse_avatar(&mut self, full: bool) {
        use crate::avatars::OnDisk;
        let id = MUSE.to_owned();
        let path = self.avatar_file(&id, full);
        if self.archive.meta(OWN_PICTURE).ok().flatten().is_some()
            && let OnDisk::Stale(path) = crate::avatars::on_disk(path.clone())
        {
            self.emit(Event::Avatar {
                id,
                full,
                path: Some(path),
            });
            return;
        }
        let Some(client) = self
            .client
            .clone()
            .filter(|client| client.is_socket_connected())
        else {
            self.pending_avatars.entry((id, full)).or_insert(0);
            return;
        };
        let commands = self.commands.clone();
        let gate = self.avatar_gate.clone();
        tokio::spawn(async move {
            // Without a profile the settings may still be on their way.
            let Some(profile) = client.bots().hatch_profile().await else {
                let _ = commands.send(Command::AvatarFailed { id, full });
                return;
            };
            if let Some(name) = profile.name {
                let _ = commands.send(Command::MuseDefaultName(name));
            }
            let fetched = match profile.profile_thumb {
                Some(url) if url.starts_with("https://") => {
                    // Beside the real one: Muse's own may arrive meanwhile.
                    download_avatar(&gate, url, path.with_extension("default"))
                        .await
                        .map(Some)
                }
                _ => Ok(None),
            };
            let _ = commands.send(match fetched {
                Ok(path) => Command::MuseDefaultPicture { full, path },
                Err(error) => {
                    log::debug!("no Muse picture yet: {error}");
                    Command::AvatarFailed { id, full }
                }
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::super::receipt_tests::worker;
    use super::*;

    fn identity(json: &str) -> wa::Message {
        let mut message = wa::Message::default();
        let protocol = message.protocol_message.get_or_insert_default();
        protocol.r#type = Some(wa::message::protocol_message::Type::AI_METADATA_OPERATION);
        let operation = protocol.ai_metadata_operation.get_or_insert_default();
        operation.hatch_metadata_sync.get_or_insert_default().data = Some(json.as_bytes().to_vec());
        message
    }

    fn named(name: &str, at: i64) -> wa::Message {
        identity(&format!(
            r#"{{"version":1,"type":"event","payload":{{"event":"identity.updated",
                "ts_ms":{at},"payload":{{"name":"{name}"}}}}}}"#
        ))
    }

    #[test]
    fn muse_goes_by_the_newest_name_it_sent() {
        let (mut worker, _events, _inbox, _wa) = worker();
        worker.archive.ensure_chat(MUSE, "Muse").unwrap();
        let name = |worker: &Worker| worker.archive.chat(MUSE).unwrap().unwrap().name;
        worker.muse_default_name("Muse Spark");
        assert_eq!(name(&worker), "Muse Spark");
        assert!(worker.ingest_muse_identity(&named("Clio", 200)));
        assert_eq!(name(&worker), "Clio");
        // Neither an older name nor the default comes back.
        assert!(worker.ingest_muse_identity(&named("Erato", 100)));
        worker.muse_default_name("Muse Spark");
        assert_eq!(name(&worker), "Clio");
        // Anything else about itself changes nothing and is not a message.
        assert!(worker.ingest_muse_identity(&identity("not json")));
        assert!(!worker.ingest_muse_identity(&wa::Message::text("hello")));
        assert_eq!(name(&worker), "Clio");
    }

    #[test]
    fn a_picture_muse_sent_is_kept_and_an_overtaken_one_is_not_shown() {
        let (mut worker, events, _inbox, _wa) = worker();
        let picture = encode_jpeg(&image::DynamicImage::new_rgb8(8, 8), 80).unwrap();
        worker.ingest_muse_identity(&named("Clio", 200));
        worker.muse_picture(100, picture.clone());
        worker.muse_picture(200, b"not a picture".to_vec());
        let path = worker.avatar_file(MUSE, false);
        assert!(!path.exists());
        worker.muse_picture(200, picture);
        assert!(path.exists());

        // The default, fetched meanwhile, does not take its place.
        let kept = std::fs::read(&path).unwrap();
        let default = path.with_extension("default");
        std::fs::write(&default, b"default").unwrap();
        worker.muse_default_picture(false, Some(default.clone()));
        worker.muse_default_picture(false, None);
        assert_eq!(std::fs::read(&path).unwrap(), kept);
        assert!(!default.exists());

        // It outlives the cache's age: the default would replace it.
        crate::avatars::expire(&path);
        while events.try_recv().is_ok() {}
        worker.fetch_avatar(MUSE.to_owned(), false);
        assert!(matches!(
            events.try_recv().unwrap(),
            Event::Avatar { path: Some(shown), full: false, .. } if shown == path
        ));
        assert!(worker.pending_avatars.is_empty());
    }
}
