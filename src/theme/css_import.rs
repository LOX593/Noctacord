//! Bounded CSS dependency expansion. Only unconditional screen imports are applied.
use cssparser::{Delimiter, Parser, Token};
use reqwest::Url;
use std::ops::Range;

pub(super) struct Resolved {
    pub text: String,
    pub loaded: usize,
    attempted: usize,
    pub warnings: Vec<String>,
}

type Fetch<'a> = dyn FnMut(&str) -> Result<(String, Url), String> + 'a;

pub(super) fn load(text: &str, fetch: &mut Fetch<'_>) -> Result<Resolved, String> {
    let mut result = Resolved {
        text: String::new(),
        loaded: 0,
        attempted: 0,
        warnings: Vec::new(),
    };
    let mut budget = text.len();
    result.text = expand(text, None, &mut Vec::new(), fetch, &mut result, &mut budget)?;
    Ok(result)
}

fn expand(
    text: &str,
    base: Option<&Url>,
    stack: &mut Vec<String>,
    fetch: &mut Fetch<'_>,
    result: &mut Resolved,
    budget: &mut usize,
) -> Result<String, String> {
    let mut out = String::new();
    let mut last = 0;
    for (range, raw) in imports(text) {
        out.push_str(&assets(&text[last..range.start], base));
        let url = raw.and_then(|s| match base {
            Some(base) => base.join(&s).ok(),
            None => Url::parse(&s).ok(),
        });
        let imported = (|| {
            let url = url.ok_or("unsupported or conditional @import")?;
            if !super::background::valid_url(url.as_str()) {
                return Err("@import requires public HTTPS".into());
            }
            if stack.len() >= 6 || result.attempted >= 16 {
                return Err("CSS import depth/file limit reached".into());
            }
            if stack.iter().any(|s| s == url.as_str()) {
                return Err("cyclic CSS import".into());
            }
            result.attempted += 1;
            let (child, final_url) = fetch(url.as_str())?;
            *budget += child.len();
            if child.len() > 512 * 1024 || *budget > 2 * 1024 * 1024 {
                return Err("CSS import size limit reached".into());
            }
            result.loaded += 1;
            stack.push(url.to_string());
            // Track redirect destinations as well, so aliases cannot evade cycle checks.
            if final_url != url {
                stack.push(final_url.to_string());
            }
            let expanded = expand(&child, Some(&final_url), stack, fetch, result, budget);
            if final_url != url {
                stack.pop();
            }
            stack.pop();
            expanded
        })();
        match imported {
            Ok(child) => {
                out.push('\n');
                out.push_str(&child);
                out.push('\n');
            }
            Err(e) => {
                if result.warnings.len() < 32 {
                    result.warnings.push(e);
                }
                out.push_str(&text[range.clone()]);
            }
        }
        last = range.end;
    }
    out.push_str(&assets(&text[last..], base));
    if out.len() > 2 * 1024 * 1024 {
        return Err("Resolved CSS exceeds 2 MiB".into());
    }
    Ok(out)
}

fn imports(text: &str) -> Vec<(Range<usize>, Option<String>)> {
    let mut parser = Parser::new(text);
    let mut out = Vec::new();
    while !parser.is_exhausted() {
        let start = parser.position().byte_index();
        if let Ok(Token::AtKeyword(name)) = parser.next_including_whitespace_and_comments().cloned()
            && name.eq_ignore_ascii_case("import")
        {
            let url: Result<String, cssparser::ParseError<()>> =
                parser.parse_until_before(Delimiter::Semicolon, |p| {
                    let url = p.expect_url_or_string()?.to_string();
                    // shortcut: conditional layers/supports imports need a browser cascade;
                    // don't silently apply their rules to the wrong environment.
                    if !p.is_exhausted() {
                        let media = p.expect_ident_cloned()?;
                        if !media.eq_ignore_ascii_case("screen")
                            && !media.eq_ignore_ascii_case("all")
                        {
                            return Err(cssparser::ParseError::custom(()));
                        }
                    }
                    p.expect_exhausted()?;
                    Ok(url)
                });
            let _ = parser.try_parse(|p| p.expect_semicolon());
            out.push((start..parser.position().byte_index(), url.ok()));
        }
    }
    out
}

// Tokenize recursively so relative URLs in declarations are based on the fetched
// stylesheet, while comments, quoted content and @name metadata remain untouched.
fn assets(text: &str, base: Option<&Url>) -> String {
    let Some(base) = base else {
        return text.to_owned();
    };
    fn walk(
        p: &mut Parser<'_>,
        base: &Url,
        replacements: &mut Vec<(Range<usize>, String)>,
        depth: usize,
    ) {
        if depth >= 32 {
            return;
        }
        while !p.is_exhausted() {
            let start = p.position().byte_index();
            match p.next_including_whitespace_and_comments().cloned() {
                Ok(Token::UnquotedUrl(raw)) => {
                    if let Ok(url) = base.join(&raw) {
                        replacements.push((
                            start..p.position().byte_index(),
                            format!("url(\"{}\")", url.as_str().replace('"', "%22")),
                        ));
                    }
                }
                Ok(Token::Function(name)) if name.eq_ignore_ascii_case("url") => {
                    let value: Result<String, cssparser::ParseError<()>> =
                        p.parse_nested_block(|p| {
                            let s = p.expect_string_cloned()?.to_string();
                            p.expect_exhausted()?;
                            Ok(s)
                        });
                    if let Ok(url) = value
                        .and_then(|s| base.join(&s).map_err(|_| cssparser::ParseError::custom(())))
                    {
                        replacements.push((
                            start..p.position().byte_index(),
                            format!("url(\"{}\")", url.as_str().replace('"', "%22")),
                        ));
                    }
                }
                Ok(
                    Token::CurlyBracketBlock
                    | Token::SquareBracketBlock
                    | Token::ParenthesisBlock
                    | Token::Function(_),
                ) => {
                    let _: Result<(), cssparser::ParseError<()>> = p.parse_nested_block(|p| {
                        walk(p, base, replacements, depth + 1);
                        Ok(())
                    });
                }
                _ => {}
            }
        }
    }
    let mut replacements = Vec::new();
    walk(&mut Parser::new(text), base, &mut replacements, 0);
    let mut out = text.to_owned();
    for (range, value) in replacements.into_iter().rev() {
        out.replace_range(range, &value);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn imports_preserve_order_overrides_metadata_and_redirect_relative_assets() {
        let mut fetched = Vec::new();
        let result = load("/** @name Parent */\n@import 'https://example.com/base.css'; :root {--main-color:blue}", &mut |url| {
            fetched.push(url.to_owned());
            Ok((":root {--main-color:red; --background-image:url('../image.png')}".into(), Url::parse("https://example.com/css/base.css").unwrap()))
        }).unwrap();
        let report = super::super::css::parse_resolved(&result.text, "fallback", true).unwrap();
        assert_eq!(fetched.len(), 1);
        assert_eq!(report.theme.name, "Parent");
        assert_eq!(
            report.theme.colors.accent,
            super::super::Rgba::rgb(0, 0, 255)
        );
        assert_eq!(
            report.theme.background.unwrap().url,
            "https://example.com/image.png"
        );
        assert_eq!(result.loaded, 1);
    }
    #[test]
    fn cycles_conditions_and_comments_do_not_make_unbounded_requests() {
        let mut calls = 0;
        let result = load("/* @import 'https://bad.example/a'; */ @import 'https://example.com/a'; @import 'https://example.com/print' print; body{content:\"@import 'https://bad.example/b';\"}", &mut |url| {
            calls += 1;
            Ok(("@import 'a'; :root {--main-color:red}".into(), Url::parse(url).unwrap()))
        }).unwrap();
        assert_eq!(calls, 1);
        assert_eq!(result.warnings.len(), 2);
        assert_eq!(result.loaded, 1);
    }
    #[test]
    #[ignore = "downloads current upstream themes; set NOCTA_CSS_RESEARCH"]
    fn real_catalog_themes() {
        let dir = std::path::PathBuf::from(std::env::var("NOCTA_CSS_RESEARCH").unwrap());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        for (name, dark) in [
            ("clearvision", true),
            ("midnight", true),
            ("frosted", true),
            ("nier", false),
            ("basic", true),
            ("darkmatter", true),
            ("discordplus", true),
        ] {
            let css = std::fs::read_to_string(dir.join(format!("{name}.css"))).unwrap();
            let result = load(&css, &mut |url| {
                runtime.block_on(async {
                    let (bytes, url) =
                        super::super::background::download_limited(url, 512 * 1024).await?;
                    Ok((String::from_utf8(bytes).map_err(|e| e.to_string())?, url))
                })
            })
            .unwrap();
            let report = super::super::css::parse_resolved(&result.text, name, dark).unwrap();
            println!(
                "{name}: mapped={}, loaded={}, skipped={}, warnings={:?}",
                report.mapped, result.loaded, report.imports, result.warnings
            );
            assert!(result.loaded > 0, "{name}: no dependency loaded");
            assert!(
                report.mapped >= if name == "discordplus" { 3 } else { 4 },
                "{name}: insufficient mapping"
            );
            if name != "midnight" {
                assert!(
                    report.theme.background.is_some(),
                    "{name}: missing background"
                );
            }
            std::fs::write(
                dir.join(format!("{name}.toml")),
                toml::to_string_pretty(&report.theme).unwrap(),
            )
            .unwrap();
        }
    }
    #[test]
    fn relative_nested_imports_and_failed_fetches_are_reported() {
        let mut calls = Vec::new();
        let result = load("@import 'https://example.com/css/a.css';", &mut |url| {
            calls.push(url.to_owned());
            if url.ends_with("a.css") {
                Ok((
                    "@import './b.css'; :root {--main-color:red}".into(),
                    Url::parse(url).unwrap(),
                ))
            } else {
                Err("HTTP 404".into())
            }
        })
        .unwrap();
        assert_eq!(
            calls,
            [
                "https://example.com/css/a.css",
                "https://example.com/css/b.css"
            ]
        );
        assert_eq!(result.warnings, ["HTTP 404"]);
        assert_eq!(result.loaded, 1);
    }
    #[test]
    fn failed_requests_and_deep_assets_are_bounded() {
        let text = "@import 'https://example.com/missing';".repeat(50);
        let mut calls = 0;
        let result = load(&text, &mut |_| {
            calls += 1;
            Err("unavailable".into())
        })
        .unwrap();
        assert_eq!(calls, 16);
        assert_eq!(result.warnings.len(), 32);
        let deep = format!("{}url('a.png'){}", "f(".repeat(200), ")".repeat(200));
        assert_eq!(
            assets(
                &deep,
                Some(&Url::parse("https://example.com/a.css").unwrap())
            ),
            deep
        );
    }
    #[test]
    fn local_and_oversized_imports_are_rejected() {
        let mut calls = 0;
        let result = load(
            "@import 'file:///secret'; @import 'https://example.com/a';",
            &mut |url| {
                calls += 1;
                Ok(("x".repeat(512 * 1024 + 1), Url::parse(url).unwrap()))
            },
        )
        .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(result.warnings.len(), 2);
        assert_eq!(result.loaded, 0);
    }
}
