//! Interview configuration — drives prompt personalisation.
//!
//! M3 persists the singleton config to SQLCipher-backed local storage.

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tokio::sync::Mutex;

use crate::storage;

const MAX_TEXT_LEN: usize = 4_000;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InterviewConfig {
    /// Target role for the interview, e.g. "Senior Frontend Engineer".
    pub role_title: String,
    /// Type of interview, e.g. "technical", "behavioural", "system-design".
    pub interview_type: String,
    /// Full or summarised job description.
    pub job_description: String,
    /// Candidate's own background, e.g. "5 years FE, React, TypeScript, Node".
    pub candidate_background: String,
    /// Preferred answer style, e.g. "concise_bullets", "star_method", "natural".
    pub answer_style: String,
    /// LLM model name, e.g. "deepseek-chat".
    pub llm_model: String,
    /// Temperature for LLM, 0.0–1.0.
    pub temperature: f32,
}

impl Default for InterviewConfig {
    fn default() -> Self {
        Self {
            role_title: String::new(),
            interview_type: "technical".to_string(),
            job_description: String::new(),
            candidate_background: String::new(),
            answer_style: "concise_bullets".to_string(),
            llm_model: "deepseek-chat".to_string(),
            temperature: 0.3,
        }
    }
}

impl InterviewConfig {
    /// Basic validation; returns the first field-level error or `Ok(())`.
    pub fn validate(&self) -> Result<(), String> {
        validate_text_len(&self.role_title, "role_title")?;
        validate_text_len(&self.job_description, "job_description")?;
        validate_text_len(&self.candidate_background, "candidate_background")?;

        if self.temperature < 0.0 || self.temperature > 1.0 {
            return Err("temperature must be between 0.0 and 1.0".to_string());
        }

        if self.llm_model.trim().is_empty() {
            return Err("llm_model must not be empty".to_string());
        }

        Ok(())
    }
}

fn validate_text_len(value: &str, field: &str) -> Result<(), String> {
    if value.len() > MAX_TEXT_LEN {
        return Err(format!(
            "{field} is too long ({len} characters, max {MAX_TEXT_LEN})",
            len = value.len()
        ));
    }
    Ok(())
}

// ── Storage-backed singleton store ───────────────────────────────

#[derive(Clone)]
pub struct InterviewConfigStore {
    inner: Arc<Mutex<Option<InterviewConfig>>>,
}

impl Default for InterviewConfigStore {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(None)),
        }
    }
}

impl InterviewConfigStore {
    pub async fn get_or_load(&self, app: &AppHandle) -> Result<InterviewConfig, String> {
        if let Some(config) = self.inner.lock().await.clone() {
            return Ok(config);
        }

        let config = load_or_create_config(app)?;
        *self.inner.lock().await = Some(config.clone());
        Ok(config)
    }

    pub async fn set(&self, app: &AppHandle, config: InterviewConfig) -> Result<(), String> {
        save_config(app, &config)?;
        *self.inner.lock().await = Some(config);
        Ok(())
    }
}

// ── Tauri commands ───────────────────────────────────────────────

#[tauri::command]
pub async fn get_interview_config(
    app: AppHandle,
    store: State<'_, InterviewConfigStore>,
) -> Result<InterviewConfig, String> {
    store.get_or_load(&app).await
}

#[tauri::command]
pub async fn update_interview_config(
    app: AppHandle,
    store: State<'_, InterviewConfigStore>,
    config: InterviewConfig,
) -> Result<(), String> {
    config.validate()?;
    store.set(&app, config).await
}

fn load_or_create_config(app: &AppHandle) -> Result<InterviewConfig, String> {
    let connection = storage::open_app_database(app)?;
    let config = load_config_from_connection(&connection)?;
    if let Some(config) = config {
        return Ok(config);
    }

    let config = InterviewConfig::default();
    save_config_to_connection(&connection, &config)?;
    Ok(config)
}

fn save_config(app: &AppHandle, config: &InterviewConfig) -> Result<(), String> {
    let connection = storage::open_app_database(app)?;
    save_config_to_connection(&connection, config)
}

fn load_config_from_connection(
    connection: &rusqlite::Connection,
) -> Result<Option<InterviewConfig>, String> {
    connection
        .query_row(
            "SELECT job_title, mode, jd, personal_context, llm_config_json
             FROM interview_config
             WHERE id = 1;",
            [],
            |row| {
                let role_title: String = row.get(0)?;
                let interview_type: String = row.get(1)?;
                let job_description: String = row.get(2)?;
                let candidate_background: String = row.get(3)?;
                let llm_config_json: String = row.get(4)?;
                let llm_config: serde_json::Value =
                    serde_json::from_str(&llm_config_json).unwrap_or_else(|_| json!({}));
                let answer_style = llm_config
                    .get("answer_style")
                    .and_then(|value| value.as_str())
                    .unwrap_or("concise_bullets")
                    .to_string();
                let llm_model = llm_config
                    .get("model")
                    .and_then(|value| value.as_str())
                    .unwrap_or("deepseek-chat")
                    .to_string();
                let temperature = llm_config
                    .get("temperature")
                    .and_then(|value| value.as_f64())
                    .unwrap_or(0.3) as f32;

                Ok(InterviewConfig {
                    role_title,
                    interview_type,
                    job_description,
                    candidate_background,
                    answer_style,
                    llm_model,
                    temperature,
                })
            },
        )
        .optional()
        .map_err(|error| format!("failed to load interview config: {error}"))
}

fn save_config_to_connection(
    connection: &rusqlite::Connection,
    config: &InterviewConfig,
) -> Result<(), String> {
    let asr_config_json = json!({
        "model": "fun-asr-realtime",
        "region": "cn-beijing",
        "language_hints": ["zh", "en"],
        "sample_rate": 16000
    })
    .to_string();
    let llm_config_json = json!({
        "model": config.llm_model,
        "temperature": config.temperature,
        "answer_style": config.answer_style
    })
    .to_string();

    connection
        .execute(
            "INSERT INTO interview_config (
                id,
                job_title,
                mode,
                jd,
                personal_context,
                asr_provider,
                asr_config_json,
                llm_provider,
                llm_config_json,
                system_prompt_template,
                updated_at
            )
            VALUES (1, ?1, ?2, ?3, ?4, 'fun-asr', ?5, 'deepseek', ?6, NULL, strftime('%s', 'now'))
            ON CONFLICT(id) DO UPDATE SET
                job_title = excluded.job_title,
                mode = excluded.mode,
                jd = excluded.jd,
                personal_context = excluded.personal_context,
                asr_provider = excluded.asr_provider,
                asr_config_json = excluded.asr_config_json,
                llm_provider = excluded.llm_provider,
                llm_config_json = excluded.llm_config_json,
                system_prompt_template = excluded.system_prompt_template,
                updated_at = excluded.updated_at;",
            params![
                config.role_title,
                config.interview_type,
                config.job_description,
                config.candidate_background,
                asr_config_json,
                llm_config_json
            ],
        )
        .map(|_| ())
        .map_err(|error| format!("failed to save interview config: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{load_config_from_connection, save_config_to_connection, InterviewConfig};

    fn config_test_connection() -> rusqlite::Connection {
        let connection = rusqlite::Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE interview_config (
                    id INTEGER PRIMARY KEY CHECK (id = 1),
                    job_title TEXT,
                    mode TEXT NOT NULL,
                    jd TEXT,
                    personal_context TEXT,
                    asr_provider TEXT NOT NULL,
                    asr_config_json TEXT NOT NULL,
                    llm_provider TEXT NOT NULL,
                    llm_config_json TEXT NOT NULL,
                    system_prompt_template TEXT,
                    updated_at INTEGER NOT NULL
                );",
            )
            .unwrap();
        connection
    }

    #[test]
    fn load_config_returns_none_when_missing() {
        let connection = config_test_connection();

        assert!(load_config_from_connection(&connection).unwrap().is_none());
    }

    #[test]
    fn save_and_load_config_round_trips_current_fields() {
        let connection = config_test_connection();
        let config = InterviewConfig {
            role_title: "Staff Frontend Engineer".to_string(),
            interview_type: "system-design".to_string(),
            job_description: "Build collaboration software.".to_string(),
            candidate_background: "React, TypeScript, Rust".to_string(),
            answer_style: "natural".to_string(),
            llm_model: "deepseek-chat".to_string(),
            temperature: 0.0,
        };

        save_config_to_connection(&connection, &config).unwrap();
        let loaded = load_config_from_connection(&connection).unwrap().unwrap();

        assert_eq!(loaded.role_title, config.role_title);
        assert_eq!(loaded.interview_type, config.interview_type);
        assert_eq!(loaded.job_description, config.job_description);
        assert_eq!(loaded.candidate_background, config.candidate_background);
        assert_eq!(loaded.answer_style, config.answer_style);
        assert_eq!(loaded.llm_model, config.llm_model);
        assert_eq!(loaded.temperature, config.temperature);
    }

    #[test]
    fn save_config_upserts_singleton_row() {
        let connection = config_test_connection();
        let first = InterviewConfig {
            role_title: "Frontend Engineer".to_string(),
            ..Default::default()
        };
        let second = InterviewConfig {
            role_title: "Backend Engineer".to_string(),
            ..Default::default()
        };

        save_config_to_connection(&connection, &first).unwrap();
        save_config_to_connection(&connection, &second).unwrap();

        let count: i64 = connection
            .query_row("SELECT COUNT(*) FROM interview_config;", [], |row| {
                row.get(0)
            })
            .unwrap();
        let loaded = load_config_from_connection(&connection).unwrap().unwrap();

        assert_eq!(count, 1);
        assert_eq!(loaded.role_title, "Backend Engineer");
    }
}
