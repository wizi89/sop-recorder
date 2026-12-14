use std::fs;
use std::path::Path;

/// Save the server-returned markdown as guide.md in the output directory.
pub fn save_markdown(output_dir: &Path, markdown: &str) -> Result<(), std::io::Error> {
    let path = output_dir.join("guide.md");
    fs::write(&path, markdown)?;
    log::info!("Markdown saved: {}", path.display());
    Ok(())
}

/// The guide's title: the `title` in the YAML front matter the server's
/// markdown starts with (docs/server-contract.md). None without one.
pub fn title(markdown: &str) -> Option<String> {
    let mut lines = markdown.lines();
    if lines.next()?.trim_end() != "---" {
        return None;
    }
    let value = lines
        .take_while(|l| l.trim_end() != "---")
        .find_map(|l| l.strip_prefix("title:"))?
        .trim();
    let value = if let Some(v) = value.strip_prefix('"').and_then(|v| v.strip_suffix('"')) {
        v.replace("\\\"", "\"").replace("\\\\", "\\")
    } else if let Some(v) = value.strip_prefix('\'').and_then(|v| v.strip_suffix('\'')) {
        v.replace("''", "'")
    } else {
        value.to_string()
    };
    let value = value.trim();
    (!value.is_empty()).then(|| value.to_string())
}

#[cfg(test)]
mod tests {
    use super::title;

    #[test]
    fn the_title_is_read_from_the_front_matter() {
        let md = "---\nsteps: 3\ntitle: Zwischen Desktop und Downloads wechseln\n---\n# x\n";
        assert_eq!(
            title(md).as_deref(),
            Some("Zwischen Desktop und Downloads wechseln")
        );
    }

    #[test]
    fn a_quoted_title_loses_its_quotes() {
        assert_eq!(
            title("---\r\ntitle: \"Rechnung: buchen\"\r\n---\r\n").as_deref(),
            Some("Rechnung: buchen")
        );
        assert_eq!(
            title("---\ntitle: 'Max'' Rechnung'\n---\n").as_deref(),
            Some("Max' Rechnung")
        );
    }

    #[test]
    fn without_front_matter_or_title_there_is_none() {
        assert_eq!(title("# Rechnung buchen\ntitle: nein\n"), None);
        assert_eq!(title("---\nsteps: 3\n---\ntitle: nein\n"), None);
        assert_eq!(title("---\ntitle:  \n---\n"), None);
    }
}
