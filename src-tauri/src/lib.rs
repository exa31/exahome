use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use exahome_core::tuya::lan;
use exahome_core::{AppState, Db, ServerHandle, Store};
use serde::Serialize;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, State, WindowEvent,
};
use tauri_plugin_autostart::{MacosLauncher, ManagerExt};

struct DesktopState {
    handle: Arc<ServerHandle>,
    app_state: AppState,
    internal_token: String,
    data_dir: PathBuf,
    runtime: tokio::runtime::Runtime,
    autostart_menu_item: Mutex<Option<MenuItem<tauri::Wry>>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct DesktopBootstrap {
    api_base_url: String,
    internal_token: String,
    is_desktop: bool,
    data_dir: String,
    lan_url: String,
    server_running: bool,
    port: u16,
    bind_host: String,
    autostart_enabled: bool,
}

fn build_bootstrap(app: &AppHandle, st: &DesktopState) -> DesktopBootstrap {
    let port = *st.app_state.active_port.lock().expect("port lock");
    let bind_host = st.app_state.active_host.lock().expect("host lock").clone();
    let autostart_enabled = app.autolaunch().is_enabled().unwrap_or(false);
    DesktopBootstrap {
        api_base_url: format!("http://127.0.0.1:{port}"),
        internal_token: st.internal_token.clone(),
        is_desktop: true,
        data_dir: st.data_dir.display().to_string(),
        lan_url: format!("http://{}:{port}", lan::get_lan_ip()),
        server_running: st.handle.is_running(),
        port,
        bind_host,
        autostart_enabled,
    }
}

#[tauri::command]
fn get_desktop_bootstrap(app: AppHandle, state: State<'_, DesktopState>) -> DesktopBootstrap {
    build_bootstrap(&app, &state)
}

#[tauri::command]
fn get_autostart_enabled(app: AppHandle) -> bool {
    app.autolaunch().is_enabled().unwrap_or(false)
}

#[tauri::command]
fn set_autostart_enabled(
    app: AppHandle,
    state: State<'_, DesktopState>,
    enabled: bool,
) -> Result<bool, String> {
    let mgr = app.autolaunch();
    if enabled {
        mgr.enable().map_err(|e| format!("Gagal mengaktifkan auto-start: {e}"))?;
    } else {
        mgr.disable().map_err(|e| format!("Gagal menonaktifkan auto-start: {e}"))?;
    }
    let actual = mgr.is_enabled().unwrap_or(enabled);
    if let Some(item) = state.autostart_menu_item.lock().ok().and_then(|g| g.clone()) {
        let _ = item.set_text(autostart_menu_label(actual));
    }
    Ok(actual)
}

#[tauri::command]
fn restart_http_server(
    app: AppHandle,
    state: State<'_, DesktopState>,
    bind_host: String,
    port: u16,
) -> Result<DesktopBootstrap, String> {
    let mut settings = state.app_state.db.get_settings();
    settings.bind_host = bind_host.clone();
    settings.port = port;
    state.app_state.db.save_settings(&settings)?;

    let handle = state.handle.clone();
    state
        .runtime
        .block_on(async move { handle.restart(&bind_host, port).await })?;
    Ok(build_bootstrap(&app, &state))
}

#[tauri::command]
fn stop_http_server(app: AppHandle, state: State<'_, DesktopState>) -> DesktopBootstrap {
    state.handle.stop();
    build_bootstrap(&app, &state)
}

#[tauri::command]
fn start_http_server(app: AppHandle, state: State<'_, DesktopState>) -> Result<DesktopBootstrap, String> {
    let settings = state.app_state.db.get_settings();
    let handle = state.handle.clone();
    let host = settings.bind_host.clone();
    let port = settings.port;
    let _guard = state.runtime.enter();
    handle.start(&host, port)?;
    Ok(build_bootstrap(&app, &state))
}

fn resolve_data_dir(app: &tauri::App) -> PathBuf {
    let resolved = exahome_core::cli::default_os_data_dir();
    if resolved != PathBuf::from("./data") {
        return resolved;
    }
    app.path().app_data_dir().unwrap_or(resolved)
}

fn autostart_menu_label(enabled: bool) -> &'static str {
    if enabled {
        "Auto-Start saat Login: Aktif"
    } else {
        "Auto-Start saat Login: Nonaktif"
    }
}

pub fn run(start_minimized: bool) {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to create Tokio runtime");

    tauri::Builder::default()
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .setup(move |app| {
            let data_dir = resolve_data_dir(app);
            let store = Store::open(&data_dir).expect("Failed to open store.json");
            let (db, _initial) = Db::open(&data_dir).expect("Failed to open exahome.db");
            let settings = db.get_settings();

            let internal_token = db.internal_token();

            let app_state = AppState::new(store, db, internal_token.clone(), None);
            let handle = Arc::new(ServerHandle::new(app_state.clone()));

            if settings.auto_start_server {
                let _guard = runtime.enter();
                let _ = handle.start(&settings.bind_host, settings.port);
            }

            if start_minimized {
                if let Some(win) = app.get_webview_window("main") {
                    let _ = win.hide();
                }
            }

            let port_label = format!("Server Port: {}", settings.port);
            let initial_autostart = app.autolaunch().is_enabled().unwrap_or(false);
            // System Tray icon (keeps server alive when window closes)
            let open_item = MenuItem::with_id(app, "open", "Buka ExaHome", true, None::<&str>)?;
            let status_item = MenuItem::with_id(app, "status", port_label, false, None::<&str>)?;
            let autostart_item = MenuItem::with_id(
                app,
                "autostart",
                autostart_menu_label(initial_autostart),
                true,
                None::<&str>,
            )?;
            let quit_item = MenuItem::with_id(app, "quit", "Keluar (Matikan Server)", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &status_item, &autostart_item, &quit_item])?;
            let autostart_item_handle = autostart_item.clone();

            app.manage(DesktopState {
                handle,
                app_state,
                internal_token,
                data_dir,
                runtime,
                autostart_menu_item: Mutex::new(Some(autostart_item)),
            });

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("ExaHome — Smart Home Server")
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "open" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                    "autostart" => {
                        let mgr = app.autolaunch();
                        let currently = mgr.is_enabled().unwrap_or(false);
                        let res = if currently { mgr.disable() } else { mgr.enable() };
                        if res.is_ok() {
                            let next = mgr.is_enabled().unwrap_or(!currently);
                            let _ = autostart_item_handle.set_text(autostart_menu_label(next));
                        }
                    }
                    "quit" => {
                        if let Some(st) = app.try_state::<DesktopState>() {
                            st.handle.stop();
                        }
                        app.exit(0);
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
                        let app = tray.app_handle();
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
                        }
                    }
                });

            if let Some(icon) = app.default_window_icon() {
                tray_builder = tray_builder.icon(icon.clone());
            }
            let _ = tray_builder.build(app)?;

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Hide to system tray so tunnel & server remain online 24/7
                let _ = window.hide();
                api.prevent_close();
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_desktop_bootstrap,
            get_autostart_enabled,
            set_autostart_enabled,
            restart_http_server,
            stop_http_server,
            start_http_server
        ])
        .build(tauri::generate_context!())
        .expect("error while building ExaHome desktop application")
        .run(|app, event| {
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen {
                has_visible_windows,
                ..
            } = event
            {
                if !has_visible_windows {
                    if let Some(win) = app.get_webview_window("main") {
                        let _ = win.show();
                        let _ = win.set_focus();
                    }
                }
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}
