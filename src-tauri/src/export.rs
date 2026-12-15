use std::path::{Path, PathBuf};

use tauri::{AppHandle, Runtime};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_fs::FsExt;

use crate::telegram::config_value;

fn allow<R: Runtime>(app: &AppHandle<R>, dir: &Path) -> Result<(), String> {
    app.fs_scope()
        .allow_directory(dir, false)
        .map_err(|_| "não consegui liberar a pasta escolhida".to_string())
}

pub fn restore_scope<R: Runtime>(app: &AppHandle<R>) {
    if let Some(dir) = config_value(app, "exportDir").and_then(|v| v.as_str().map(PathBuf::from)) {
        let _ = allow(app, &dir);
    }
}

#[tauri::command]
pub async fn export_pick_folder<R: Runtime>(app: AppHandle<R>) -> Result<Option<String>, String> {
    let picked = app
        .dialog()
        .file()
        .set_title("Pasta para exportar os seus dias")
        .blocking_pick_folder();
    let Some(dir) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    allow(&app, &dir)?;
    Ok(Some(dir.to_string_lossy().into_owned()))
}
