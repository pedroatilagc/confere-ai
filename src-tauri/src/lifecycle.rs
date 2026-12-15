use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, RunEvent, Runtime, Window, WindowEvent};
use tauri_plugin_autostart::ManagerExt;

use crate::telegram;

const MAIN: &str = "main";
const OPEN: &str = "open";
const QUIT: &str = "quit";

pub fn show_main<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

pub fn create_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, OPEN, "Abrir", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Sair", true, None::<&str>)?;
    let mut tray = TrayIconBuilder::new()
        .tooltip("ConfereAí")
        .menu(&Menu::with_items(app, &[&open, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            OPEN => show_main(app),
            QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

pub fn on_window_event<R: Runtime>(window: &Window<R>, event: &WindowEvent) {
    if let WindowEvent::CloseRequested { api, .. } = event
        && window.label() == MAIN
        && keeps_in_tray(telegram::config_value(window.app_handle(), "keepInTray"))
        && window.hide().is_ok()
    {
        api.prevent_close();
    }
}

pub fn on_run_event<R: Runtime>(_app: &AppHandle<R>, _event: RunEvent) {
    #[cfg(target_os = "macos")]
    if let RunEvent::Reopen { .. } = _event {
        show_main(_app);
    }
}

#[cfg_attr(debug_assertions, allow(dead_code))]
pub fn enable_autostart<R: Runtime>(app: &AppHandle<R>) {
    let autostart = app.autolaunch();
    let temporary = cfg!(target_os = "macos")
        && std::env::current_exe().is_ok_and(|path| is_temporary(&path.to_string_lossy()));
    let enabled = cfg!(windows) && autostart.is_enabled().unwrap_or(false);
    if !temporary && !enabled {
        let _ = autostart.enable();
    }
}

fn is_temporary(exe: &str) -> bool {
    exe.starts_with("/Volumes/") || exe.contains("/AppTranslocation/")
}

fn keeps_in_tray(value: Option<serde_json::Value>) -> bool {
    value
        .and_then(|v| v.as_bool())
        .unwrap_or(cfg!(not(target_os = "linux")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn bandeja_por_padrao_menos_no_linux_e_respeita_a_opcao() {
        let default = cfg!(not(target_os = "linux"));
        assert_eq!(keeps_in_tray(None), default);
        assert_eq!(keeps_in_tray(Some(json!("inválido"))), default);
        assert!(keeps_in_tray(Some(json!(true))));
        assert!(!keeps_in_tray(Some(json!(false))));
    }

    #[test]
    fn autostart_ignora_o_app_aberto_de_um_lugar_temporario() {
        let exe = "ConfereAí.app/Contents/MacOS/confereai";
        assert!(is_temporary(&format!("/Volumes/ConfereAí/{exe}")));
        assert!(is_temporary(&format!(
            "/private/var/folders/x/T/AppTranslocation/ID/d/{exe}"
        )));
        assert!(!is_temporary(&format!("/Applications/{exe}")));
    }
}
