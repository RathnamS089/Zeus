//! The key Muse's replies open with, for links made before Zeus kept it.
//!
//! Muse answers with messages locked by a root secret, which the phone shares
//! with linked devices through the RegularHigh app-state collection and says
//! only once. A computer linked before the protocol library knew the secret
//! has read past it: our own questions still arrive, but every reply is a
//! "Message on your phone". Rebuilding RegularHigh once from a snapshot brings
//! the secret, and the phone's copy of the chat's latest messages then
//! replaces the placeholders. A new link receives it with its first sync, and
//! an account without a Muse chat never asks.

use super::*;
use crate::model::MUSE;

/// Archive marker: the phone's root secret for Muse was replayed.
const MUSE_RECOVERED: &str = "muse_secret_recovered_v1";

#[derive(Default)]
pub(super) struct MuseRecovery {
    recovered: bool,
    /// Asked on this connection. A failed replay waits for the next one: each
    /// makes the phone rebuild the collection, and it shows an alert for that.
    asked: bool,
}

impl MuseRecovery {
    pub(super) fn at_start(archive: &Archive) -> Self {
        let recovered = archive.meta(MUSE_RECOVERED).ok().flatten().as_deref() == Some("complete")
            || (archive.chats().is_ok_and(|chats| chats.is_empty())
                && archive.set_meta(MUSE_RECOVERED, "complete").is_ok());
        Self {
            recovered,
            asked: false,
        }
    }

    pub(super) fn connected(&mut self) {
        self.asked = false;
    }

    fn due(&self, archive: &Archive) -> bool {
        !self.recovered && !self.asked && matches!(archive.chat(MUSE), Ok(Some(_)))
    }
}

impl Worker {
    /// Replays the phone's root secret for Muse once, when there is a chat
    /// with it.
    pub(super) fn recover_muse(&mut self) {
        if !matches!(self.status, LinkStatus::Connected) || !self.muse.due(&self.archive) {
            return;
        }
        let Some(client) = self.client.clone() else {
            return;
        };
        self.muse.asked = true;
        log::info!("reading the key for Muse's replies from the phone");
        let commands = self.commands.clone();
        tokio::spawn(async move {
            use whatsapp_rust::WAPatchName;
            let complete = match client
                .resync_app_state(
                    [WAPatchName::RegularHigh],
                    whatsapp_rust::AppStateResyncMode::Snapshot,
                )
                .await
            {
                Ok(report) => report.synced.contains(&WAPatchName::RegularHigh),
                Err(error) => {
                    log::warn!("could not read the key for Muse's replies: {error}");
                    false
                }
            };
            let _ = commands.send(Command::MuseRecovered { complete });
        });
    }

    /// The replay finished, or waits for the next connection. The replies
    /// already here as placeholders cannot be opened any more, so the phone is
    /// asked for its copy of the latest messages.
    pub(super) fn muse_recovered(&mut self, complete: bool) {
        if !complete {
            log::warn!("the key for Muse's replies was not read; retrying on the next connection");
            return;
        }
        self.muse.recovered = true;
        if let Err(error) = self.archive.set_meta(MUSE_RECOVERED, "complete") {
            log::warn!("could not record the Muse key replay: {error}");
        }
        if !self.pending_older.contains_key(MUSE) {
            let now = crate::util::now();
            self.request_history(MUSE.to_owned(), String::new(), false, now, false, false);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::receipt_tests::{PEER, worker};
    use super::*;

    #[test]
    fn the_key_is_asked_for_once_and_only_with_a_muse_chat() {
        let (mut worker, _events, _inbox, _wa) = worker();
        worker.archive.ensure_chat(PEER, "Ada").unwrap();
        worker.muse = MuseRecovery::at_start(&worker.archive);
        assert!(!worker.muse.due(&worker.archive), "no chat with Muse");
        worker.archive.ensure_chat(MUSE, "Muse").unwrap();
        assert!(worker.muse.due(&worker.archive));

        // A failed replay waits for the next connection.
        worker.muse.asked = true;
        worker.muse_recovered(false);
        assert!(!worker.muse.due(&worker.archive));
        worker.muse.connected();
        assert!(worker.muse.due(&worker.archive));

        // A finished one is never asked again, not even after a restart.
        worker.muse_recovered(true);
        worker.muse.connected();
        assert!(!worker.muse.due(&worker.archive));
        assert!(!MuseRecovery::at_start(&worker.archive).due(&worker.archive));
    }

    #[test]
    fn a_new_link_has_the_key_from_its_first_sync() {
        let (worker, _events, _inbox, _wa) = worker();
        assert!(worker.archive.chats().unwrap().is_empty());
        let muse = MuseRecovery::at_start(&worker.archive);
        worker.archive.ensure_chat(MUSE, "Muse").unwrap();
        assert!(!muse.due(&worker.archive));
    }
}
