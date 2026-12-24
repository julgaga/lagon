//! Fenetres, raccourcis globaux et mises a jour.

use std::sync::Mutex;

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State, WebviewUrl, WebviewWindowBuilder};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutEvent, ShortcutState};
use tauri_plugin_opener::OpenerExt;
use tauri_plugin_updater::UpdaterExt;

type Result<T> = std::result::Result<T, String>;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

// ---- Fenetres ----

/// Une commande qui cree une fenetre doit etre `async` sous Windows, sinon
/// elle se bloque.
#[tauri::command]
pub async fn open_mini(app: AppHandle) -> Result<()> {
    if let Some(main) = app.get_webview_window("main") {
        main.minimize().map_err(text)?;
    }
    if let Some(mini) = app.get_webview_window("mini") {
        return mini.set_focus().map_err(text);
    }
    let mini = WebviewWindowBuilder::new(&app, "mini", WebviewUrl::App("index.html".into()))
        .title("Lagon, mini-lecteur")
        .initialization_script("window.LAGON_MINI = true")
        .use_https_scheme(true)
        .inner_size(400.0, 156.0)
        .resizable(false)
        .maximizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .build()
        .map_err(text)?;
    if let Some(screen) = mini.primary_monitor().map_err(text)? {
        let area = screen.work_area();
        let size = mini.outer_size().map_err(text)?;
        let margin = (16.0 * screen.scale_factor()) as i32;
        let x = area.position.x + area.size.width as i32 - size.width as i32 - margin;
        let y = area.position.y + area.size.height as i32 - size.height as i32 - margin;
        mini.set_position(PhysicalPosition::new(x, y)).map_err(text)?;
    }
    mini.show().map_err(text)
}

#[tauri::command]
pub async fn close_mini(app: AppHandle) -> Result<()> {
    show_main(&app);
    app.emit_to("main", "mini-closed", ()).map_err(text)?;
    match app.get_webview_window("mini") {
        Some(mini) => mini.close().map_err(text),
        None => Ok(()),
    }
}

pub fn show_main(app: &AppHandle) {
    if let Some(main) = app.get_webview_window("main") {
        let _ = main.unminimize();
        let _ = main.show();
        let _ = main.set_focus();
    }
}

#[tauri::command]
pub async fn set_fullscreen(app: AppHandle, on: bool) -> Result<()> {
    let main = app.get_webview_window("main").ok_or("Fenêtre introuvable")?;
    main.set_fullscreen(on).map_err(text)
}

// ---- Raccourcis globaux ----

#[derive(Default)]
pub struct Shortcuts(Mutex<Vec<(Shortcut, String)>>);

/// Remplace tous les raccourcis. Renvoie les actions refusees, en general
/// parce qu'un autre logiciel utilise deja la combinaison.
#[tauri::command]
pub async fn set_shortcuts(
    app: AppHandle,
    state: State<'_, Shortcuts>,
    list: Vec<(String, String)>,
) -> Result<Vec<String>> {
    let manager = app.global_shortcut();
    manager.unregister_all().map_err(text)?;
    let mut active = Vec::new();
    let mut refused = Vec::new();
    for (action, keys) in list {
        match keys.parse::<Shortcut>() {
            Ok(shortcut) if manager.register(shortcut).is_ok() => active.push((shortcut, action)),
            _ => refused.push(action),
        }
    }
    *state.0.lock().map_err(text)? = active;
    Ok(refused)
}

pub fn on_shortcut(app: &AppHandle, shortcut: &Shortcut, event: ShortcutEvent) {
    if event.state() != ShortcutState::Pressed {
        return;
    }
    let state = app.state::<Shortcuts>();
    let action = state.0.lock().ok().and_then(|list| {
        list.iter().find(|(s, _)| s == shortcut).map(|(_, action)| action.clone())
    });
    if let Some(action) = action {
        let _ = app.emit_to("main", "remote-action", action);
    }
}

// ---- Mises a jour ----

/// Version disponible, `None` si l'appli est a jour.
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<String>> {
    let update = app.updater().map_err(text)?.check().await.map_err(text)?;
    Ok(update.map(|u| u.version))
}

/// La signature est verifiee avant l'installation ; l'appli redemarre ensuite.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<()> {
    let update = app.updater().map_err(text)?.check().await.map_err(text)?;
    let update = update.ok_or("L'appli est déjà à jour")?;
    update.download_and_install(|_, _| {}, || {}).await.map_err(text)?;
    app.restart()
}

/// Page de la derniere version, si l'installation automatique est bloquee.
#[tauri::command]
pub fn open_release(app: AppHandle) -> Result<()> {
    app.opener().open_url("https://github.com/julgaga/lagon/releases/latest", None::<&str>).map_err(text)
}

#[tauri::command]
pub fn version(app: AppHandle) -> String {
    app.package_info().version.to_string()
}

#[cfg(test)]
mod tests {
    use super::Shortcut;

    /// Les combinaisons ecrites par l'interface (`KeyboardEvent.code`).
    #[test]
    fn combinaisons() {
        for keys in ["Control+Alt+Space", "Control+Alt+ArrowRight", "Control+Alt+KeyM", "Control+Shift+F9", "Alt+Digit1"] {
            assert!(keys.parse::<Shortcut>().is_ok(), "{keys}");
        }
    }
}
