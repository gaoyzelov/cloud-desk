use crate::app_state::AppState;
use crate::error::AppError;
use crate::settings::{AppSettings, download_dir_to_validate, validate_download_dir};
use tauri::State;

#[tauri::command]
pub async fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    Ok(state.settings.read().await.clone())
}

#[tauri::command]
pub async fn save_app_settings(
    mut settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<AppSettings, AppError> {
    let current = state.settings.read().await.clone();
    let next_dir = match settings.default_download_dir.as_deref() {
        Some(dir) if !dir.trim().is_empty() => Some(dir.to_string()),
        _ => None,
    };
    // Only re-validate a directory the user actually changed; an unrelated
    // preference must stay editable when a previously saved folder went away.
    if let Some(dir) =
        download_dir_to_validate(next_dir.as_deref(), current.default_download_dir.as_deref())
    {
        validate_download_dir(dir)?;
    }
    settings.default_download_dir = next_dir;

    state.db.save_settings(&settings)?;
    *state.settings.write().await = settings.clone();
    Ok(settings)
}
