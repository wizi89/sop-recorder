//! A recording file's guide folder in the output folder (ADR-0007 point 2):
//! `YYYY-MM-DD HH-MM <title>`, named from the recording's Start, where
//! Generate saves `guide.md` and `guide.pdf`.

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
const RESERVED: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];

/// Where a recording's guide goes: the folder it stored, if that is still a
/// directory (cleared of the files the app makes there), or a new one. The
/// `bool` is true for a new folder, which the caller stores.
pub fn resolve(
    output_dir: &Path,
    stored: Option<&str>,
    started_at: &str,
    title: &str,
) -> io::Result<(PathBuf, bool)> {
    if let Some(folder) = stored.map(PathBuf::from).filter(|p| p.is_dir()) {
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
        return Ok((folder, false));
    }
    fs::create_dir_all(output_dir)?;
    let output_dir = std::path::absolute(output_dir)?;
    let base = name(&output_dir, started_at, title);
    for n in 1..=LAST_SUFFIX {
        let folder = match n {
            1 => output_dir.join(&base),
            n => output_dir.join(format!("{base} ({n})")),
        };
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

/// `YYYY-MM-DD HH-MM <title>`, cleaned for Windows and cut so that the
/// deepest file in it, with a taken name's number, stays under `MAX_PATH`.
fn name(output_dir: &Path, started_at: &str, title: &str) -> String {
    let date = chrono::DateTime::parse_from_rfc3339(started_at)
        .map(|t| t.format("%Y-%m-%d %H-%M").to_string())
        .unwrap_or_default();
    let title: String = title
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
