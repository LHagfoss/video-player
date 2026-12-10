//! Native "Open Video" panel. macOS uses `NSOpenPanel`; other platforms have
//! no picker yet and report that, so the UI can fall back to drag-and-drop.

use crate::player::Player;
use std::path::PathBuf;
use tauri::WebviewWindow;

/// Menu id of File › Open… (Cmd+O).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const MENU_OPEN_ID: &str = "open_video";

/// Menu id of the app menu's Settings… (Cmd+,).
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const MENU_SETTINGS_ID: &str = "settings";

/// Shows the picker and loads the pick into `player`. Blocks; call it off the
/// main thread. Returns `false` when the user cancels.
pub fn open_and_load(window: &WebviewWindow, player: &Player) -> Result<bool, String> {
    match pick_video(window)? {
        Some(path) => player.load_file(&path).map(|()| true),
        None => Ok(false),
    }
}

/// Adds File › Open… (Cmd+O) and Settings… (Cmd+,) to Tauri's default macOS
/// menu, so the shortcuts work natively whatever has focus.
#[cfg(target_os = "macos")]
pub fn install_menu(app: &tauri::AppHandle) -> tauri::Result<()> {
    use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};

    let menu = Menu::default(app)?;
    let open = MenuItem::with_id(app, MENU_OPEN_ID, "Open…", true, Some("CmdOrCtrl+O"))?;
    let settings = MenuItem::with_id(
        app,
        MENU_SETTINGS_ID,
        "Settings…",
        true,
        Some("CmdOrCtrl+,"),
    )?;
    // The first submenu is the app menu: About, separator, then ours.
    if let Some(item) = menu.items()?.first()
        && let Some(sub) = item.as_submenu()
    {
        sub.insert(&settings, 2)?;
        sub.insert(&PredefinedMenuItem::separator(app)?, 3)?;
    }
    for item in menu.items()? {
        if let Some(sub) = item.as_submenu()
            && sub.text()? == "File"
        {
            sub.insert(&open, 0)?;
            sub.insert(&PredefinedMenuItem::separator(app)?, 1)?;
            break;
        }
    }
    app.set_menu(menu)?;
    Ok(())
}

/// Extensions offered in the picker; mirrors `CFBundleDocumentTypes`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub const VIDEO_EXTENSIONS: &[&str] = &[
    "mp4", "mkv", "mov", "webm", "avi", "m4v", "ts", "m2ts", "flv", "wmv", "mpg", "mpeg", "ogv",
    "3gp",
];

/// Shows the picker and blocks the calling (non-main) thread until the user
/// picks a file or cancels. Returns `Ok(None)` on cancel.
#[cfg(target_os = "macos")]
pub fn pick_video(window: &WebviewWindow) -> Result<Option<PathBuf>, String> {
    use objc2_app_kit::{NSModalResponseOK, NSOpenPanel};
    use objc2_foundation::{MainThreadMarker, NSArray, NSString};
    use std::sync::mpsc;

    let (tx, rx) = mpsc::channel();
    window
        .run_on_main_thread(move || {
            let mtm = MainThreadMarker::new().expect("must run on main thread");
            let panel = NSOpenPanel::openPanel(mtm);
            panel.setCanChooseFiles(true);
            panel.setCanChooseDirectories(false);
            panel.setAllowsMultipleSelection(false);
            panel.setPrompt(Some(&NSString::from_str("Play")));
            let types: Vec<_> = VIDEO_EXTENSIONS
                .iter()
                .map(|e| NSString::from_str(e))
                .collect();
            // `allowedContentTypes` needs the UniformTypeIdentifiers crate; the
            // extension list does the same job without a new dependency.
            #[allow(deprecated)]
            panel.setAllowedFileTypes(Some(&NSArray::from_retained_slice(&types)));

            let picked = if panel.runModal() == NSModalResponseOK {
                panel
                    .URL()
                    .and_then(|url| url.path())
                    .map(|p| PathBuf::from(p.to_string()))
            } else {
                None
            };
            let _ = tx.send(picked);
        })
        .map_err(|e| format!("run_on_main_thread failed: {e}"))?;
    rx.recv().map_err(|e| format!("open panel closed: {e}"))
}

#[cfg(not(target_os = "macos"))]
pub fn pick_video(_window: &WebviewWindow) -> Result<Option<PathBuf>, String> {
    Err("file picker not available on this platform yet; drop a video instead".into())
}
