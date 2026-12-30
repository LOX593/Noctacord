//! FakeNitro-compatible CDN links. Only Discord media hosts and exact numeric asset paths.
use crate::model::{Id, Sticker};
use reqwest::Url;

#[derive(Clone, Debug, PartialEq)]
pub struct Asset {
    pub id: Id,
    pub name: String,
    pub emoji: bool,
    pub animated: bool,
    pub url: String,
}

pub fn parse_url(text: &str) -> Option<Asset> {
    if text.len() > 4096 { return None; }
    let url = Url::parse(text).ok()?;
    if url.scheme() != "https" || !matches!(url.host_str()?, "media.discordapp.net" | "cdn.discordapp.com")
        || !url.username().is_empty() || url.password().is_some() || url.port_or_known_default() != Some(443) { return None; }
    let mut path = url.path_segments()?;
    let emoji = match path.next()? { "emojis" => true, "stickers" => false, _ => return None };
    let file = path.next()?;
    if path.next().is_some() { return None; }
    let (id, ext) = file.rsplit_once('.')?;
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_digit()) || !matches!(ext, "png" | "gif" | "webp") { return None; }
    let id = Id(id.parse().ok()?);
    if id.is_zero() { return None; }
    let name = url.query_pairs().find(|(k, _)| k == "name").map(|(_, v)| v.chars().filter(|c| !c.is_control()).take(100).collect())
        .unwrap_or_else(|| if emoji { "emoji".into() } else { "sticker".into() });
    Some(Asset { id, name, emoji, animated: ext == "gif", url: url.to_string() })
}

pub fn single(text: &str) -> Option<Asset> {
    let text = text.trim();
    let url = if text.starts_with('[') && text.ends_with(')') {
        text.split_once("](")?.1.strip_suffix(')')?
    } else { text.strip_prefix('<').and_then(|t| t.strip_suffix('>')).unwrap_or(text) };
    parse_url(url)
}

fn link(id: Id, name: &str, emoji: bool, animated: bool) -> String {
    let kind = if emoji { "emojis" } else { "stickers" };
    let ext = if animated { "gif" } else { "png" };
    let mut url = Url::parse(&format!("https://media.discordapp.net/{kind}/{id}.{ext}")).unwrap();
    url.query_pairs_mut().append_pair("size", if emoji { "48" } else { "160" })
        .append_pair("name", name).append_pair("lossless", "true");
    url.to_string()
}

pub fn sticker_link(sticker: &Sticker) -> Option<String> {
    matches!(sticker.format_type, 1 | 2 | 4).then(|| link(sticker.id, &sticker.name, false, sticker.format_type == 4))
}

/// Keep code, escapes and regular text intact. Generated masked links work within sentences.
pub fn outgoing(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut code = 0;
    while at < text.len() {
        let rest = &text[at..];
        if rest.starts_with('\\') {
            let n = 1 + rest[1..].chars().next().map_or(0, char::len_utf8);
            out.push_str(&rest[..n]); at += n; continue;
        }
        if rest.starts_with('`') {
            let n = rest.bytes().take_while(|b| *b == b'`').count();
            if code == 0 { code = n; } else if code == n { code = 0; }
            out.push_str(&rest[..n]); at += n; continue;
        }
        if code == 0 && let Some((n, id, name, animated)) = custom_token(rest) {
            out.push('['); out.push_str(name); out.push_str("](");
            out.push_str(&link(id, name, true, animated)); out.push(')');
            at += n; continue;
        }
        let c = rest.chars().next().unwrap(); out.push(c); at += c.len_utf8();
    }
    out
}

fn custom_token(text: &str) -> Option<(usize, Id, &str, bool)> {
    let (rest, animated) = if let Some(t) = text.strip_prefix("<a:") { (t, true) } else { (text.strip_prefix("<:")?, false) };
    let end = rest.find('>').filter(|n| *n <= 64)?;
    let (name, id) = rest[..end].split_once(':')?;
    if !(2..=32).contains(&name.len()) || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') || !id.bytes().all(|b| b.is_ascii_digit()) { return None; }
    let id = Id(id.parse().ok()?);
    if id.is_zero() { return None; }
    Some((text.len() - rest.len() + end + 1, id, name, animated))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn vencord_url_roundtrip_and_size() {
        let s = Sticker { id: Id(1410815914147844126), name: "скачать армяне".into(), format_type: 1, ..Default::default() };
        let url = sticker_link(&s).unwrap();
        assert_eq!(url, "https://media.discordapp.net/stickers/1410815914147844126.png?size=160&name=%D1%81%D0%BA%D0%B0%D1%87%D0%B0%D1%82%D1%8C+%D0%B0%D1%80%D0%BC%D1%8F%D0%BD%D0%B5&lossless=true");
        assert_eq!(single(&url).unwrap().name, s.name);
        assert_eq!(single(&format!("[label]({url})")).unwrap().id, s.id);
        assert!(single(&format!("hello {url}")).is_none());
        let sent = outgoing("Hi <:wave:42> <a:dance:43>!");
        assert!(sent.contains("/emojis/42.png?size=48&name=wave&lossless=true"));
        assert!(sent.contains("/emojis/43.gif?size=48&name=dance&lossless=true"));
        assert_eq!(outgoing(&sent), sent);
        for text in ["`<:wave:42>`", "```rust\n<a:dance:43>\n```", r"\<:wave:42>", "<@42>"] { assert_eq!(outgoing(text), text); }
    }
    #[test]
    fn rejects_non_discord_and_invalid_paths() {
        for text in ["https://media.discordapp.net.evil.test/emojis/1.png", "http://media.discordapp.net/emojis/1.png", "https://user@media.discordapp.net/emojis/1.png", "https://media.discordapp.net/emojis/0.png", "https://media.discordapp.net/emojis/1.svg", "https://media.discordapp.net/stickers/1.png/evil", "https://media.discordapp.net:444/emojis/1.gif"] { assert!(parse_url(text).is_none(), "{text}"); }
    }
}
