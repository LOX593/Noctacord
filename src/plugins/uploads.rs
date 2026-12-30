//! Independent native implementation of anonymous upload names. Never rename local files.
use super::{Plugin, enabled, opt_choice, opt_text};
use crate::backend::UploadFile;

fn extension(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let Some((stem, ext)) = name.rsplit_once('.') else { return String::new() };
    if stem.is_empty() || ext.is_empty() || ext.len() > 16 || !ext.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return String::new();
    }
    if stem.ends_with(".tar") { format!(".tar.{ext}") } else { format!(".{ext}") }
}

fn anonymous_name(original: &str, method: usize, consistent: &str) -> Result<String, String> {
    let base = match method {
        1 => {
            let safe: String = consistent.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).take(64).collect();
            if safe.is_empty() { "file".into() } else { safe }
        }
        2 => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis().to_string(),
        _ => {
            let mut bytes = [0u8; 8];
            getrandom::fill(&mut bytes).map_err(|e| format!("Could not generate an anonymous file name: {e}"))?;
            bytes.iter().map(|b| format!("{b:02x}")).collect()
        }
    };
    Ok(format!("{base}{}", extension(original)))
}

pub fn anonymise(files: &mut [UploadFile]) -> Result<(), String> {
    if !enabled(Plugin::AnonymiseFileNames) { return Ok(()) }
    let method = opt_choice(Plugin::AnonymiseFileNames, "method");
    let name = opt_text(Plugin::AnonymiseFileNames, "name");
    anonymise_with(files, method, &name)
}

fn anonymise_with(files: &mut [UploadFile], method: usize, name: &str) -> Result<(), String> {
    for file in files {
        let replacement = anonymous_name(&file.filename, method, name)?;
        file.spoiler |= file.filename.starts_with("SPOILER_");
        file.filename = replacement;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_spoilers_alt_text_and_original_file_sources() {
        use crate::backend::UploadSource;
        let path = std::path::PathBuf::from("C:/private/secret.png");
        let mut files = [UploadFile { source: UploadSource::Path(path.clone()), filename: "SPOILER_secret.png".into(), spoiler: false, description: Some("Alt text".into()) }];
        anonymise_with(&mut files, 1, "file").unwrap();
        assert_eq!(files[0].filename, "file.png");
        assert!(files[0].spoiler);
        assert_eq!(files[0].description.as_deref(), Some("Alt text"));
        assert!(matches!(&files[0].source, UploadSource::Path(p) if *p == path));
    }

    #[test]
    fn removes_original_names_but_keeps_safe_extensions() {
        for (original, expected) in [("secret.png", "file.png"), ("report.tar.gz", "file.tar.gz"), ("README", "file"), (".secret", "file"), ("a.bad ext", "file"), ("C:\\private\\report.PDF", "file.PDF")] {
            assert_eq!(anonymous_name(original, 1, "file").unwrap(), expected);
        }
        assert_eq!(anonymous_name("secret.png", 1, "../../\r\n").unwrap(), "file.png");
    }

    #[test]
    fn random_and_timestamp_names_are_valid_and_keep_archive_type() {
        let a = anonymous_name("secret.tar.gz", 0, "").unwrap();
        let b = anonymous_name("secret.tar.gz", 0, "").unwrap();
        assert_ne!(a, b);
        assert_eq!(a.len(), 23);
        assert!(a[..16].bytes().all(|b| b.is_ascii_hexdigit()));
        let time = anonymous_name("secret.txt", 2, "").unwrap();
        assert!(time.strip_suffix(".txt").unwrap().parse::<u128>().is_ok());
    }
}
