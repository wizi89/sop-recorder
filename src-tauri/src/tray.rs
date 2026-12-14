//! The tray icon (Windows notification area, macOS menu bar): a left click
//! shows the app, the menu reopens it or quits.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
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
        quit_plan(&status, state.stopping.load(Ordering::SeqCst))
    };
    tauri::async_runtime::spawn(async move {
        match plan {
            QuitPlan::StopThenExit => {
                log::info!("Beenden during a recording; stopping it first");
                if let Err(e) =
                    crate::commands::recording::stop_recording(app.clone(), app.state()).await
                {
                    // Another Stop may have taken over between reading the
                    // status and this task running; let it finish too.
                    log::error!("Stop on Beenden failed: {e}");
                    wait_for_stop(&app.state::<AppState>().stopping).await;
                }
            }
            QuitPlan::WaitForStopThenExit => {
                log::info!("Beenden during a Stop; waiting for it to finish");
                wait_for_stop(&app.state::<AppState>().stopping).await;
            }
            QuitPlan::Exit => {}
        }
        log::info!("Beenden from the tray; quitting");
        app.exit(0);
    });
}

/// Longer than the Stop's own cap on waiting for in-flight captures, so a Stop
/// that drains normally always finishes first; a hung one can't block quitting.
const STOP_WAIT_CAP: Duration =
    Duration::from_secs(crate::commands::recording::CAPTURE_DRAIN_TIMEOUT.as_secs() * 2);

async fn wait_for_stop(stopping: &AtomicBool) {
    let start = std::time::Instant::now();
    while stopping.load(Ordering::SeqCst) {
        if start.elapsed() > STOP_WAIT_CAP {
            log::warn!(
                "Beenden: the Stop did not finish within {}s; quitting anyway",
                STOP_WAIT_CAP.as_secs()
            );
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}
