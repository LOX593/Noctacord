//! Supported message controls and the user-account interaction payload. No I/O.
use crate::model::{Id, Message};
use serde_json::{Value, json};

#[derive(Clone, Debug)]
pub struct MessageButton {
    pub label: String,
    pub style: u8,
    pub disabled: bool,
    pub custom_id: Option<String>,
    pub url: Option<String>,
}

pub fn buttons(message: &Message) -> Vec<MessageButton> {
    fn visit(nodes: &[Value], depth: u8, out: &mut Vec<MessageButton>) {
        if depth > 4 { return; }
        for node in nodes.iter().take(25) {
            if out.len() >= 25 { break; }
            match node["type"].as_u64() {
                Some(1 | 17) => if let Some(children) = node["components"].as_array() { visit(children, depth + 1, out); },
                Some(2) => {
                    let Some(style @ 1..=5) = node["style"].as_u64() else { continue };
                    let text = node["label"].as_str().unwrap_or("");
                    let emoji = node["emoji"]["name"].as_str().unwrap_or("");
                    let label = [emoji, text].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
                    if label.is_empty() { continue; }
                    let custom_id = node["custom_id"].as_str().filter(|s| !s.is_empty() && s.chars().count() <= 100).map(str::to_owned);
                    let url = node["url"].as_str().filter(|s| safe_link(s)).map(str::to_owned);
                    let valid = if style == 5 { url.is_some() } else { custom_id.is_some() };
                    out.push(MessageButton { label, style: style as u8, disabled: !valid || node["disabled"].as_bool().unwrap_or(false), custom_id, url });
                }
                _ => {}
            }
        }
    }
    let mut out = Vec::new();
    visit(&message.components, 0, &mut out);
    out
}

pub fn safe_link(link: &str) -> bool {
    reqwest::Url::parse(link).is_ok_and(|u| matches!(u.scheme(), "https" | "http") && u.host_str().is_some() && u.username().is_empty() && u.password().is_none())
}

#[derive(Clone, Debug)]
pub struct ButtonInteraction {
    pub application_id: Id,
    pub channel_id: Id,
    pub guild_id: Option<Id>,
    pub message_id: Id,
    pub message_flags: u64,
    pub custom_id: String,
}

impl ButtonInteraction {
    pub fn from_message(message: &Message, guild_id: Option<Id>, custom_id: &str) -> Option<Self> {
        // Never submit a disabled, link-only, missing or invented component.
        buttons(message).into_iter().find(|b| !b.disabled && b.style != 5 && b.custom_id.as_deref() == Some(custom_id))?;
        let application_id = message.app_id().or_else(|| message.author.bot.then_some(message.author.id))?;
        if application_id.is_zero() || message.id.is_zero() || message.channel_id.is_zero() { return None; }
        Some(Self { application_id, channel_id: message.channel_id, guild_id: message.guild_id.or(guild_id), message_id: message.id, message_flags: message.flags, custom_id: custom_id.into() })
    }

    pub fn body(&self, session: &str, nonce: &str) -> Result<Value, &'static str> {
        if session.is_empty() || session.len() > 256 || nonce.is_empty() || nonce.len() > 64 || self.custom_id.is_empty() || self.custom_id.chars().count() > 100 {
            return Err("Клиент ещё подключается или кнопка недействительна. Попробуйте снова.");
        }
        let mut body = json!({"type":3,"application_id":self.application_id,"channel_id":self.channel_id,"message_id":self.message_id,"message_flags":self.message_flags,"session_id":session,"nonce":nonce,"data":{"component_type":2,"custom_id":self.custom_id}});
        if let Some(guild) = self.guild_id { body["guild_id"] = json!(guild); }
        Ok(body)
    }
}
