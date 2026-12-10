use std::sync::{Arc, Mutex};
use std::time::Duration;
use tauri::{
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WindowEvent,
};
use vxe_hid::{enumerate_endpoints, DeviceSnapshot, HidEndpointInfo, VxeDeviceManager};
use vxe_protocol::{ConnectionMode, MouseConfig};

const TRAY_ID: &str = "vxe-tray";

#[cfg(target_os = "windows")]
const AUTOSTART_REG_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const AUTOSTART_VALUE_NAME: &str = "VXEControl";

struct AppState {
    manager: Arc<Mutex<VxeDeviceManager>>,
}

fn format_tray_status(snapshot: &DeviceSnapshot) -> (String, String) {
    match snapshot.connection_mode {
        ConnectionMode::Disconnected => (
            "VXE Control — Disconnected".to_string(),
            "Status: Disconnected".to_string(),
        ),
        mode => {
            let mode_label = match mode {
                ConnectionMode::Wired => "Wired",
                ConnectionMode::Wireless24Ghz => "2.4GHz",
                ConnectionMode::Disconnected => "Disconnected",
            };
            if let Some(batt) = snapshot.battery {
                let state = if batt.charging {
                    "Charging"
                } else if batt.wired {
                    "Full / Wired"
                } else if batt.sleeping {
                    "Sleeping"
                } else {
                    mode_label
                };
                let tooltip = format!("VXE R1 SE+ — {}% ({})", batt.level_percent, state);
                let menu_text = format!("Battery: {}% ({})", batt.level_percent, state);
                (tooltip, menu_text)
            } else {
                (
                    format!("VXE R1 SE+ ({mode_label})"),
                    format!("Status: {mode_label}"),
                )
            }
        }
    }
}

fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn update_tray(app: &AppHandle, status_item: &MenuItem<tauri::Wry>, snapshot: &DeviceSnapshot) {
    let (tooltip, menu_text) = format_tray_status(snapshot);
    let _ = status_item.set_text(&menu_text);
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(&tooltip));
    }
}

#[cfg(target_os = "windows")]
fn read_autostart_enabled() -> Result<bool, String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let Ok(key) = hkcu.open_subkey(AUTOSTART_REG_PATH) else {
        return Ok(false);
    };
    let val: Result<String, _> = key.get_value(AUTOSTART_VALUE_NAME);
    Ok(val.is_ok())
}

#[cfg(target_os = "windows")]
fn write_autostart_enabled(enabled: bool) -> Result<bool, String> {
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    let hkcu = RegKey::predef(HKEY_CURRENT_USER);
    let (key, _) = hkcu
        .create_subkey(AUTOSTART_REG_PATH)
        .map_err(|e| format!("failed to open Run registry key: {e}"))?;

    if enabled {
        let exe = std::env::current_exe()
            .map_err(|e| format!("failed to locate executable path: {e}"))?;
        let cmd = format!("\"{}\" --minimized", exe.display());
        key.set_value(AUTOSTART_VALUE_NAME, &cmd)
            .map_err(|e| format!("failed to write Run registry value: {e}"))?;
        Ok(true)
    } else {
        match key.delete_value(AUTOSTART_VALUE_NAME) {
            Ok(()) => Ok(false),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(format!("failed to delete Run registry value: {e}")),
        }
    }
}

#[cfg(target_os = "linux")]
fn linux_autostart_path() -> Result<std::path::PathBuf, String> {
    let config_dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .ok_or_else(|| "could not determine XDG config directory".to_string())?;
    Ok(config_dir.join("autostart").join("vxe-control.desktop"))
}

#[cfg(target_os = "linux")]
fn read_autostart_enabled() -> Result<bool, String> {
    Ok(linux_autostart_path()?.exists())
}

#[cfg(target_os = "linux")]
fn write_autostart_enabled(enabled: bool) -> Result<bool, String> {
    let path = linux_autostart_path()?;
    if enabled {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let content = format!(
            "[Desktop Entry]\nType=Application\nName=VXE Control\nExec=\"{}\" --minimized\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        std::fs::write(&path, content).map_err(|e| e.to_string())?;
        Ok(true)
    } else {
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
        Ok(false)
    }
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn read_autostart_enabled() -> Result<bool, String> {
    Ok(false)
}

#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn write_autostart_enabled(_enabled: bool) -> Result<bool, String> {
    Err("autostart is only supported on Windows and Linux".to_string())
}

#[tauri::command]
fn probe_endpoints() -> Result<Vec<HidEndpointInfo>, String> {
    enumerate_endpoints(false).map_err(|e| e.to_string())
}

#[tauri::command]
fn get_snapshot(state: State<'_, AppState>, force_refresh: bool) -> Result<DeviceSnapshot, String> {
    let mut mgr = state
        .manager
        .lock()
        .map_err(|_| "device state lock poisoned".to_string())?;
    Ok(mgr.poll_snapshot(force_refresh))
}

#[tauri::command]
fn apply_config(
    app: AppHandle,
    state: State<'_, AppState>,
    config: MouseConfig,
) -> Result<DeviceSnapshot, String> {
    let snapshot = {
        let mut mgr = state
            .manager
            .lock()
            .map_err(|_| "device state lock poisoned".to_string())?;
        mgr.apply_config(&config).map_err(|e| e.to_string())?
    };
    let _ = app.emit("device-snapshot", &snapshot);
    Ok(snapshot)
}

#[tauri::command]
fn get_autostart() -> Result<bool, String> {
    read_autostart_enabled()
}

#[tauri::command]
fn set_autostart(enabled: bool) -> Result<bool, String> {
    write_autostart_enabled(enabled)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let manager = Arc::new(Mutex::new(VxeDeviceManager::new()));
    let poll_manager = Arc::clone(&manager);

    tauri::Builder::default()
        .manage(AppState { manager })
        .setup(move |app| {
            if std::env::args().any(|arg| arg == "--minimized") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }

            let status_item =
                MenuItem::with_id(app, "tray_status", "Status: Checking...", false, None::<&str>)?;
            let refresh_item =
                MenuItem::with_id(app, "tray_refresh", "Refresh Now", true, None::<&str>)?;
            let open_item =
                MenuItem::with_id(app, "tray_open", "Open VXE Control", true, None::<&str>)?;
            let sep = PredefinedMenuItem::separator(app)?;
            let quit_item = MenuItem::with_id(app, "tray_quit", "Quit", true, None::<&str>)?;

            let menu = Menu::with_items(
                app,
                &[&status_item, &sep, &refresh_item, &open_item, &quit_item],
            )?;

            let mut tray_builder = TrayIconBuilder::with_id(TRAY_ID)
                .menu(&menu)
                .tooltip("VXE Control")
                .show_menu_on_left_click(false)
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

            if let Some(icon) = app.default_window_icon().cloned() {
                tray_builder = tray_builder.icon(icon);
            }

            tray_builder.build(app)?;

            let app_handle = app.handle().clone();
            let menu_status_for_events = status_item.clone();
            let mgr_for_menu = Arc::clone(&poll_manager);
            app.on_menu_event(move |app, event| match event.id().as_ref() {
                "tray_open" => show_main_window(app),
                "tray_refresh" => {
                    if let Ok(mut mgr) = mgr_for_menu.lock() {
                        let snap = mgr.poll_snapshot(true);
                        update_tray(app, &menu_status_for_events, &snap);
                        let _ = app.emit("device-snapshot", &snap);
                    }
                }
                "tray_quit" => app.exit(0),
                _ => {}
            });

            // Background polling loop for battery, sleep/wake, and connection mode switching.
            let bg_handle = app_handle.clone();
            let bg_status_item = status_item.clone();
            std::thread::spawn(move || loop {
                let snap = {
                    match poll_manager.lock() {
                        Ok(mut mgr) => Some(mgr.poll_snapshot(false)),
                        Err(_) => None,
                    }
                };
                if let Some(snap) = snap {
                    update_tray(&bg_handle, &bg_status_item, &snap);
                    let _ = bg_handle.emit("device-snapshot", &snap);
                }
                std::thread::sleep(Duration::from_secs(3));
            });

            Ok(())
        })
        .on_window_event(|window, event| {
            if let WindowEvent::CloseRequested { api, .. } = event {
                // Keep background battery monitoring alive in the system tray.
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            probe_endpoints,
            get_snapshot,
            apply_config,
            get_autostart,
            set_autostart
        ])
        .run(tauri::generate_context!())
        .expect("error while running VXE Control");
}
