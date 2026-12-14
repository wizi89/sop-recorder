use crate::state::RecordingStatus;

/// Relaunch the app.
///
/// macOS applies a newly granted Screen Recording or Accessibility permission
/// only to a fresh process, so the honest first-run flow is one deliberate
/// restart the user chooses rather than two they stumble into.
#[tauri::command]
pub fn restart_app(app: tauri::AppHandle) {
    log::info!("Restarting to pick up newly granted permissions");
    // `restart` starts the new process before this one exits. Still holding
    // the single-instance lock, the new one would take itself for a second
    // launch, hand over to this one and quit -- and no app would come back.
    tauri_plugin_single_instance::destroy(&app);
    app.restart();
}

/// Show a window and give it focus.
pub fn bring_to_front(app: &tauri::AppHandle, label: &str) {
    use tauri::Manager;
    if let Some(window) = app.get_webview_window(label) {
        let _ = window.unminimize();
        let _ = window.show();
        // On Windows, foreground-lock rules may turn this into a flashing
        // taskbar button rather than a raised window. Accepted: it still
        // points the user at the app.
        let _ = window.set_focus();
    }
}

/// The app was launched again while running: point the user at the copy they
/// already have instead of starting a second one -- which would bring its own
/// settings writes, keyring migration and, worst, a second recorder able to
/// record the same session in parallel.
pub fn focus_running_instance(app: &tauri::AppHandle) {
    log::info!("Second launch; raising the running instance");
    raise_app(app);
}

/// Show the app's window: the main window, or the bar while recording.
pub fn raise_app(app: &tauri::AppHandle) {
    let bar_visible = crate::recording_bar::is_visible(app);
    bring_to_front(app, window_to_raise(bar_visible));
}

/// What closing a window does.
#[derive(Debug, PartialEq)]
pub enum CloseAction {
    /// Let the window close.
    Pass,
    /// Keep the app running in the tray: hide the window instead.
    Hide { show_hint: bool },
}

/// Only the main window goes to the tray; the hint about it comes once.
pub fn close_action(label: &str, hint_shown: bool) -> CloseAction {
    if label == "main" {
        CloseAction::Hide {
            show_hint: !hint_shown,
        }
    } else {
        CloseAction::Pass
    }
}

/// How "Beenden" in the tray menu quits.
#[derive(Debug, PartialEq)]
pub enum QuitPlan {
    /// Stop the running recording the way the Stop button does, then exit, so
    /// the recording file holds its Stop and stays an unfinished recording.
    StopThenExit,
    /// A Stop is already running (`AppState::stopping`): wait for it to write
    /// the in-flight captures and the Stop, then exit.
    WaitForStopThenExit,
    Exit,
}

pub fn quit_plan(status: &RecordingStatus, stopping: bool) -> QuitPlan {
    if *status == RecordingStatus::Recording {
        QuitPlan::StopThenExit
    } else if stopping {
        QuitPlan::WaitForStopThenExit
    } else {
        QuitPlan::Exit
    }
}

/// The settings store key that remembers the close-to-tray hint was shown.
const HINT_SHOWN_KEY: &str = "close_to_tray_hint_shown";

/// Closing the main window hides it; the app keeps running in the tray, and
/// "Beenden" in the tray menu quits. Tauri only exits once every window is
/// gone, and the recording bar lives hidden for the app's whole life, so the
/// process stays alive anyway -- the tray icon is what keeps it from running
/// with nothing on screen, and a second launch shows the hidden window again.
pub fn hide_main_on_close(window: &tauri::Window, event: &tauri::WindowEvent) {
    use tauri::Manager;
    use tauri_plugin_store::StoreExt;
    let tauri::WindowEvent::CloseRequested { api, .. } = event else {
        return;
    };
    let store = window.app_handle().store("settings.json").ok();
    let hint_shown = store
        .as_ref()
        .and_then(|s| s.get(HINT_SHOWN_KEY))
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let CloseAction::Hide { show_hint } = close_action(window.label(), hint_shown) else {
        return;
    };
    api.prevent_close();
    let _ = window.hide();
    log::info!("Main window closed; running on in the tray");
    if show_hint {
        if let Some(store) = store {
            store.set(HINT_SHOWN_KEY, serde_json::json!(true));
        }
        crate::commands::generate::notify::show(crate::commands::generate::notify::Notice {
            title: "CogniClone läuft im Hintergrund weiter.".into(),
            body: Some("Beenden über das Symbol im Infobereich.".into()),
            url: None,
        });
    }
}

/// While recording, the main window is hidden behind the compact bar on
/// purpose; showing it would cover the app being recorded.
fn window_to_raise(bar_visible: bool) -> &'static str {
    if bar_visible {
        crate::recording_bar::LABEL
    } else {
        "main"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_launch_raises_the_bar_while_recording_and_the_main_window_otherwise() {
        assert_eq!(window_to_raise(true), crate::recording_bar::LABEL);
        assert_eq!(window_to_raise(false), "main");
    }

    #[test]
    fn closing_the_main_window_hides_it_with_the_hint_only_the_first_time() {
        assert_eq!(
            close_action("main", false),
            CloseAction::Hide { show_hint: true }
        );
        assert_eq!(
            close_action("main", true),
            CloseAction::Hide { show_hint: false }
        );
    }

    #[test]
    fn closing_any_other_window_passes_through() {
        for label in ["settings", crate::recording_bar::LABEL] {
            assert_eq!(close_action(label, false), CloseAction::Pass);
            assert_eq!(close_action(label, true), CloseAction::Pass);
        }
    }

    #[test]
    fn quitting_stops_a_running_recording_first() {
        assert_eq!(
            quit_plan(&RecordingStatus::Recording, false),
            QuitPlan::StopThenExit
        );
        for status in [
            RecordingStatus::Idle,
            RecordingStatus::Processing,
            RecordingStatus::Done,
            RecordingStatus::Error("x".into()),
        ] {
            assert_eq!(quit_plan(&status, false), QuitPlan::Exit);
        }
    }

    #[test]
    fn quitting_while_a_stop_is_running_waits_for_it() {
        assert_eq!(
            quit_plan(&RecordingStatus::Processing, true),
            QuitPlan::WaitForStopThenExit
        );
    }
}
