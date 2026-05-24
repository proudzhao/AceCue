use tauri::{AppHandle, Emitter};

#[tauri::command]
pub fn ping() -> &'static str {
    "AceCue backend is reachable"
}

#[tauri::command]
pub fn emit_test_event(app: AppHandle) -> Result<(), String> {
    app.emit("acecue://test-event", "Backend event bridge is ready")
        .map_err(|error| error.to_string())
}
