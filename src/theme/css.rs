//! Converts the portable palette / sizing part of BetterDiscord CSS into a native theme.

use super::{Rgba, Theme};
use cssparser::{Delimiter, Parser, Token};
use std::collections::HashMap;

pub struct CssImport {
    pub theme: Theme,
    pub mapped: usize,
    pub imports: usize,
    pub loaded: usize,
    pub warnings: Vec<String>,
}

#[derive(Clone)]
struct Value {
    text: String,
    important: bool,
    specificity: u8,
}

pub(super) fn parse(text: &str, name: &str, dark: bool) -> Result<CssImport, String> {
    if text.len() > super::MAX_THEME_FILE as usize {
        return Err("CSS theme is larger than 256 KiB".into());
    }
    parse_resolved(text, name, dark)
}

pub(super) fn parse_resolved(text: &str, name: &str, dark: bool) -> Result<CssImport, String> {
    if text.len() > 2 * 1024 * 1024 { return Err("Resolved CSS exceeds 2 MiB".into()); }
    let mut vars = HashMap::new();
    let mut parser = Parser::new(text.trim_start_matches('\u{feff}'));
    let mut start = parser.position();
    let mut at_rule = false;
    let mut imports = 0;
    while let Ok(token) = parser.next_including_whitespace_and_comments().cloned() {
        match token {
            Token::AtKeyword(name) => {
                at_rule = true;
                imports += usize::from(name.eq_ignore_ascii_case("import"));
            }
            Token::Semicolon => {
                start = parser.position();
                at_rule = false;
            }
            Token::Comment(_) | Token::WhiteSpace(_)
                if parser.slice_from(start).trim_start().starts_with("/*")
                    || parser.slice_from(start).trim().is_empty() =>
            {
                start = parser.position()
            }
            Token::CurlyBracketBlock => {
                let selector = clean(parser.slice_from(start).trim_end_matches('{'));
                let specificity = if at_rule {
                    None
                } else {
                    scope(&selector, dark)
                };
                let _: Result<(), cssparser::ParseError<()>> = parser.parse_nested_block(|body| {
                    let Some(specificity) = specificity else {
                        while body.next().is_ok() {}
                        return Ok(());
                    };
                    while !body.is_exhausted() {
                        let decl: Result<(String, String), cssparser::ParseError<()>> = body
                            .parse_until_before(Delimiter::Semicolon, |p| {
                                let key = p.expect_ident_cloned()?.to_string();
                                p.expect_colon()?;
                                let begin = p.position();
                                while p.next().is_ok() {}
                                Ok((key, p.slice_from(begin).trim().to_owned()))
                            });
                        if let Ok((key, raw)) = decl {
                            let raw = clean(&raw);
                            let (raw, important) = raw
                                .rsplit_once('!')
                                .filter(|(_, v)| v.trim().eq_ignore_ascii_case("important"))
                                .map_or((raw.as_str(), false), |(v, _)| (v.trim(), true));
                            if raw.len() <= 4096 && vars.len() < 4096 {
                                let old: Option<&Value> = vars.get(&key);
                                if old.is_none_or(|v| {
                                    (important, specificity) >= (v.important, v.specificity)
                                }) {
                                    vars.insert(
                                        key,
                                        Value {
                                            text: raw.into(),
                                            important,
                                            specificity,
                                        },
                                    );
                                }
                            }
                        }
                        let _ = body.next(); // the semicolon, including malformed declarations
                    }
                    Ok(())
                });
                start = parser.position();
                at_rule = false;
            }
            _ => {}
        }
    }
    let mut theme = if dark {
        Theme::nightshade()
    } else {
        Theme::lilac()
    };
    let metadata = text
        .trim_start_matches(['\u{feff}', ' ', '\n', '\r', '\t'])
        .strip_prefix("/*")
        .and_then(|s| s.split_once("*/"))
        .and_then(|(header, _)| {
            header.lines().find_map(|line| {
                line.trim()
                    .trim_start_matches('*')
                    .trim()
                    .strip_prefix("@name")
                    .filter(|n| n.starts_with(char::is_whitespace))
                    .map(str::trim)
            })
        });
    theme.name = metadata
        .filter(|n| !n.is_empty())
        .unwrap_or(name)
        .chars()
        .take(64)
        .collect();
    let c = &mut theme.colors;
    let mut mapped = 0;
    for (target, names) in [
        (
            &mut c.background,
            &[
                "--background-primary",
                "--background-base-low",
                "--bg-4",
                "--background-color",
                "--background-solid",
                "--color-high",
                "--dplus-bgc-chat",
                "background-color",
                "background",
            ] as &[_],
        ),
        (
            &mut c.sidebar,
            &[
                "--background-secondary",
                "--background-base-lower",
                "--background-solid-dark",
                "--color-mid",
                "--dplus-bgc-ui-base",
                "--bg-3",
            ],
        ),
        (
            &mut c.guild_bar,
            &[
                "--background-tertiary",
                "--background-base-lowest",
                "--background-solid-darker",
                "--color-mid",
                "--dplus-bgc-ui-base",
                "--bg-3",
            ],
        ),
        (
            &mut c.surface,
            &[
                "--background-floating",
                "--background-surface-high",
                "--bg-floating",
                "--color-high",
                "--dplus-bgc-popups",
                "--bg-2",
            ],
        ),
        (
            &mut c.text,
            &[
                "--text-normal",
                "--normal-text",
                "--text-default",
                "--text-3",
                "--text-color",
                "--color-low",
                "--dplus-fgc-text",
                "color",
            ],
        ),
        (
            &mut c.text_muted,
            &["--text-muted", "--muted-text", "--text-subtle", "--text-4", "--color-low-trans", "--dplus-fgc-text-muted"],
        ),
        (
            &mut c.accent,
            &[
                "--brand-500",
                "--brand-experiment",
                "--main-color",
                "--accent-color",
                "--accent-3",
                "--color-low",
                "--dplus-accent-color",
            ],
        ),
        (&mut c.accent_text, &["--text-on-brand-primary", "--text-0"]),
        (
            &mut c.message_hover,
            &[
                "--background-message-hover",
                "--message-hover",
                "--background-modifier-hover",
            ],
        ),
        (
            &mut c.mention_highlight,
            &["--background-mentioned", "--mention", "--mention-color"],
        ),
        (
            &mut c.link,
            &["--text-link", "--link-color", "--link-colour", "--accent-1", "--main-color"],
        ),
        (
            &mut c.danger,
            &[
                "--status-danger",
                "--text-danger",
                "--danger-color",
                "--red-3",
                "--color-alert",
            ],
        ),
        (
            &mut c.code_background,
            &["--background-code", "--background-secondary-alt", "--bg-3"],
        ),
    ] {
        if let Some(color) = names
            .iter()
            .find_map(|n| resolve_var(n, &vars, 0).and_then(|v| color(&v)))
        {
            *target = color;
            mapped += 1;
        }
    }
    if let Some(accent) = resolve_var("--gradient-primary", &vars, 0).and_then(|v| color(&format!("rgb({v})"))) {
        c.accent = accent;
        mapped += 1;
    }
    for (target, names) in [
        (&mut c.accent, &["--accentcolor", "--accent"] as &[&str]),
        (&mut c.text, &["--textbright"] as &[&str]),
        (&mut c.text_muted, &["--textdark"] as &[&str]),
    ] {
        if let Some(value) = names.iter().find_map(|n| resolve_var(n, &vars, 0)).and_then(|v| color(&format!("rgb({v})"))) {
            *target = value; mapped += 1;
        }
    }
    let dplus_hsl = ["--dplus-accent-color-hue", "--dplus-accent-color-saturation", "--dplus-accent-color-lightness"]
        .map(|n| resolve_var(n, &vars, 0));
    if let [Some(h), Some(s), Some(l)] = dplus_hsl
        && let Some(accent) = color(&format!("hsl({h},{s},{l})")) { c.accent = accent; mapped += 1; }
    if !vars.contains_key("--text-on-brand-primary") && !vars.contains_key("--text-0") {
        let v = c.accent.0;
        c.accent_text =
            if u32::from(v[0]) * 299 + u32::from(v[1]) * 587 + u32::from(v[2]) * 114 > 150_000 {
                Rgba::rgb(0, 0, 0)
            } else {
                Rgba::rgb(255, 255, 255)
            };
    }
    for (target, names, min, max) in [
        (
            &mut theme.font.size,
            &[
                "--font-size",
                "--font-size-primary",
                "--font-size-md",
                "font-size",
            ] as &[_],
            6.0,
            48.0,
        ),
        (
            &mut theme.layout.corner_radius,
            &[
                "--border-radius",
                "--radius",
                "--radius-md",
                "--app-radius",
                "--window-roundness",
                "--dplus-radius-ui",
                "border-radius",
            ],
            0.0,
            32.0,
        ),
    ] {
        if let Some(n) = names
            .iter()
            .find_map(|n| resolve_var(n, &vars, 0).and_then(|v| length(&v)))
            .filter(|n| (min..=max).contains(n))
        {
            *target = n;
            mapped += 1;
        }
    }
    if resolve_var("--background-image", &vars, 0).as_deref() != Some("off") {
        let raw = ["--background-image", "--background-image-url", "--dplus-background", "--dplus-backdrop", "--background", "--app-bg", "background-image", "background"]
            .iter().find_map(|n| resolve_var(n, &vars, 0).and_then(|v| image_url(&v).or_else(|| background_url(&v))));
        if let Some(url) = raw {
            let value = |names: &[&str]| names.iter().find_map(|n| resolve_var(n, &vars, 0));
            let size = value(&["--background-size", "--background-image-size", "--backgroundsize", "background-size"])
                .filter(|s| matches!(s.as_str(), "cover" | "contain")).unwrap_or_else(|| "cover".into());
            let position = value(&["--background-position", "--background-image-position", "--backgroundposition", "background-position"]).and_then(|s| position(&s)).unwrap_or([0.5, 0.5]);
            let overlay = value(&["--background-shading"]).and_then(|s| color(&s)).map(|c| c.0[3] as f32 / 255.0).or_else(|| value(&["--middle-brightness"]).and_then(|s| s.parse::<f32>().ok()).filter(|n| (0.0..=1.0).contains(n))).unwrap_or(0.65);
            theme.background = Some(super::background::Background { url, size, position, overlay, ..Default::default() });
            mapped += 1;
        }
    }
    if mapped == 0 {
        return Err(crate::i18n::format!(
            "No supported colors, backgrounds or sizes found in this CSS. Browser layout rules require a native adaptation.",
            "В CSS нет поддерживаемых цветов, фона или размеров. Правила браузерной разметки требуют адаптации для Rust-интерфейса."
        ));
    }
    super::validate(&mut theme)?;
    Ok(CssImport {
        theme,
        mapped,
        imports,
        loaded: 0,
        warnings: Vec::new(),
    })
}

fn image_url(raw: &str) -> Option<String> {
    let mut parser = Parser::new(raw);
    let url = parser.expect_url().ok()?.to_string();
    parser.expect_exhausted().ok()?;
    super::background::valid_url(&url).then_some(url)
}

fn background_url(raw: &str) -> Option<String> {
    let mut parser = Parser::new(raw);
    let url = parser.expect_url().ok()?.to_string();
    // A background shorthand may follow the image with position/size/repeat;
    // multiple layers and arbitrary functions need a browser renderer.
    while let Ok(token) = parser.next() {
        if !matches!(token, Token::Ident(_) | Token::Dimension { .. } | Token::Percentage { .. } | Token::Delim('/')) { return None; }
    }
    super::background::valid_url(&url).then_some(url)
}

#[cfg(test)]
mod background_tests {
    use super::*;
    #[test]
    fn frosted_and_nier_native_settings() {
        let report = parse(":root {--gradient-primary:103,58,183; --middle-brightness:0.6; --background-image:url(https://example.com/a.png); --background-image-size:contain; --window-roundness:10px; --link-colour:#00b0f4}", "Frosted",true).unwrap();
        assert_eq!(report.theme.colors.accent,Rgba::rgb(103,58,183));
        assert_eq!(report.theme.layout.corner_radius,10.0);
        let bg = report.theme.background.unwrap();
        assert_eq!(bg.size,"contain"); assert_eq!(bg.overlay,0.85);
        let report = parse(":root{--color-high:#dad4bb; --color-low:#57544a; --color-mid:#979381} #app-mount {background:url(https://example.com/nier.png) center/cover no-repeat}","NieR",false).unwrap();
        assert_eq!(report.theme.colors.text.0[3],255);
        assert!(super::super::apply::contrast_ratio(report.theme.colors.text,report.theme.colors.background)>=4.5);
        assert_eq!(report.theme.colors.background,Rgba::rgb(218,212,187));
        assert!(report.theme.background.is_some());
    }
    #[test]
    fn clearvision_background_survives_native_save_and_reload() {
        let css = ":root { --picture:url('https://clearvision.github.io/images/sapphire.jpg'); --background-image:var(--picture); --background-size:contain; --background-position:right bottom; } .theme-dark { --background-shading:rgba(0,0,0,.4); }";
        let imported = parse(css, "background only", true).unwrap();
        assert_eq!(imported.mapped, 1);
        let b = imported.theme.background.as_ref().unwrap();
        assert_eq!(b.size, "contain"); assert_eq!(b.position, [1.0, 1.0]); assert!((b.overlay - 0.85).abs() < 0.005);
        let saved = toml::to_string(&imported.theme).unwrap();
        assert_eq!(super::super::parse_theme(&saved).unwrap(), imported.theme);
        assert_eq!(imported.theme.panel_fills().chat.0[3], 217);
    }
    #[test]
    fn disabled_images_and_invalid_urls_do_not_trigger_network() {
        let css = ":root { --main-color:red; --background-image:off; --background-image-url:url(https://example.com/a.png); }";
        assert!(parse(css, "disabled", true).unwrap().theme.background.is_none());
        for url in ["file:///secret", "javascript:alert(1)", "http://example.com/a.png"] { assert!(image_url(&format!("url('{url}')")).is_none()); }
        assert!(image_url("url(https://example.com/a.png),url(https://example.com/b.png)").is_none());
        assert_eq!(position("top right"), Some([1.0, 0.0]));
        assert_eq!(position("25% 75%"), Some([0.25, 0.75]));
        assert_eq!(position("NaN% 50%"), None);
        assert_eq!(position("120% 50%"), None);
    }
}

fn position(raw: &str) -> Option<[f32; 2]> {
    let value = |s: &str| match s {
        "left" | "top" => Some(0.0), "center" => Some(0.5), "right" | "bottom" => Some(1.0),
        _ => s.strip_suffix('%')?.parse::<f32>().ok().filter(|n| (0.0..=100.0).contains(n)).map(|n| n / 100.0),
    };
    let parts: Vec<_> = raw.split_whitespace().collect();
    match parts.as_slice() {
        ["top"] => Some([0.5, 0.0]), ["bottom"] => Some([0.5, 1.0]),
        [x] => Some([value(x)?, 0.5]),
        [y @ ("top" | "bottom"), x] => Some([value(x)?, value(y)?]),
        [x, y] => Some([value(x)?, value(y)?]), _ => None,
    }
}

/// Only global palette scopes: a hovered button must never recolor the whole app.
fn scope(selector: &str, dark: bool) -> Option<u8> {
    let selector = selector.trim();
    let active = if dark { ".theme-dark" } else { ".theme-light" };
    if selector.starts_with(&format!(":is({active},")) && selector.ends_with(')') {
        return Some(1);
    }
    selector
        .split(',')
        .filter_map(|s| {
            let s = s.trim();
            if matches!(s, "*" | "body" | "html" | "#app-mount") {
                Some(0)
            } else if s == ":root" || s == active {
                Some(1)
            } else if [
                format!(":root{active}"),
                format!("{active}:root"),
                format!("body{active}"),
                format!("html{active}"),
            ]
            .contains(&s.to_owned())
            {
                Some(2)
            } else {
                None
            }
        })
        .max()
}

fn clean(text: &str) -> String {
    let mut p = Parser::new(text);
    let mut last = p.position();
    let mut out = String::new();
    while let Ok(token) = p.next_including_whitespace_and_comments().cloned() {
        if let Token::Comment(comment) = token {
            let span = p.slice_from(last);
            let len = comment.len() + if span.ends_with("*/") { 4 } else { 2 };
            out.push_str(&span[..span.len().saturating_sub(len)]);
            out.push(' ');
            last = p.position();
        }
    }
    out.push_str(p.slice_from(last));
    out.trim().to_owned()
}

fn resolve_var(name: &str, vars: &HashMap<String, Value>, depth: usize) -> Option<String> {
    resolve(&vars.get(name)?.text, vars, depth + 1)
}

fn resolve(text: &str, vars: &HashMap<String, Value>, depth: usize) -> Option<String> {
    if depth > 16 || text.len() > 4096 {
        return None;
    }
    let Some(at) = text.find("var(") else {
        return Some(text.to_owned());
    };
    let mut level = 1;
    let rest = &text[at + 4..];
    let end = rest.char_indices().find_map(|(i, c)| {
        if c == '(' {
            level += 1;
        }
        if c == ')' {
            level -= 1;
        }
        (level == 0).then_some(i)
    })?;
    let (name, fallback) = rest[..end]
        .split_once(',')
        .map_or((&rest[..end], None), |(n, v)| (n, Some(v)));
    let value =
        resolve_var(name.trim(), vars, depth).or_else(|| resolve(fallback?, vars, depth + 1))?;
    if at + value.len() + rest.len() - end > 4096 {
        return None;
    }
    resolve(
        &format!("{}{}{}", &text[..at], value, &rest[end + 1..]),
        vars,
        depth + 1,
    )
}

fn color(text: &str) -> Option<Rgba> {
    // svgtypes handles CSS colors, except percentage alpha in rgb()/rgba().
    let text = text.trim();
    if text.to_ascii_lowercase().starts_with("oklch(") {
        return oklch(text);
    }
    if text.eq_ignore_ascii_case("rebeccapurple") {
        return Some(Rgba::rgb(102, 51, 153));
    }
    let normalized;
    let mut value = text;
    if text.to_ascii_lowercase().starts_with("rgb")
        && let Some(body) = text.strip_suffix(')')
    {
        let split = body.rfind('/').or_else(|| {
            (body.matches(',').count() == 3)
                .then(|| body.rfind(','))
                .flatten()
        });
        if let Some(at) = split
            && let Some(alpha) = body[at + 1..].trim().strip_suffix('%')
        {
            let alpha = alpha.trim().parse::<f32>().ok()? / 100.0;
            if !alpha.is_finite() {
                return None;
            }
            normalized = format!("{}{alpha})", &body[..at + 1]);
            value = &normalized;
        }
    }
    let color: svgtypes::Color = value.parse().ok()?;
    Some(Rgba([color.red, color.green, color.blue, color.alpha]))
}

/// Oklab -> linear sRGB: https://bottosson.github.io/posts/oklab/ (Björn Ottosson).
fn oklch(text: &str) -> Option<Rgba> {
    let body = text.get(6..)?.strip_suffix(')')?.replace('/', " / ");
    let parts: Vec<_> = body.split_whitespace().collect();
    if parts.len() != 3 && !(parts.len() == 5 && parts[3] == "/") {
        return None;
    }
    let number = |s: &str, percent: f64| -> Option<f64> {
        let value = if let Some(v) = s.strip_suffix('%') {
            v.parse::<f64>().ok()? * percent / 100.0
        } else {
            s.parse().ok()?
        };
        value.is_finite().then_some(value)
    };
    let light = number(parts[0], 1.0)?.clamp(0.0, 1.0);
    let chroma = number(parts[1], 0.4)?.max(0.0);
    let mut hue = None;
    for (unit, scale) in [
        ("turn", 360.0),
        ("grad", 0.9),
        ("rad", 180.0 / std::f64::consts::PI),
        ("deg", 1.0),
        ("", 1.0),
    ] {
        if let Some(v) = parts[2].strip_suffix(unit).and_then(|v| number(v, 1.0)) {
            hue = Some(v * scale);
            break;
        }
    }
    let hue = hue?.rem_euclid(360.0).to_radians();
    let alpha = if parts.len() == 5 {
        number(parts[4], 1.0)?.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let (a, b) = (chroma * hue.cos(), chroma * hue.sin());
    let l = (light + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let m = (light - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let s = (light - 0.0894841775 * a - 1.2914855480 * b).powi(3);
    let rgb = [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s,
    ];
    if rgb.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let [r, g, b] = rgb.map(|v| {
        let v = v.clamp(0.0, 1.0);
        let srgb = if v <= 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (srgb * 255.0).round() as u8
    });
    Some(Rgba([r, g, b, (alpha * 255.0).round() as u8]))
}

fn length(text: &str) -> Option<f32> {
    let text = text.trim();
    let (value, scale) =
        if let Some(v) = text.strip_suffix("rem").or_else(|| text.strip_suffix("em")) {
            (v, 16.0)
        } else {
            (text.strip_suffix("px").unwrap_or(text), 1.0)
        };
    let n = value.parse::<f32>().ok()? * scale;
    n.is_finite().then_some(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn oklch_reference_colors_and_alpha() {
        assert_eq!(color("oklch(0 0 0)"), Some(Rgba::rgb(0, 0, 0)));
        assert_eq!(
            color("oklch(100% 0 0 / 50%)"),
            Some(Rgba([255, 255, 255, 128]))
        );
        assert_eq!(
            color("oklch(62.795536% 0.2576833 29.233885deg)"),
            Some(Rgba::rgb(255, 0, 0))
        );
        assert_ne!(color("oklch(65% 0.1 215)"), None);
        assert_eq!(color("oklch(NaN 0 0)"), None);
        assert_eq!(color("oklch(.5 .1 0 / NaN)"), None);
    }

    #[test]
    fn metadata_colors_references_fallbacks_and_sizes() {
        let css = r#"/** @name My Theme */
            :root { --brand: #5ac; --background-primary: rgb(10 20 30 / 50%);
              --background-secondary: hsl(120, 100%, 25%); --brand-500: var(--brand);
              --text-normal: var(--missing, #fed); --text-muted: rgba(80,90,100,0.5);
              --font-size: 18px; --radius: 10px; }
        "#;
        let result = parse(css, "fallback", true).unwrap();
        assert_eq!(result.theme.name, "My Theme");
        assert_eq!(result.theme.colors.accent, Rgba::rgb(85, 170, 204));
        assert_eq!(result.theme.colors.background, Rgba([10, 20, 30, 128]));
        assert_eq!(result.theme.colors.sidebar, Rgba::rgb(0, 128, 0));
        assert_eq!(result.theme.colors.text, Rgba::rgb(255, 238, 221));
        assert_eq!(result.theme.colors.text_muted, Rgba([80, 90, 100, 128]));
        assert_eq!(
            (result.theme.font.size, result.theme.layout.corner_radius),
            (18.0, 10.0)
        );
        assert!(result.mapped >= 7);
    }

    #[test]
    fn dark_light_scopes_hover_and_important() {
        let css = ":root {--background-primary:#111;--text-normal:#eee !important;} .theme-light {--background-primary:#fafafa;} .theme-dark {--background-primary:#222;--text-normal:#999;} .message:hover {--background-primary:#f00;}";
        assert_eq!(
            parse(css, "a", true).unwrap().theme.colors.background,
            Rgba::rgb(34, 34, 34)
        );
        assert_eq!(
            parse(css, "a", false).unwrap().theme.colors.background,
            Rgba::rgb(250, 250, 250)
        );
        assert_eq!(
            parse(css, "a", true).unwrap().theme.colors.text,
            Rgba::rgb(238, 238, 238)
        );
    }

    #[test]
    fn common_midnight_and_clearvision_variables() {
        let css = ":root {--blue-3:hsl(220,80%,60%);--accent-3:var(--blue-3);--bg-4:#101218;--bg-3:#181a20;--text-3:#c0c1c2;--text-4:#909192;}";
        let t = parse(css, "midnight.theme", true).unwrap().theme;
        assert_eq!(t.colors.background, Rgba::rgb(16, 18, 24));
        assert_eq!(t.colors.text, Rgba::rgb(192, 193, 194));
        let t = parse(
            ":root {--main-color:#2780e6;--danger-color:#982929;}",
            "ClearVision",
            true,
        )
        .unwrap()
        .theme;
        assert_eq!(t.colors.accent, Rgba::rgb(39, 128, 230));
        assert_eq!(t.colors.danger, Rgba::rgb(152, 41, 41));
    }

    #[test]
    fn cycles_do_not_hang_and_remote_imports_are_reported() {
        let css = "@import url('https://example.com/theme.css'); :root {--a:var(--b);--b:var(--a);--background-primary:var(--a);--main-color:#123456;--font-size:999px;--radius:-9px;}";
        let result = parse(css, "cycle", true).unwrap();
        assert_eq!(result.imports, 1);
        assert_eq!(
            result.theme.colors.background,
            Theme::nightshade().colors.background
        );
        assert_eq!(result.theme.colors.accent, Rgba::rgb(18, 52, 86));
        assert_eq!(result.theme.font.size, Theme::nightshade().font.size);
        assert_eq!(
            result.theme.layout.corner_radius,
            Theme::nightshade().layout.corner_radius
        );
        assert!(
            parse(
                "@import url('https://example.com/only.css');",
                "empty",
                true
            )
            .is_err()
        );
        assert!(
            parse(
                "body {background-image:url('file:///secret');}",
                "empty",
                true
            )
            .is_err()
        );
    }

    #[test]
    fn comments_strings_and_non_ascii_are_safe() {
        let css = "/**\n * @name Тёмная тема\n */\n:root { /* --main-color:red; */ --font:'x; }'; --main-color:#abc; }";
        let result = parse(css, "file", true).unwrap();
        assert_eq!(result.theme.name, "Тёмная тема");
        assert_eq!(result.theme.colors.accent, Rgba::rgb(170, 187, 204));
        assert!(parse("/* never closed :root { --main-color:#fff; }", "bad", true).is_err());
    }

    #[test]
    fn css_colors_units_comments_and_nested_imports() {
        let r = parse("@media screen { :root {--main-color:red;} } :root/* note */ {--main-color: rebeccapurple !important /* tail */; --font-size: 1.25rem; --radius:0.5em; --text-muted:rgb(10 20 30 / 25%);}","a",true).unwrap();
        assert_eq!(r.theme.colors.accent, Rgba::rgb(102, 51, 153));
        assert_eq!(r.theme.colors.text_muted, Rgba([10, 20, 30, 64]));
        assert_eq!(
            (r.theme.font.size, r.theme.layout.corner_radius),
            (20.0, 8.0)
        );
        let r = parse(":is(.theme-light, .theme-dark .theme-light) {--main-color:#fff;} :is(.theme-dark, .theme-light .theme-dark) {--main-color:#000;}","a",true).unwrap();
        assert_eq!(r.theme.colors.accent, Rgba::rgb(0, 0, 0));
        assert!(
            parse(
                &"x".repeat(super::super::MAX_THEME_FILE as usize + 1),
                "big",
                true
            )
            .is_err()
        );
        for value in [
            "NaNpx",
            "infpx",
            "url('file:///private')",
            "calc(2px + 2px)",
        ] {
            assert!(parse(&format!(":root {{--radius:{value};}}"), "bad", true).is_err());
        }
    }
}
