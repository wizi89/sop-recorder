use super::*;
use std::fs;
use tempfile::tempdir;

const START: &str = "2026-12-13T10:05:00+01:00";

/// The name of the folder `resolve` made in `out` for `title`.
fn made(out: &Path, title: &str) -> String {
    let (folder, new) = resolve(out, None, START, title).unwrap();
    assert!(new);
    assert!(folder.is_dir());
    assert_eq!(folder.parent(), Some(out));
    folder.file_name().unwrap().to_string_lossy().into_owned()
}

fn utf16_len(path: &Path) -> usize {
    path.as_os_str().to_string_lossy().encode_utf16().count()
}

#[test]
fn the_folder_is_named_from_start_and_title() {
    let out = tempdir().unwrap();
    assert_eq!(
        made(out.path(), "Rechnung buchen"),
        "2026-12-13 10-05 Rechnung buchen"
    );
}

#[test]
fn characters_windows_forbids_in_names_are_replaced() {
    let out = tempdir().unwrap();
    assert_eq!(
        made(out.path(), "a<b>c:d\"e/f\\g|h?i*j\tk"),
        "2026-12-13 10-05 a_b_c_d_e_f_g_h_i_j_k"
    );
}

#[test]
fn a_trailing_dot_or_space_is_dropped() {
    let out = tempdir().unwrap();
    assert_eq!(made(out.path(), "Bericht. . "), "2026-12-13 10-05 Bericht");
}

#[test]
fn a_reserved_name_as_title_still_gives_a_usable_folder() {
    let out = tempdir().unwrap();
    assert_eq!(made(out.path(), "CON"), "2026-12-13 10-05 CON");
    assert_eq!(made(out.path(), "nul.txt"), "2026-12-13 10-05 nul.txt");
}

#[test]
fn an_empty_title_leaves_the_date_without_a_trailing_space() {
    let out = tempdir().unwrap();
    assert_eq!(made(out.path(), " "), "2026-12-13 10-05");
}

#[test]
fn a_title_of_50_characters_is_kept_whole() {
    let out = tempdir().unwrap();
    let title = format!("{} Ende", "x".repeat(45));
    assert_eq!(
        made(out.path(), &title),
        format!("2026-12-13 10-05 {title}")
    );
}

#[test]
fn a_longer_title_is_cut_at_the_last_whole_word_within_50_characters() {
    let out = tempdir().unwrap();
    // 51 characters: "Ende" would end at 51.
    let title = format!("{} Ende", "x".repeat(46));
    assert_eq!(
        made(out.path(), &title),
        format!("2026-12-13 10-05 {}", "x".repeat(46))
    );
    assert_eq!(
        made(
            out.path(),
            "Zwischen Desktop und Downloads im Explorer wechseln"
        ),
        "2026-12-13 10-05 Zwischen Desktop und Downloads im Explorer"
    );
}

#[test]
fn a_single_word_over_50_characters_is_cut_at_50() {
    let out = tempdir().unwrap();
    assert_eq!(
        made(out.path(), &"Ü".repeat(60)),
        format!("2026-12-13 10-05 {}", "Ü".repeat(50))
    );
}

#[test]
fn a_cut_title_is_still_cleaned_for_windows() {
    let out = tempdir().unwrap();
    let title = format!("Rechnung: {} buchen", "x".repeat(45));
    assert_eq!(made(out.path(), &title), "2026-12-13 10-05 Rechnung_");
}

#[test]
fn an_overlong_title_is_cut_so_a_step_image_stays_under_260_characters() {
    let tmp = tempdir().unwrap();
    let units = utf16_len(tmp.path());
    // An output folder so deep that the 50 characters do not fit.
    let out = tmp.path().join("o".repeat(200 - units));
    let title = "Ü".repeat(50);
    let first = made(&out, &title);
    assert!(first.starts_with("2026-12-13 10-05 ÜÜÜ"), "{first}");
    assert!(first.chars().count() < 17 + 50, "{first}");
    // The taken name's " (2)" must fit as well.
    let second = made(&out, &title);
    assert_eq!(second, format!("{first} (2)"));
    for name in [first, second] {
        let image = out.join(name).join("bilder").join("step_99.png");
        assert!(utf16_len(&image) < 260, "{}", utf16_len(&image));
    }
}

#[test]
fn a_taken_name_gets_a_number() {
    let out = tempdir().unwrap();
    fs::create_dir(out.path().join("2026-12-13 10-05 Rechnung buchen")).unwrap();
    fs::write(out.path().join("2026-12-13 10-05 Rechnung buchen (2)"), b"").unwrap();
    assert_eq!(
        made(out.path(), "Rechnung buchen"),
        "2026-12-13 10-05 Rechnung buchen (3)"
    );
}

#[test]
fn a_missing_output_folder_is_made() {
    let out = tempdir().unwrap();
    let nested = out.path().join("Anleitungen");
    assert_eq!(made(&nested, "x"), "2026-12-13 10-05 x");
}

#[test]
fn the_stored_folder_is_reused_and_cleared_of_the_guide_only() {
    let out = tempdir().unwrap();
    let (folder, _) = resolve(out.path(), None, START, "Rechnung").unwrap();
    fs::write(folder.join("guide.md"), b"old").unwrap();
    fs::write(folder.join("guide.pdf"), b"old").unwrap();
    fs::create_dir_all(folder.join("bilder")).unwrap();
    fs::write(folder.join("bilder").join("step_01.png"), b"old").unwrap();
    fs::write(folder.join("notizen.txt"), b"mine").unwrap();
    let stored = folder.to_string_lossy().into_owned();

    let (again, new) = resolve(out.path(), Some(&stored), START, "Rechnung").unwrap();

    assert_eq!((again.as_path(), new), (folder.as_path(), false));
    assert!(!folder.join("guide.md").exists());
    assert!(!folder.join("guide.pdf").exists());
    assert!(!folder.join("bilder").exists());
    assert!(folder.join("notizen.txt").exists());
}

#[test]
fn a_moved_or_renamed_folder_is_replaced_by_a_new_one() {
    let out = tempdir().unwrap();
    let (folder, _) = resolve(out.path(), None, START, "Rechnung").unwrap();
    let stored = folder.to_string_lossy().into_owned();
    fs::rename(&folder, out.path().join("umbenannt")).unwrap();

    let (again, new) = resolve(out.path(), Some(&stored), START, "Rechnung").unwrap();

    assert!(new);
    assert!(again.is_dir());
    assert_eq!(again.file_name().unwrap(), "2026-12-13 10-05 Rechnung");
}

#[test]
fn the_folder_is_an_absolute_path() {
    let out = tempdir().unwrap();
    let (folder, _) = resolve(out.path(), None, START, "x").unwrap();
    assert!(folder.is_absolute());
}

#[test]
fn generating_again_with_a_new_title_renames_the_folder() {
    let out = tempdir().unwrap();
    let (folder, _) = resolve(out.path(), None, START, "Rechnung").unwrap();
    fs::write(folder.join("guide.md"), b"old").unwrap();
    fs::write(folder.join("notizen.txt"), b"mine").unwrap();
    let stored = folder.to_string_lossy().into_owned();

    let (again, changed) = resolve(out.path(), Some(&stored), START, "Gutschrift").unwrap();

    assert!(changed);
    assert_eq!(again, out.path().join("2026-12-13 10-05 Gutschrift"));
    assert!(!folder.exists());
    assert!(again.join("notizen.txt").exists());
    assert!(!again.join("guide.md").exists());
}

#[test]
fn a_renamed_folder_takes_a_number_when_the_new_name_is_taken() {
    let out = tempdir().unwrap();
    let (folder, _) = resolve(out.path(), None, START, "Rechnung").unwrap();
    fs::create_dir(out.path().join("2026-12-13 10-05 Gutschrift")).unwrap();
    let stored = folder.to_string_lossy().into_owned();

    let (again, _) = resolve(out.path(), Some(&stored), START, "Gutschrift").unwrap();

    assert_eq!(again, out.path().join("2026-12-13 10-05 Gutschrift (2)"));
}

#[test]
fn a_folder_with_a_number_and_the_same_title_is_not_renamed() {
    let out = tempdir().unwrap();
    fs::create_dir(out.path().join("2026-12-13 10-05 Rechnung")).unwrap();
    let (folder, _) = resolve(out.path(), None, START, "Rechnung").unwrap();
    assert!(folder.ends_with("2026-12-13 10-05 Rechnung (2)"));
    let stored = folder.to_string_lossy().into_owned();

    let (again, changed) = resolve(out.path(), Some(&stored), START, "Rechnung").unwrap();

    assert_eq!((again, changed), (folder, false));
}

#[test]
fn a_failed_rename_keeps_the_old_folder() {
    let out = tempdir().unwrap();
    let (folder, _) = resolve(out.path(), None, START, "Rechnung").unwrap();
    fs::write(folder.join("guide.md"), b"old").unwrap();
    let stored = folder.to_string_lossy().into_owned();
    // What Windows does while Explorer shows the folder.
    let locked = |_: &Path, _: &Path| Err(io::Error::other("in use"));

    let (again, changed) =
        resolve_with(out.path(), Some(&stored), START, "Gutschrift", locked).unwrap();

    assert_eq!((again.as_path(), changed), (folder.as_path(), false));
    assert!(!folder.join("guide.md").exists());
    assert!(!out.path().join("2026-12-13 10-05 Gutschrift").exists());
}
