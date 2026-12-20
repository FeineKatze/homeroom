//! Keeping the app running in the tray when its window is closed, so that it
//! goes on syncing and reminding. Desktop only.

use std::{
    panic::{self, AssertUnwindSafe},
    sync::atomic::{AtomicBool, Ordering},
};

use tauri::{
    AppHandle, Manager, Window, WindowEvent,
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

const ID: &str = "homeroom";

/// Only true while there is a tray icon to get the window back with.
static KEEP: AtomicBool = AtomicBool::new(false);

/// Bring the window back, from the tray or from starting the app again.
pub fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

/// Closing only hides the window while the app is to keep running.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event
        && KEEP.load(Ordering::Relaxed)
    {
        api.prevent_close();
        let _ = window.hide();
    }
}

/// Switch it on or off; `open` and `quit` name the menu entries. `false` if no
/// tray icon could be made, and closing then still quits.
pub fn keep_running(app: &AppHandle, on: bool, open: &str, quit: &str) -> bool {
    KEEP.store(false, Ordering::Relaxed);
    app.remove_tray_by_id(ID);
    if !on {
        return true;
    }
    // On Linux a missing appindicator library is a panic, not an error.
    let made = panic::catch_unwind(AssertUnwindSafe(|| icon(app, open, quit)));
    let ok = matches!(made, Ok(Ok(())));
    KEEP.store(ok, Ordering::Relaxed);
    ok
}

fn icon(app: &AppHandle, open: &str, quit: &str) -> tauri::Result<()> {
    let menu = Menu::with_items(
        app,
        &[
            &MenuItem::with_id(app, "open", open, true, None::<&str>)?,
            &MenuItem::with_id(app, "quit", quit, true, None::<&str>)?,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id(ID)
        .tooltip("Homeroom")
        .menu(&menu)
        // A click opens the window where clicks are reported (not on Linux).
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });
    if let Some(image) = app.default_window_icon() {
        tray = tray.icon(image.clone());
    }
    tray.build(app)?;
    Ok(())
}
