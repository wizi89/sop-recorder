//! A recording file's guide folder gets `bilder/` (ADR-0007 point 2): the
//! screenshots of its steps with their boxes burned in, written with each
//! Generate and never kept in step with later edits.

use std::fs;
use std::path::Path;

use crate::store::read;

use super::redact;

/// The folder in the guide folder that holds the images.
pub(super) const DIR: &str = "bilder";

/// Write `step_NN.png` into `dir` for every step of the recording file, its
/// boxes burned in. A step whose boxes cannot be applied is left out, never
/// written without them; only its number is logged.
pub(super) fn write(conn: &rusqlite::Connection, dir: &Path) -> Result<(), String> {
    let steps = read::steps(conn).map_err(|e| format!("steps not readable: {e}"))?;
    fs::create_dir_all(dir).map_err(|e| format!("no {DIR} folder: {e}"))?;
    for step in steps {
        let order = step.order;
        match redact::redacted_step(conn, order) {
            Ok(png) => fs::write(dir.join(file_name(order)), png)
                .map_err(|e| format!("image of step {order} not written: {e}"))?,
            Err(_) => log::warn!("generate: step {order} left out of {DIR}"),
        }
    }
    Ok(())
}

fn file_name(order: u32) -> String {
    format!("step_{order:02}.png")
}

/// Point every markdown link whose file name is `step_NN.png`, under any
/// directory or host, at `bilder/step_NN.png`. Other links stay as they are.
pub(super) fn relink(markdown: &str) -> String {
    let mut out = String::with_capacity(markdown.len());
    let mut rest = markdown;
    while let Some(at) = rest.find("](") {
        let start = at + 2;
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let end = rest.find([')', ' ', '\n']).unwrap_or(rest.len());
        let target = &rest[..end];
        let name = target.rsplit(['/', '\\']).next().unwrap_or(target);
        match step_order(name) {
            Some(order) => out.push_str(&format!("{DIR}/{}", file_name(order))),
            None => out.push_str(target),
        }
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// The step number in `step_NN.png`.
fn step_order(name: &str) -> Option<u32> {
    let digits = name.strip_prefix("step_")?.strip_suffix(".png")?;
    // Digits only: `parse` alone would take `step_+1.png`; an empty number fails it.
    match digits.bytes().all(|b| b.is_ascii_digit()) {
        true => digits.parse().ok(),
        false => None,
    }
}

#[cfg(test)]
mod tests {
    use super::relink;

    #[test]
    fn a_step_image_link_points_into_bilder() {
        assert_eq!(
            relink("![a](images/step_01.png) ![b](https://x.example/g/step_12.png \"t\")"),
            "![a](bilder/step_01.png) ![b](bilder/step_12.png \"t\")"
        );
    }

    #[test]
    fn other_links_stay() {
        let md = "[Hilfe](https://x.example/step_01.html) ![logo](logo.png) ![x](mystep_01.png) \
            ![y](step_+1.png) ![z](step_.png)";
        assert_eq!(relink(md), md);
    }
}
