pub mod app_state;
pub mod commands;
pub mod connection;
pub mod db;
pub mod error;
pub mod path_auth;
pub mod paths;
pub mod preview;
pub mod settings;
pub mod storage;
pub mod transfer;

use app_state::AppState;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn setup_tray(app: &mut tauri::App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "show", "显示主界面", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 CloudDesk", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let mut builder = TrayIconBuilder::with_id("main-tray")
        .tooltip("CloudDesk")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "show" => show_main_window(app),
            "quit" => {
                // Show first so a transfer confirmation, if any, is visible.
                show_main_window(app);
                let _ = app.emit("app://quit-requested", ());
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main_window(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            commands::connection::test_connection,
            commands::connection::save_connection,
            commands::connection::connect_saved,
            commands::connection::get_connection_summary,
            commands::connection::list_connections,
            commands::connection::activate_connection,
            commands::connection::delete_connection,
            commands::connection::disconnect_storage,
            commands::connection::list_buckets,
            commands::connection::create_bucket,
            commands::connection::select_bucket,
            commands::connection::delete_bucket,
            commands::files::list_entries,
            commands::files::create_directory,
            commands::files::get_object_details,
            commands::files::delete_objects,
            commands::files::pick_upload_files,
            commands::files::check_upload_conflicts,
            commands::files::enqueue_uploads,
            commands::transfers::list_transfer_tasks,
            commands::transfers::list_transfer_history,
            commands::transfers::clear_transfer_history,
            commands::transfers::transfer_history_stats,
            commands::transfers::cancel_transfer_task,
            commands::transfers::retry_transfer_task,
            commands::transfers::pick_download_path,
            commands::transfers::enqueue_download,
            commands::preview::prepare_preview,
            commands::preview::release_preview,
            commands::settings::get_app_settings,
            commands::settings::save_app_settings,
        ])
        .setup(|app| {
            let _ = tracing_subscriber::fmt()
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("clouddesk=info")),
                )
                .try_init();
            let state = AppState::new(app.handle())?;
            app.manage(state);
            // The window can still be restored by relaunching the app when the
            // tray is unavailable, so a tray failure must not abort startup.
            if let Err(error) = setup_tray(app) {
                tracing::error!("failed to create the tray icon: {error}");
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
