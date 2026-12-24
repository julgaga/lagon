#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod auth;
mod desktop;
mod discord;
mod lyrics;
mod social;
mod spotify;

use tauri::WindowEvent;

fn main() {
    tauri::Builder::default()
        // Relancer Lagon ramene la fenetre deja ouverte.
        .plugin(tauri_plugin_single_instance::init(|app, _, _| desktop::show_main(app)))
        .plugin(tauri_plugin_opener::init())
        // Le lecteur Spotify vit dans un cadre : l'egaliseur doit s'y charger.
        .plugin(
            tauri::plugin::Builder::<tauri::Wry>::new("equalizer")
                .js_init_script_on_all_frames(include_str!("equalizer.js"))
                .build(),
        )
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(desktop::on_shortcut)
                .build(),
        )
        .manage(auth::Auth::default())
        .manage(desktop::Shortcuts::default())
        .manage(discord::Discord::default())
        .manage(social::Social::default())
        .invoke_handler(tauri::generate_handler![
            auth::login,
            auth::open_dashboard,
            auth::restore,
            auth::logout,
            auth::access_token,
            spotify::api,
            lyrics::lyrics,
            discord::discord,
            social::social,
            social::social_exists,
            social::social_forget,
            desktop::open_mini,
            desktop::close_mini,
            desktop::set_fullscreen,
            desktop::set_shortcuts,
            desktop::check_update,
            desktop::install_update,
            desktop::open_release,
            desktop::version,
        ])
        // Le son vit dans la fenetre principale : la fermer quitte l'appli.
        .on_window_event(|window, event| {
            if window.label() == "main" && matches!(event, WindowEvent::Destroyed) {
                tauri::Manager::app_handle(window).exit(0);
            }
        })
        .run(tauri::generate_context!())
        .expect("impossible de lancer l'application");
}
