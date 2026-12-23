//! Meta AI messages.
//!
//! A message that invokes Meta AI arrives wrapped in `bot_invoke_message`, and
//! Meta AI answers with a `rich_response_message`: a list of parts, each text,
//! code, a table, a formula, an image, or a map. The parts that are text at
//! heart become one text message, code in a WhatsApp monospace block; a reply
//! with none of them shows as an unsupported message rather than vanishing.
//!
//! Newer replies, Muse's among them, leave that list empty and carry the same
//! parts as JSON in `unified_response`, with their text in Markdown.
//!
//! A reply is written in steps. Each later step is a whole new version of the
//! first message and replaces it; it is not an edit a person made, so the
//! bubble does not say "Edited".

use super::*;
use whatsapp_rust::waproto::whatsapp::AIRichResponseMessage;
use whatsapp_rust::waproto::whatsapp::AIRichResponseSubMessage;

/// What an unreadable reply is called in its placeholder.
const UNREADABLE: &str = "Meta AI reply";

/// The message inside a Meta AI invocation, unwrapped like the library's own
/// wrappers.
pub(super) fn invoked(base: &wa::Message) -> Option<&wa::Message> {
    base.bot_invoke_message
        .as_option()
        .and_then(|wrapper| wrapper.message.as_option())
        .map(|inner| inner.base_message())
}

/// A rich response as the text it reads as.
pub(super) fn content(reply: &AIRichResponseMessage) -> Content {
    let mut parts = reply
        .unified_response
        .as_option()
        .and_then(|unified| unified.data.as_deref())
        .map(unified_parts)
        .unwrap_or_default();
    if parts.is_empty() {
        parts = reply.submessages.iter().filter_map(part).collect();
    }
    if parts.is_empty() {
        return Content::Unsupported {
            what: UNREADABLE.to_owned(),
        };
    }
    Content::Text {
        text: parts.join("\n\n"),
        preview: None,
    }
}

/// The later version of a reply `message` brings and the message it belongs
/// to, or `None` for anything else. Only an assistant's own words count.
pub(super) fn version(
    message: &Arc<wa::Message>,
    info: &MessageInfo,
) -> Option<(Arc<wa::Message>, MessageInfo)> {
    use wa::message::protocol_message::Type;
    if info.source.is_from_me || !info.source.sender.is_bot() {
        return None;
    }
    let Some(protocol) = message.base_message().protocol_message.as_option() else {
        return Some((Arc::clone(message), first_of(info)?));
    };
    if protocol.r#type != Some(Type::MESSAGE_EDIT) {
        return None;
    }
    let target = protocol.key.as_option()?.id.as_deref()?;
    let edited = protocol.edited_message.as_option()?;
    if target.is_empty() || edited.base_message().protocol_message.is_set() {
        return None;
    }
    let mut first = info.clone();
    first.id = target.into();
    first.bot_info = None;
    Some((Arc::new(edited.clone()), first))
}

/// `info` as the first message of the reply it continues, if it does.
pub(super) fn first_of(info: &MessageInfo) -> Option<MessageInfo> {
    use whatsapp_rust::types::message::BotEditType;
    let bot = info.bot_info.as_ref()?;
    if !matches!(bot.edit_type, Some(BotEditType::Inner | BotEditType::Last)) {
        return None;
    }
    let target = bot
        .edit_target_id
        .clone()
        .filter(|target| !target.is_empty() && *target != info.id)?;
    let mut first = info.clone();
    first.id = target;
    first.bot_info = None;
    Some(first)
}

/// The readable parts of a `unified_response`: sections, each laying out one
/// `primitive` or several `primitives`. Kinds unknown here are left out. While
/// nothing is written yet, what the assistant says it is doing stands in.
fn unified_parts(data: &[u8]) -> Vec<String> {
    use serde_json::Value;
    let Ok(response) = serde_json::from_slice::<Value>(data) else {
        return Vec::new();
    };
    let primitives: Vec<&Value> = response["sections"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|section| &section["view_model"])
        .flat_map(|model| {
            model["primitives"]
                .as_array()
                .into_iter()
                .flatten()
                .chain(model.get("primitive"))
        })
        .collect();
    let parts: Vec<String> = primitives.iter().copied().filter_map(primitive).collect();
    if !parts.is_empty() {
        return parts;
    }
    primitives
        .iter()
        .filter(|part| {
            matches!(
                part["__typename"].as_str(),
                Some("GenAIBotThinkingStatusPrimitive" | "GenAIBotProgressStatusPrimitive")
            )
        })
        .filter_map(|part| written(part["title"].as_str()?))
        .collect()
}

fn primitive(part: &serde_json::Value) -> Option<String> {
    match part["__typename"].as_str()? {
        "GenAIMarkdownTextUXPrimitive" | "FOATextPrimitive" | "GenAIMetadataTextPrimitive" => {
            written(&markdown(part))
        }
        "GenAICodeUXPrimitive" => {
            let code: String = part["code_blocks"]
                .as_array()?
                .iter()
                .filter_map(|block| block["content"].as_str())
                .collect();
            written(code.trim_matches('\n')).map(|code| format!("```\n{code}\n```"))
        }
        "GenATableUXPrimitive" => {
            let rows: Vec<String> = part["rows"].as_array()?.iter().filter_map(row).collect();
            (!rows.is_empty()).then(|| rows.join("\n"))
        }
        "GenAILatexUXPrimitive" => written(
            part["item"]["latex_expression"]
                .as_str()
                .or_else(|| part["latex_expression"].as_str())?,
        ),
        "GenAIProductItemCardPrimitive" | "GenAITaskPrimitive" => written(part["title"].as_str()?),
        _ => None,
    }
}

fn row(row: &serde_json::Value) -> Option<String> {
    let cells: Vec<String> = match row["markdown_cells"].as_array() {
        Some(cells) if !cells.is_empty() => cells.iter().map(markdown).collect(),
        _ => row["cells"]
            .as_array()?
            .iter()
            .map(|cell| cell.as_str().unwrap_or_default().to_owned())
            .collect(),
    };
    (!cells.is_empty()).then(|| cells.join(" | "))
}

fn written(text: &str) -> Option<String> {
    let text = text.trim_end();
    (!text.trim().is_empty()).then(|| text.to_owned())
}

/// A Markdown primitive's text in WhatsApp's own markup, with the links and
/// formulas its `{{key}}` marks stand for written out.
fn markdown(part: &serde_json::Value) -> String {
    let text = part["text"].as_str().unwrap_or_default();
    let entities = part["inline_entities"].as_array();
    let entity = |key: &str| {
        let metadata = &entities?
            .iter()
            .find(|entity| entity["key"].as_str() == Some(key))?["metadata"];
        match metadata["__typename"].as_str()? {
            "GenAIInlineLinkItem" => {
                let url = metadata["url"].as_str()?;
                Some(match metadata["display_name"].as_str() {
                    Some(name) if !name.is_empty() && name != url => format!("{name} ({url})"),
                    _ => url.to_owned(),
                })
            }
            "GenAIDeepLinkItem" => metadata["text"].as_str().map(str::to_owned),
            "GenAILatexItem" => metadata["latex_expression"].as_str().map(str::to_owned),
            _ => None,
        }
    };
    let mut plain = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, marked)) = rest.split_once("{{") {
        plain.push_str(before);
        let Some((key, after)) = marked
            .split_once("}}")
            .filter(|(key, _)| !key.is_empty() && !key.contains(char::is_whitespace))
        else {
            plain.push_str("{{");
            rest = marked;
            continue;
        };
        rest = after;
        if let Some(value) = entity(key) {
            plain.push_str(&value);
            // `{{key}}words{{/key}}`: the entity says it all.
            if let Some((_, after)) = after.split_once(&format!("{{{{/{key}}}}}")) {
                rest = after;
            }
        }
    }
    plain.push_str(rest);
    whatsapp_markup(&plain)
}

/// Markdown's bold and headings as WhatsApp's bold, outside code.
fn whatsapp_markup(text: &str) -> String {
    let mut fenced = false;
    let lines: Vec<String> = text
        .split('\n')
        .map(|line| {
            if line.trim_start().starts_with("```") {
                fenced = !fenced;
                return line.to_owned();
            }
            if fenced {
                return line.to_owned();
            }
            let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
            if (1..=6).contains(&hashes)
                && let Some(title) = line[hashes..].strip_prefix(' ')
            {
                let title = title.replace("**", "");
                return format!("*{}*", title.trim());
            }
            line.split('`')
                .enumerate()
                .map(|(index, piece)| match index % 2 {
                    0 => piece.replace("**", "*"),
                    _ => piece.to_owned(),
                })
                .collect::<Vec<_>>()
                .join("`")
        })
        .collect();
    lines.join("\n")
}

impl Worker {
    /// Reads the replies archived as placeholders before their format was
    /// known, once.
    pub(super) fn backfill_ai_replies(&mut self) {
        const KEY: &str = "ai_unified_replies";
        const CURSOR: &str = "ai_unified_replies_cursor";
        if self.archive.meta(KEY).ok().flatten().as_deref() == Some("1") {
            return;
        }
        let mut updated = 0;
        let mut after = backfill_cursor(&self.archive, CURSOR);
        loop {
            let rows = match self.archive.assistant_placeholders(after) {
                Ok(rows) => rows,
                Err(error) => {
                    log::warn!("could not read archived assistant replies: {error}");
                    return;
                }
            };
            let Some(last) = rows.last().map(|row| row.0) else {
                break;
            };
            let end = rows.len() < crate::archive::BACKFILL_BATCH;
            for (_rowid, chat, id, raw) in rows {
                let Ok(message) = wa::Message::decode_from_slice(&raw) else {
                    continue;
                };
                if let Some(content @ Content::Text { .. }) = classify(&message)
                    && let Ok(true) = self.archive.set_content(&chat, &id, &content, false)
                {
                    updated += 1;
                }
            }
            if !store_backfill_cursor(&self.archive, CURSOR, last) {
                log::warn!("could not store assistant reply backfill progress");
                return;
            }
            if end {
                break;
            }
            after = last;
        }
        let _ = self.archive.set_meta(KEY, "1");
        if updated > 0 {
            log::info!("read {updated} archived assistant replies");
            self.emit_chats();
        }
    }
}

fn part(part: &AIRichResponseSubMessage) -> Option<String> {
    let mut pieces = Vec::new();
    if let Some(text) = part
        .message_text
        .as_deref()
        .filter(|text| !text.trim().is_empty())
    {
        pieces.push(text.trim_end().to_owned());
    }
    if let Some(code) = part.code_metadata.as_option() {
        let body: String = code
            .code_blocks
            .iter()
            .filter_map(|block| block.code_content.as_deref())
            .collect();
        let body = body.trim_matches('\n');
        if !body.trim().is_empty() {
            pieces.push(format!("```\n{body}\n```"));
        }
    }
    if let Some(table) = part.table_metadata.as_option() {
        let rows = table
            .title
            .iter()
            .filter(|title| !title.trim().is_empty())
            .cloned()
            .chain(
                table
                    .rows
                    .iter()
                    .filter(|row| !row.items.is_empty())
                    .map(|row| row.items.join(" | ")),
            )
            .collect::<Vec<_>>();
        if !rows.is_empty() {
            pieces.push(rows.join("\n"));
        }
    }
    if let Some(text) = part
        .latex_metadata
        .as_option()
        .and_then(|latex| latex.text.as_deref())
        .filter(|text| !text.trim().is_empty())
    {
        pieces.push(text.trim_end().to_owned());
    }
    if let Some(text) = part
        .image_metadata
        .as_option()
        .and_then(|image| image.image_text.as_deref())
        .filter(|text| !text.trim().is_empty())
    {
        pieces.push(text.trim_end().to_owned());
    }
    (!pieces.is_empty()).then(|| pieces.join("\n\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use whatsapp_rust::waproto::whatsapp::{
        AIRichResponseCodeMetadata, AIRichResponseMapMetadata, AIRichResponseTableMetadata,
        ai_rich_response_code_metadata::AIRichResponseCodeBlock,
        ai_rich_response_table_metadata::AIRichResponseTableRow,
    };

    fn text(text: &str) -> AIRichResponseSubMessage {
        {
            let mut proto = AIRichResponseSubMessage::default();
            proto.message_text = Some(text.into());
            proto
        }
    }

    fn reply(parts: Vec<AIRichResponseSubMessage>) -> wa::Message {
        {
            let mut proto = wa::Message::default();
            proto.rich_response_message = MessageField::some({
                let mut proto = AIRichResponseMessage::default();
                proto.submessages = parts;
                proto
            });
            // Bot replies carry their bot metadata here.
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        }
    }

    #[test]
    fn a_rich_reply_reads_as_one_text_message() {
        let code = {
            let mut proto = AIRichResponseSubMessage::default();
            proto.code_metadata = MessageField::some({
                let mut proto = AIRichResponseCodeMetadata::default();
                proto.code_language = Some("rust".into());
                proto.code_blocks = ["fn main() ", "{}", "\n"]
                    .into_iter()
                    .map(|piece| {
                        let mut proto = AIRichResponseCodeBlock::default();
                        proto.code_content = Some(piece.into());
                        proto
                    })
                    .collect();
                proto
            });
            proto
        };
        let table = {
            let mut proto = AIRichResponseSubMessage::default();
            proto.table_metadata = MessageField::some({
                let mut proto = AIRichResponseTableMetadata::default();
                proto.title = Some("Planets".into());
                proto.rows = vec![
                    {
                        let mut proto = AIRichResponseTableRow::default();
                        proto.items = vec!["Name".into(), "Moons".into()];
                        proto.is_heading = Some(true);
                        proto
                    },
                    {
                        let mut proto = AIRichResponseTableRow::default();
                        proto.items = vec!["Mars".into(), "2".into()];
                        proto.is_heading = None;
                        proto
                    },
                ];
                proto
            });
            proto
        };
        let map = {
            let mut proto = AIRichResponseSubMessage::default();
            proto.map_metadata = MessageField::some(AIRichResponseMapMetadata::default());
            proto
        };
        let message = reply(vec![text("Here you go:\n"), code, table, map]);
        assert_eq!(
            classify(&message),
            Some(Content::text(
                "Here you go:\n\n```\nfn main() {}\n```\n\nPlanets\nName | Moons\nMars | 2"
            ))
        );
    }

    #[test]
    fn a_reply_without_readable_parts_is_a_placeholder() {
        let map = {
            let mut proto = AIRichResponseSubMessage::default();
            proto.map_metadata = MessageField::some(AIRichResponseMapMetadata::default());
            proto
        };
        for message in [reply(Vec::new()), reply(vec![map, text("  ")])] {
            assert_eq!(
                classify(&message),
                Some(Content::Unsupported {
                    what: UNREADABLE.into()
                })
            );
        }
    }

    fn unified(json: &str) -> wa::Message {
        let mut message = reply(Vec::new());
        let rich = message.rich_response_message.get_or_insert_default();
        rich.unified_response = MessageField::some({
            let mut proto =
                whatsapp_rust::waproto::whatsapp::AIRichResponseUnifiedResponse::default();
            proto.data = Some(json.as_bytes().to_vec());
            proto
        });
        message
    }

    const REPLY: &str = r###"{"response_id":"r1","sections":[
        {"view_model":{"__typename":"GenAISingleLayoutViewModel","primitive":
            {"__typename":"GenAIMarkdownTextUXPrimitive",
             "text":"## Moths\nA **moth** flies by `a**b`, see {{l1}}the site{{/l1}}.",
             "inline_entities":[{"key":"l1","metadata":{"__typename":"GenAIInlineLinkItem",
                "url":"https://example.invalid/","display_name":"Moth"}}]}}},
        {"view_model":{"__typename":"GenAIVStackLayoutViewModel","primitives":[
            {"__typename":"GenAICodeUXPrimitive","language":"rust",
             "code_blocks":[{"content":"let x","type":"DEFAULT"},{"content":" = **y;","type":"STR"}]},
            {"__typename":"GenATableUXPrimitive","rows":[
                {"is_header":true,"cells":["Name","Wings"]},{"cells":["Moth","4"]}]},
            {"__typename":"SomethingNew","text":"skipped"}]}},
        {"view_model":{"__typename":"SomethingNew"}}]}"###;

    #[test]
    fn a_reply_in_the_unified_format_reads_as_one_text_message() {
        assert_eq!(
            classify(&unified(REPLY)),
            Some(Content::text(
                "*Moths*\nA *moth* flies by `a**b`, see Moth (https://example.invalid/).\n\n\
                 ```\nlet x = **y;\n```\n\nName | Wings\nMoth | 4"
            ))
        );
        // What it is doing stands in until it has written something.
        let status = r#"{"sections":[{"view_model":{"primitive":
            {"__typename":"GenAIBotThinkingStatusPrimitive","title":"Thinking"}}}]}"#;
        assert_eq!(classify(&unified(status)), Some(Content::text("Thinking")));
        for unreadable in ["", "not json", "[]", r#"{"sections":[{}]}"#] {
            assert_eq!(
                classify(&unified(unreadable)),
                Some(Content::Unsupported {
                    what: UNREADABLE.into()
                }),
                "{unreadable}"
            );
        }
        // Marks that name nothing do not hang or vanish.
        assert_eq!(
            markdown(&serde_json::json!({"text": "a {{b c}} {{ {{x}}y{{/x}}"})),
            "a {{b c}} {{ y"
        );
    }

    fn from_muse(id: &str, step: Option<(&str, &str)>) -> MessageInfo {
        use whatsapp_rust::types::message::{BotEditType, MsgBotInfo};
        MessageInfo {
            id: id.into(),
            source: MessageSource {
                chat: crate::model::MUSE.parse().unwrap(),
                sender: crate::model::MUSE.parse().unwrap(),
                ..Default::default()
            },
            bot_info: step.map(|(edit, target)| {
                Box::new(MsgBotInfo {
                    edit_type: BotEditType::from_wire(edit),
                    edit_target_id: Some(target.into()),
                    edit_sender_timestamp_ms: None,
                })
            }),
            timestamp: whatsapp_rust::wacore::time::from_secs(100).unwrap(),
            ..Default::default()
        }
    }

    fn rewrite(target: &str, body: &str) -> wa::Message {
        let mut proto = wa::Message::default();
        proto.protocol_message = MessageField::some({
            let mut protocol = wa::message::ProtocolMessage::default();
            protocol.r#type = Some(wa::message::protocol_message::Type::MESSAGE_EDIT);
            protocol.key = MessageField::some({
                let mut key = wa::MessageKey::default();
                key.id = Some(target.into());
                key
            });
            protocol.edited_message = MessageField::some(wa::Message::text(body));
            protocol
        });
        proto
    }

    #[test]
    fn a_reply_written_in_steps_stays_one_message() {
        let (mut worker, _events, _inbox, _wa) = receipt_tests::worker();
        let muse = crate::model::MUSE;
        let read = |worker: &Worker, id: &str| {
            let stored = worker.archive.message(muse, id).unwrap()?;
            Some((stored.content, stored.edited))
        };
        worker.ingest(
            &Arc::new(wa::Message::text("A mo")),
            &from_muse("first", None),
        );
        worker.ingest(
            &Arc::new(rewrite("first", "A moth is")),
            &from_muse("second", Some(("inner", "first"))),
        );
        worker.ingest(
            &Arc::new(wa::Message::text("A moth is an insect")),
            &from_muse("third", Some(("last", "first"))),
        );
        assert_eq!(
            read(&worker, "first"),
            Some((Content::text("A moth is an insect"), false))
        );
        assert_eq!(read(&worker, "second"), None);
        assert_eq!(read(&worker, "third"), None);
        let chat = worker.archive.chat(muse).unwrap().unwrap();
        assert_eq!((chat.name.as_str(), chat.unread), ("Muse", 1));

        // Only the last step reached this computer.
        worker.ingest(
            &Arc::new(rewrite("missed", "Whole answer")),
            &from_muse("later", Some(("last", "missed"))),
        );
        assert_eq!(
            read(&worker, "missed"),
            Some((Content::text("Whole answer"), false))
        );
    }

    #[test]
    fn unopened_steps_leave_one_placeholder_the_reply_replaces() {
        let (mut worker, _events, _inbox, _wa) = receipt_tests::worker();
        let muse = crate::model::MUSE;
        for (id, step) in [("first", None), ("second", Some(("last", "first")))] {
            worker.ingest_undecryptable(
                &from_muse(id, step),
                wa_events::UnavailableType::Bot,
                wa_events::DecryptFailMode::Show,
            );
        }
        let stored = worker.archive.message(muse, "first").unwrap().unwrap();
        assert!(stored.content.is_placeholder());
        assert!(worker.archive.message(muse, "second").unwrap().is_none());
        worker.ingest(
            &Arc::new(rewrite("first", "An insect")),
            &from_muse("third", Some(("last", "first"))),
        );
        let stored = worker.archive.message(muse, "first").unwrap().unwrap();
        assert_eq!(stored.content, Content::text("An insect"));
    }

    #[test]
    fn replies_archived_before_their_format_was_known_are_read() {
        let (mut worker, _events, _inbox, _wa) = receipt_tests::worker();
        let muse = crate::model::MUSE;
        worker.ingest(&Arc::new(unified(REPLY)), &from_muse("old", None));
        worker
            .archive
            .set_content(
                muse,
                "old",
                &Content::Unsupported {
                    what: UNREADABLE.into(),
                },
                false,
            )
            .unwrap();
        worker.backfill_ai_replies();
        let stored = worker.archive.message(muse, "old").unwrap().unwrap();
        assert!(matches!(stored.content, Content::Text { .. }));
    }

    #[test]
    fn a_reply_keeps_its_quote() {
        let message = {
            let mut proto = wa::Message::default();
            proto.rich_response_message = MessageField::some({
                let mut proto = AIRichResponseMessage::default();
                proto.submessages = vec![text("Answer")];
                proto.context_info = MessageField::some({
                    let mut proto = wa::ContextInfo::default();
                    proto.stanza_id = Some("question".into());
                    proto
                });
                proto
            });
            proto
        };
        assert_eq!(
            context_of(&message).and_then(|context| context.stanza_id.as_deref()),
            Some("question")
        );
    }

    #[test]
    fn an_invocation_shows_the_message_inside_it() {
        let invocation = {
            let mut proto = wa::Message::default();
            proto.bot_invoke_message = MessageField::some({
                let mut proto = wa::message::FutureProofMessage::default();
                proto.message = MessageField::some({
                    let mut proto = wa::Message::default();
                    proto.extended_text_message = MessageField::some({
                        let mut proto = wa::message::ExtendedTextMessage::default();
                        proto.text = Some("@Meta AI what is a moth?".into());
                        proto.context_info = MessageField::some({
                            let mut proto = wa::ContextInfo::default();
                            proto.mentioned_jid = vec!["fixture@bot".into()];
                            proto
                        });
                        proto
                    });
                    proto
                });
                proto
            });
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        };
        assert_eq!(
            classify(&invocation),
            Some(Content::text("@Meta AI what is a moth?"))
        );
        assert_eq!(mentioned_of(&invocation), ["fixture@bot"]);
    }

    #[test]
    fn unknown_content_with_context_info_is_a_placeholder_and_metadata_alone_is_not() {
        let unknown = {
            let mut proto = wa::Message::default();
            proto.music_message = MessageField::some({
                let mut proto = wa::message::MusicMessage::default();
                proto.song_uri = Some("https://example.invalid/song".into());
                proto
            });
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        };
        assert!(matches!(
            classify(&unknown),
            Some(Content::Unsupported { .. })
        ));
        let metadata = {
            let mut proto = wa::Message::default();
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        };
        assert_eq!(classify(&metadata), None);
        let key_share = {
            let mut proto = wa::Message::default();
            proto.sender_key_distribution_message = MessageField::some(Default::default());
            proto.message_context_info = MessageField::some(wa::MessageContextInfo::default());
            proto
        };
        assert_eq!(classify(&key_share), None);
    }
}
