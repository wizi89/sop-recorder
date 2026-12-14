//! The tray icon (Windows notification area, macOS menu bar): a left click
//! shows the app, the menu reopens it or quits.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::Manager;

use crate::commands::window::{quit_plan, raise_app, QuitPlan};
use crate::state::AppState;

const OPEN_ID: &str = "open";
const QUIT_ID: &str = "quit";

pub fn build(app: &tauri::AppHandle) -> tauri::Result<()> {
    let open_item = MenuItem::with_id(app, OPEN_ID, "CogniClone öffnen", true, None::<&str>)?;
    let quit_item = MenuItem::with_id(app, QUIT_ID, "Beenden", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open_item, &quit_item])?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("CogniClone")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            OPEN_ID => raise_app(app),
            QUIT_ID => quit(app.clone()),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                raise_app(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

/// "Beenden": a running recording is stopped through the Stop button's
/// command first; a stop that fails is logged and the app quits anyway, the
/// steps already committed stay in the recording file.
fn quit(app: tauri::AppHandle) {
    let plan = {
        let state = app.state::<AppState>();
        let status = state
            .recording_status
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        quit_plan(&status)
    };
    tauri::async_runtime::spawn(async move {
        if plan == QuitPlan::StopThenExit {
            log::info!("Beenden during a recording; stopping it first");
            if let Err(e) =
                crate::commands::recording::stop_recording(app.clone(), app.state()).await
            {
                log::error!("Stop on Beenden failed: {e}");
            }
        }
        log::info!("Beenden from the tray; quitting");
        app.exit(0);
    });
}
