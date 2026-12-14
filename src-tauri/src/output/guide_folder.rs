//! A recording file's guide folder in the output folder (ADR-0007 point 2):
//! `YYYY-MM-DD HH-MM <title>`, named from the recording's Start and the
//! guide's title, where Generate saves `guide.md` and `guide.pdf`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The longest path Windows opens without the long-path prefix: 260 UTF-16
/// units with the terminating NUL.
const MAX_PATH: usize = 259;
/// The deepest file the app writes in a guide folder, after its separator.
const DEEPEST: &str = "/bilder/step_NN.png";
/// The longest number a taken name gets.
const SUFFIX: &str = " (99)";
const LAST_SUFFIX: u32 = 99;
/// What the app writes in a guide folder; generating again clears only these.
const MADE: [&str; 3] = ["guide.md", "guide.pdf", "bilder"];
/// The longest guide title in a folder name, in characters.
const TITLE_CHARS: usize = 50;
const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// Where a recording's guide goes: the folder it stored, if that is still a
/// directory (cleared of the files the app makes there), or a new one. A
/// stored folder named from another title is renamed to `title`'s name; if
/// that fails (Explorer shows it), it keeps its name. The `bool` is true when
/// the folder is not the stored one, which the caller stores.
pub fn resolve(
    output_dir: &Path,
    stored: Option<&str>,
    started_at: &str,
    title: &str,
) -> io::Result<(PathBuf, bool)> {
    resolve_with(output_dir, stored, started_at, title, |from, to| {
        fs::rename(from, to)
    })
}

/// `resolve`, renaming a stored folder with `rename`.
pub(crate) fn resolve_with(
    output_dir: &Path,
    stored: Option<&str>,
    started_at: &str,
    title: &str,
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> io::Result<(PathBuf, bool)> {
    if let Some(folder) = stored.map(PathBuf::from).filter(|p| p.is_dir()) {
        let (folder, renamed) = renamed(folder, started_at, title, rename);
        for made in MADE {
            let path = folder.join(made);
            let removed = if path.is_dir() {
                fs::remove_dir_all(&path)
            } else {
                fs::remove_file(&path)
            };
            match removed {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        return Ok((folder, renamed));
    }
    fs::create_dir_all(output_dir)?;
    let output_dir = std::path::absolute(output_dir)?;
    let base = name(&output_dir, started_at, title);
    for n in 1..=LAST_SUFFIX {
        let folder = numbered(&output_dir, &base, n);
        match fs::create_dir(&folder) {
            Ok(()) => return Ok((folder, true)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        format!("{LAST_SUFFIX} guide folders named {base}"),
    ))
}

/// `folder`, renamed to `title`'s name (with the first free number) unless it
/// has that name already; unchanged if the rename fails.
fn renamed(
    folder: PathBuf,
    started_at: &str,
    title: &str,
    rename: impl Fn(&Path, &Path) -> io::Result<()>,
) -> (PathBuf, bool) {
    let (Some(parent), Some(current)) = (folder.parent(), folder.file_name()) else {
        return (folder, false);
    };
    let base = name(parent, started_at, title);
    let current = current.to_string_lossy();
    let is_named =
        (1..=LAST_SUFFIX).any(|n| current == numbered(Path::new(""), &base, n).to_string_lossy());
    if is_named {
        return (folder, false);
    }
    let Some(to) = (1..=LAST_SUFFIX)
        .map(|n| numbered(parent, &base, n))
        .find(|p| !p.exists())
    else {
        return (folder, false);
    };
    match rename(&folder, &to) {
        Ok(()) => (to, true),
        Err(e) => {
            log::warn!("guide folder not renamed, keeping the old name: {e}");
            (folder, false)
        }
    }
}

/// `base` in `dir`, with ` (n)` from the second on.
fn numbered(dir: &Path, base: &str, n: u32) -> PathBuf {
    match n {
        1 => dir.join(base),
        n => dir.join(format!("{base} ({n})")),
    }
}

/// `YYYY-MM-DD HH-MM <title>`, cleaned for Windows and cut so that the
/// deepest file in it, with a taken name's number, stays under `MAX_PATH`.
fn name(output_dir: &Path, started_at: &str, title: &str) -> String {
    let date = chrono::DateTime::parse_from_rfc3339(started_at)
        .map(|t| t.format("%Y-%m-%d %H-%M").to_string())
        .unwrap_or_default();
    let title: String = short(title)
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let units = |s: &str| s.encode_utf16().count();
    let budget = MAX_PATH
        .saturating_sub(units(&output_dir.to_string_lossy()) + 1 + units(DEEPEST) + units(SUFFIX));
    // A name is at most 255 UTF-16 units on Windows and 255 bytes on Linux.
    let fits = |s: &str| units(s) <= budget && s.len() <= 255 - SUFFIX.len();
    let mut name = format!("{date} {title}");
    while !fits(&name) && name.pop().is_some() {}
    let mut name = name.trim_end_matches(['.', ' ']).to_string();
    if name.is_empty() {
        name = "Anleitung".to_string();
    }
    if is_reserved(&name) {
        name.push('_');
    }
    name
}

/// `title`, at most `TITLE_CHARS` characters, cut after the last whole word
/// that fits (a single longer word is cut at the limit).
fn short(title: &str) -> String {
    let title = title.trim();
    if title.chars().count() <= TITLE_CHARS {
        return title.to_string();
    }
    let cut: String = title.chars().take(TITLE_CHARS).collect();
    let word_ends = title
        .chars()
        .nth(TITLE_CHARS)
        .is_some_and(char::is_whitespace);
    let cut = match cut.rfind(char::is_whitespace) {
        Some(i) if !word_ends => &cut[..i],
        _ => &cut,
    };
    cut.trim_end().to_string()
}

/// A name Windows keeps for a device, with or without an extension.
fn is_reserved(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    RESERVED.contains(&stem.as_str())
        || ["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p)
                .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit() && c != '0'))
        })
}

#[cfg(test)]
mod tests;
