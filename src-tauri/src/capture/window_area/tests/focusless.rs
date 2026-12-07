//! #129: which windows the password check does not hold to "checked twice".

use super::*;

const CARD: isize = 50;
const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
const WS_EX_NOACTIVATE: u32 = 0x0800_0000;

fn hover_card() -> WindowInfo {
    WindowInfo {
        popup: true,
        focusless: true,
        ..window(
            CARD,
            Rect::new(820, 60, 1100, 160),
            "Chrome_WidgetWin_1",
            20,
        )
    }
}

#[test]
fn only_no_activate_makes_a_window_focusless() {
    assert!(takes_no_focus(WS_EX_NOACTIVATE));
    assert!(takes_no_focus(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW));
    assert!(
        !takes_no_focus(WS_EX_TOOLWINDOW),
        "a tool window can take focus"
    );
    assert!(!takes_no_focus(0));
}

#[test]
fn a_window_focusless_in_both_snapshots_is_focusless() {
    let mut windows = desktop();
    windows.insert(0, hover_card());
    let s = snapshot(BROWSER, Some(BROWSER), windows);
    assert_eq!(focusless_windows(&merge(&s, &s)), vec![CARD]);
}

/// A card that shows up during the pixel read is in one snapshot only.
#[test]
fn a_focusless_window_in_one_snapshot_only_is_focusless() {
    let before = snapshot(BROWSER, Some(BROWSER), desktop());
    let mut after = before.clone();
    after.windows.insert(0, hover_card());
    assert_eq!(focusless_windows(&merge(&before, &after)), vec![CARD]);
}

/// A new browser page window takes focus: it is still held to "checked
/// twice". So is a window that took focus in either snapshot.
#[test]
fn a_window_that_takes_focus_in_either_snapshot_is_not_focusless() {
    let mut windows = desktop();
    windows.insert(0, hover_card());
    let before = snapshot(BROWSER, Some(BROWSER), windows);
    let mut after = before.clone();
    after.windows[0].focusless = false;
    assert!(focusless_windows(&merge(&before, &after)).is_empty());
    assert!(focusless_windows(&merge(&after, &before)).is_empty());
    let plain = snapshot(BROWSER, Some(BROWSER), desktop());
    assert!(focusless_windows(&merge(&plain, &plain)).is_empty());
}
