// Pricing catalog and model-rate commands.
use crate::*;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub(crate) async fn get_token_history(
    app: AppHandle,
    days: u32,
) -> Result<token_history::TokenHistoryResponse, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut history = token_history::get_token_history(days)?;
        let state = app.state::<AppState>();
        if let Some(first) = history.days.first() {
            conversation_tokens::refresh_since(&state, &first.date);
            lock_state(&state.conversation_tokens).add_to_history(&mut history.days);
        }
        Ok(history)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub(crate) fn get_pricing() -> Result<pricing::PricingResponse, String> {
    pricing::get_pricing()
}

#[tauri::command]
pub(crate) fn set_model_rate(
    request: pricing::SetModelRateRequest,
) -> Result<pricing::PricingResponse, String> {
    pricing::set_model_rate(request)
}

#[tauri::command]
pub(crate) fn reset_model_rate(model_id: String) -> Result<pricing::PricingResponse, String> {
    pricing::reset_model_rate(model_id)
}

#[tauri::command]
pub(crate) fn hide_model(model_id: String) -> Result<pricing::PricingResponse, String> {
    pricing::hide_model(model_id)
}

#[tauri::command]
pub(crate) fn unhide_model(model_id: String) -> Result<pricing::PricingResponse, String> {
    pricing::unhide_model(model_id)
}

#[tauri::command]
pub(crate) async fn refresh_pricing() -> Result<pricing::PricingResponse, String> {
    tauri::async_runtime::spawn_blocking(|| pricing::refresh_pricing_catalog(true))
        .await
        .map_err(|e| e.to_string())?
}
