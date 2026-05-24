//! First-run onboarding state.
//!
//! The state is stored in the encrypted application database, separate from
//! Keychain secrets. Completing with skipped steps is explicit so the UI can
//! keep the risk visible without blocking normal app usage forever.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use crate::storage;

const COMPLETED_KEY: &str = "onboarding.completed";
const SKIPPED_STEPS_KEY: &str = "onboarding.skipped_steps";
const COMPLETED_AT_KEY: &str = "onboarding.completed_at";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OnboardingState {
    pub completed: bool,
    pub completed_at: Option<i64>,
    pub skipped_steps: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CompleteOnboardingRequest {
    pub skipped_steps: Vec<String>,
}

#[tauri::command]
pub fn get_onboarding_state(app: AppHandle) -> Result<OnboardingState, String> {
    let connection = storage::open_app_database(&app)?;
    load_state(&connection)
}

#[tauri::command]
pub fn complete_onboarding(
    app: AppHandle,
    request: CompleteOnboardingRequest,
) -> Result<OnboardingState, String> {
    let connection = storage::open_app_database(&app)?;
    let skipped_steps_json = serde_json::to_string(&request.skipped_steps)
        .map_err(|error| format!("failed to encode skipped onboarding steps: {error}"))?;

    connection
        .execute(
            "INSERT INTO app_settings (key, value, updated_at)
             VALUES (?1, 'true', strftime('%s', 'now'))
             ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at = excluded.updated_at;",
            [COMPLETED_KEY],
        )
        .map_err(|error| format!("failed to save onboarding completion: {error}"))?;
    connection
        .execute(
            "INSERT INTO app_settings (key, value, updated_at)
             VALUES (?1, strftime('%s', 'now'), strftime('%s', 'now'))
             ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at = excluded.updated_at;",
            [COMPLETED_AT_KEY],
        )
        .map_err(|error| format!("failed to save onboarding completion time: {error}"))?;
    connection
        .execute(
            "INSERT INTO app_settings (key, value, updated_at)
             VALUES (?1, ?2, strftime('%s', 'now'))
             ON CONFLICT(key) DO UPDATE SET
                value = excluded.value,
                updated_at = excluded.updated_at;",
            params![SKIPPED_STEPS_KEY, skipped_steps_json],
        )
        .map_err(|error| format!("failed to save skipped onboarding steps: {error}"))?;

    load_state(&connection)
}

fn load_state(connection: &rusqlite::Connection) -> Result<OnboardingState, String> {
    let completed = read_setting(connection, COMPLETED_KEY)?
        .map(|value| value == "true")
        .unwrap_or(false);
    let completed_at =
        read_setting(connection, COMPLETED_AT_KEY)?.and_then(|value| value.parse::<i64>().ok());
    let skipped_steps = read_setting(connection, SKIPPED_STEPS_KEY)?
        .and_then(|value| serde_json::from_str::<Vec<String>>(&value).ok())
        .unwrap_or_default();

    Ok(OnboardingState {
        completed,
        completed_at,
        skipped_steps,
    })
}

fn read_setting(connection: &rusqlite::Connection, key: &str) -> Result<Option<String>, String> {
    connection
        .query_row(
            "SELECT value FROM app_settings WHERE key = ?1;",
            [key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|error| format!("failed to read app setting {key}: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{complete_onboarding, get_onboarding_state, CompleteOnboardingRequest};

    #[test]
    fn request_serializes_as_tauri_payload_shape() {
        let request = CompleteOnboardingRequest {
            skipped_steps: vec!["dashscope".to_string(), "stealth".to_string()],
        };

        let value = serde_json::to_value(request).unwrap();

        assert_eq!(value["skipped_steps"][0], "dashscope");
        assert_eq!(value["skipped_steps"][1], "stealth");
    }

    #[allow(dead_code)]
    fn commands_are_linked() {
        let _ = get_onboarding_state;
        let _ = complete_onboarding;
    }
}
