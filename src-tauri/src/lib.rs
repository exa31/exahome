use std::path::PathBuf;
use std::sync::Arc;

use exahome_core::tuya::lan;
use exahome_core::{AppState, Db, ServerHandle, Store};
use rand::RngCore;
use serde::Serialize;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, State, WindowEvent,
};

struct DesktopState {
    handle: Arc<ServerHandle>,
    app_state: AppState,
    internal_token: String,
    data_dir: PathBuf,
    runtime: tokio::runtime::Runtime,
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
}

fn build_bootstrap(st: &DesktopState) -> DesktopBootstrap {
    let port = *st.app_state.active_port.lock().expect("port lock");
    let bind_host = st.app_state.active_host.lock().expect("host lock").clone();
    DesktopBootstrap {
        api_base_url: format!("http://127.0.0.1:{port}"),
        internal_token: st.internal_token.clone(),
        is_desktop: true,
        data_dir: st.data_dir.display().to_string(),
        lan_url: format!("http://{}:{port}", lan::get_lan_ip()),
        server_running: st.handle.is_running(),
        port,
        bind_host,
    }
}

#[tauri::command]
fn get_desktop_bootstrap(state: State<'_, DesktopState>) -> DesktopBootstrap {
    build_bootstrap(&state)
}

#[tauri::command]
fn restart_http_server(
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
    Ok(build_bootstrap(&state))
}

#[tauri::command]
fn stop_http_server(state: State<'_, DesktopState>) -> DesktopBootstrap {
    state.handle.stop();
    build_bootstrap(&state)
}

#[tauri::command]
fn start_http_server(state: State<'_, DesktopState>) -> Result<DesktopBootstrap, String> {
    let settings = state.app_state.db.get_settings();
    let handle = state.handle.clone();
    let host = settings.bind_host.clone();
    let port = settings.port;
    let _guard = state.runtime.enter();
    handle.start(&host, port)?;
    Ok(build_bootstrap(&state))
}

fn resolve_data_dir(app: &tauri::App) -> PathBuf {
    // 1. Portable mode: check next to executable
    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            let portable = exe_dir.join("data");
            if portable.join("store.json").exists() {
                return portable;
            }
        }
    }
    // 2. Repo dev mode: check current working directory ./data
    if let Ok(cwd) = std::env::current_dir() {
        let cwd_data = cwd.join("data");
        if cwd_data.join("store.json").exists() {
            return cwd_data;
        }
        // Check parent dir (when running inside src-tauri/)
        if let Some(parent) = cwd.parent() {
            let parent_data = parent.join("data");
            if parent_data.join("store.json").exists() {
                return parent_data;
            }
        }
    }
    // 3. Standard OS app data directory
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("./data"))
}

pub fn run() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("Failed to create Tokio runtime");

    tauri::Builder::default()
        .setup(move |app| {
            let data_dir = resolve_data_dir(app);
            let store = Store::open(&data_dir).expect("Failed to open store.json");
            let (db, _initial) = Db::open(&data_dir).expect("Failed to open exahome.db");
            let settings = db.get_settings();

            let mut tok_bytes = [0u8; 24];
            rand::thread_rng().fill_bytes(&mut tok_bytes);
            let internal_token = hex::encode(tok_bytes);

            let app_state = AppState::new(store, db, internal_token.clone(), None);
            let handle = Arc::new(ServerHandle::new(app_state.clone()));

            if settings.auto_start_server {
                let _guard = runtime.enter();
                let _ = handle.start(&settings.bind_host, settings.port);
            }

            let port_label = format!("Server Port: {}", settings.port);
            app.manage(DesktopState {
                handle,
                app_state,
                internal_token,
                data_dir,
                runtime,
            });

            // System Tray icon (keeps server alive when window closes)
            let open_item = MenuItem::with_id(app, "open", "Buka ExaHome", true, None::<&str>)?;
            let status_item = MenuItem::with_id(app, "status", port_label, false, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "Keluar (Matikan Server)", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open_item, &status_item, &quit_item])?;

            let mut tray_builder = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("ExaHome — Smart Home Server")
                .on_menu_event(|app, event| match event.id().as_ref() {
                    "open" => {
                        if let Some(win) = app.get_webview_window("main") {
                            let _ = win.show();
                            let _ = win.set_focus();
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
            restart_http_server,
            stop_http_server,
            start_http_server
        ])
        .run(tauri::generate_context!())
        .expect("error while running ExaHome desktop application");
}
