use std::path::PathBuf;

use crate::error::{AppError, AppResult, IpcResult};
use crate::state::SettingsState;

/// Opens a file location in the system file explorer.
#[tauri::command]
pub async fn reveal_in_explorer(path: String) -> IpcResult<()> {
    reveal_in_explorer_inner(&path).into()
}

pub(crate) fn reveal_in_explorer_inner(path: &str) -> AppResult<()> {
    let path = PathBuf::from(path);

    #[cfg(target_os = "windows")]
    {
        let target = if path.is_file() {
            format!("/select,{}", path.to_string_lossy().replace('/', "\\"))
        } else {
            path.to_string_lossy().replace('/', "\\")
        };

        std::process::Command::new("explorer")
            .arg(target)
            .spawn()
            .map_err(|e| AppError::Other(format!("Failed to open explorer: {}", e)))?;

        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        let dir = if path.is_file() {
            path.parent().map(|p| p.to_path_buf()).unwrap_or(path)
        } else {
            path
        };

        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open")
                .arg(dir)
                .spawn()
                .map_err(|e| AppError::Other(format!("Failed to open Finder: {}", e)))?;
        }

        #[cfg(target_os = "linux")]
        {
            std::process::Command::new("xdg-open")
                .arg(dir)
                .spawn()
                .map_err(|e| AppError::Other(format!("Failed to open file manager: {}", e)))?;
        }

        Ok(())
    }
}

/// Hides the window in the system tray when the reader closes it, or closes it when that
/// setting is off.
#[tauri::command]
pub fn close_to_tray(
    window: tauri::WebviewWindow,
    state: tauri::State<SettingsState>,
) -> IpcResult<()> {
    close_to_tray_inner(window, &state).into()
}

fn close_to_tray_inner(
    window: tauri::WebviewWindow,
    state: &tauri::State<SettingsState>,
) -> AppResult<()> {
    let settings = state.0.lock();

    if settings.minimize_to_tray {
        window
            .hide()
            .map_err(|e| AppError::Other(format!("Failed to hide window: {}", e)))?;
    } else {
        window
            .close()
            .map_err(|e| AppError::Other(format!("Failed to close window: {}", e)))?;
    }

    Ok(())
}
