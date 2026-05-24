//! macOS Keychain wrapper via the `security` CLI.
//!
//! Uses the generic password API:
//!   security add-generic-password  -s <service> -a <account> -w <secret>
//!   security find-generic-password -s <service> -a <account> -w
//!   security delete-generic-password -s <service> -a <account>

use std::process::Command;

use crate::asr::{AsrEvent, AsrProvider, ConnectionState};

const SERVICE_NAME: &str = "AceCue";
const DASHSCOPE_ACCOUNT: &str = "DashScope API Key";
const DEEPSEEK_ACCOUNT: &str = "DeepSeek API Key";
const DATABASE_KEY_ACCOUNT: &str = "Database Encryption Key";

// ── low-level helpers ────────────────────────────────────────────

fn run_security(args: &[&str]) -> Result<String, String> {
    let output = Command::new("security")
        .args(args)
        .output()
        .map_err(|error| format!("failed to run security CLI: {error}"))?;

    if output.status.success() {
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        return Ok(text);
    }

    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    Err(format!("security CLI failed: {stderr}"))
}

/// Save a generic password item.  `secret` MUST NOT be logged.
pub fn save_api_key(account: &str, api_key: &str) -> Result<(), String> {
    // Delete any existing item first so repeated saves don't stack.
    let _ = delete_api_key(account);

    run_security(&[
        "add-generic-password",
        "-s",
        SERVICE_NAME,
        "-a",
        account,
        "-w",
        api_key,
        "-U", // update if exists (safety net)
    ])
    .map(|_| ())
}

/// Load a generic password item. Returns `Err(…)` when not found or
/// when the CLI fails.
pub fn load_api_key(account: &str) -> Result<String, String> {
    run_security(&[
        "find-generic-password",
        "-s",
        SERVICE_NAME,
        "-a",
        account,
        "-w",
    ])
}

/// Delete a generic password item.  Not finding the item is treated as
/// success (idempotent).
pub fn delete_api_key(account: &str) -> Result<(), String> {
    let result = run_security(&["delete-generic-password", "-s", SERVICE_NAME, "-a", account]);

    // -128 = errSecItemNotFound → not an error for our purposes
    match result {
        Ok(_) => Ok(()),
        Err(msg) if msg.contains("-128") || msg.contains("not found") => Ok(()),
        Err(other) => Err(other),
    }
}

/// Check whether a key exists (without retrieving the value).
pub fn api_key_exists(account: &str) -> bool {
    run_security(&["find-generic-password", "-s", SERVICE_NAME, "-a", account]).is_ok()
}

// ── named helpers ────────────────────────────────────────────────

pub fn save_dashscope_key(api_key: &str) -> Result<(), String> {
    save_api_key(DASHSCOPE_ACCOUNT, api_key)
}

pub fn load_dashscope_key() -> Result<String, String> {
    load_api_key(DASHSCOPE_ACCOUNT)
}

pub fn delete_dashscope_key() -> Result<(), String> {
    delete_api_key(DASHSCOPE_ACCOUNT)
}

pub fn dashscope_key_exists() -> bool {
    api_key_exists(DASHSCOPE_ACCOUNT)
}

pub fn save_deepseek_key(api_key: &str) -> Result<(), String> {
    save_api_key(DEEPSEEK_ACCOUNT, api_key)
}

pub fn load_deepseek_key() -> Result<String, String> {
    load_api_key(DEEPSEEK_ACCOUNT)
}

pub fn delete_deepseek_key() -> Result<(), String> {
    delete_api_key(DEEPSEEK_ACCOUNT)
}

pub fn deepseek_key_exists() -> bool {
    api_key_exists(DEEPSEEK_ACCOUNT)
}

pub fn save_database_key(key: &str) -> Result<(), String> {
    save_api_key(DATABASE_KEY_ACCOUNT, key)
}

pub fn load_database_key() -> Result<String, String> {
    load_api_key(DATABASE_KEY_ACCOUNT)
}

pub fn delete_database_key() -> Result<(), String> {
    delete_api_key(DATABASE_KEY_ACCOUNT)
}

pub fn database_key_exists() -> bool {
    api_key_exists(DATABASE_KEY_ACCOUNT)
}

// ── Tauri commands ───────────────────────────────────────────────

fn mask_key(key: &str) -> String {
    let key = key.trim();
    if key.len() <= 8 {
        return "key-redacted".to_string();
    }
    let prefix: String = key.chars().take(4).collect();
    let suffix: String = key
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{prefix}...{suffix}")
}

#[derive(serde::Serialize)]
pub struct KeyInfo {
    pub stored: bool,
    /// First 4 + "..." + last 4 chars, or empty when not stored.
    pub preview: String,
}

#[derive(serde::Serialize)]
pub struct KeychainStatus {
    pub dashscope: KeyInfo,
    pub deepseek: KeyInfo,
}

#[tauri::command]
pub fn get_keychain_status() -> KeychainStatus {
    let dashscope_stored = dashscope_key_exists();
    let dashscope_preview = if dashscope_stored {
        load_dashscope_key()
            .map(|k| mask_key(&k))
            .unwrap_or_default()
    } else {
        String::new()
    };

    let deepseek_stored = deepseek_key_exists();
    let deepseek_preview = if deepseek_stored {
        load_deepseek_key()
            .map(|k| mask_key(&k))
            .unwrap_or_default()
    } else {
        String::new()
    };

    KeychainStatus {
        dashscope: KeyInfo {
            stored: dashscope_stored,
            preview: dashscope_preview,
        },
        deepseek: KeyInfo {
            stored: deepseek_stored,
            preview: deepseek_preview,
        },
    }
}

#[tauri::command]
pub fn save_keychain_dashscope(key: String) -> Result<(), String> {
    let key = key.trim().to_string();
    if key.is_empty() {
        return Err("API key must not be empty".to_string());
    }
    save_dashscope_key(&key)
}

#[tauri::command]
pub fn save_keychain_deepseek(key: String) -> Result<(), String> {
    let key = key.trim().to_string();
    if key.is_empty() {
        return Err("API key must not be empty".to_string());
    }
    save_deepseek_key(&key)
}

#[tauri::command]
pub fn delete_keychain_dashscope() -> Result<(), String> {
    delete_dashscope_key()
}

#[tauri::command]
pub fn delete_keychain_deepseek() -> Result<(), String> {
    delete_deepseek_key()
}

// ── Key format validation ────────────────────────────────────────

#[derive(serde::Serialize)]
pub struct KeyValidation {
    pub valid: bool,
    pub message: String,
}

/// Basic format check shared by both providers.
fn validate_key_format(key: &str, provider: &str) -> Result<(), String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("key must not be empty".to_string());
    }
    if !key.starts_with("sk-") {
        return Err(format!(
            "{provider} API key should start with 'sk-'. \
             The value you entered starts with '{}'.",
            key.chars().take(4).collect::<String>()
        ));
    }
    if key.len() < 20 {
        return Err(format!(
            "{provider} API key is too short ({} characters). Expected at least 20.",
            key.len()
        ));
    }
    Ok(())
}

#[tauri::command]
pub fn validate_dashscope_key_format(key: String) -> KeyValidation {
    match validate_key_format(&key, "DashScope") {
        Ok(()) => KeyValidation {
            valid: true,
            message: "Format looks correct".to_string(),
        },
        Err(msg) => KeyValidation {
            valid: false,
            message: msg,
        },
    }
}

#[tauri::command]
pub fn validate_deepseek_key_format(key: String) -> KeyValidation {
    match validate_key_format(&key, "DeepSeek") {
        Ok(()) => KeyValidation {
            valid: true,
            message: "Format looks correct".to_string(),
        },
        Err(msg) => KeyValidation {
            valid: false,
            message: msg,
        },
    }
}

// ── Connectivity tests ───────────────────────────────────────────

/// Quick test: start a Fun-ASR WebSocket and wait for the provider to
/// emit Connected, which means the server accepted the key and run-task.
#[tauri::command]
pub async fn test_dashscope_connectivity(key: String) -> KeyValidation {
    let key = key.trim().to_string();
    if let Err(msg) = validate_key_format(&key, "DashScope") {
        return KeyValidation {
            valid: false,
            message: msg,
        };
    }

    let provider = crate::asr::FunAsrProvider::new(key);
    let config = crate::asr::AsrConfig {
        provider: "fun-asr".to_string(),
        sample_rate: 16_000,
        language_hints: vec!["zh".to_string()],
    };

    let mut stream = match tokio::time::timeout(
        std::time::Duration::from_secs(8),
        provider.start_stream(config),
    )
    .await
    {
        Ok(Ok(stream)) => stream,
        Ok(Err(error)) => {
            let msg = error.to_string();
            let msg = sanitize_error(&msg);
            return KeyValidation {
                valid: false,
                message: format!("DashScope rejected the key: {msg}"),
            };
        }
        Err(_) => {
            return KeyValidation {
                valid: false,
                message: "DashScope connectivity test timed out — check network".to_string(),
            };
        }
    };

    let mut events = match stream.events() {
        Ok(events) => events,
        Err(error) => {
            let _ = stream.close().await;
            return KeyValidation {
                valid: false,
                message: sanitize_error(&error.to_string()),
            };
        }
    };

    let result = tokio::time::timeout(std::time::Duration::from_secs(8), async {
        while let Some(event) = events.recv().await {
            match event {
                AsrEvent::ConnectionState {
                    state: ConnectionState::Connected,
                } => return Ok(()),
                AsrEvent::Error { message } => return Err(message),
                AsrEvent::ConnectionState {
                    state: ConnectionState::Disconnected,
                } => return Err("DashScope disconnected before task-started".to_string()),
                _ => {}
            }
        }

        Err("DashScope event stream closed before task-started".to_string())
    })
    .await;

    let _ = stream.close().await;

    match result {
        Ok(Ok(())) => KeyValidation {
            valid: true,
            message: "DashScope key is valid — connection succeeded".to_string(),
        },
        Ok(Err(message)) => KeyValidation {
            valid: false,
            message: format!("DashScope rejected the key: {}", sanitize_error(&message)),
        },
        Err(_) => KeyValidation {
            valid: false,
            message: "DashScope connectivity test timed out waiting for task-started".to_string(),
        },
    }
}

/// Quick test: send a minimal chat completion to DeepSeek.
/// Times out after 8 s.
#[tauri::command]
pub async fn test_deepseek_connectivity(key: String) -> KeyValidation {
    let key = key.trim().to_string();
    if let Err(msg) = validate_key_format(&key, "DeepSeek") {
        return KeyValidation {
            valid: false,
            message: msg,
        };
    }

    let client = crate::llm::OpenAICompatibleClient::new(crate::llm::OpenAICompatibleConfig {
        api_key: key,
        base_url: "https://api.deepseek.com/v1".to_string(),
        model: "deepseek-chat".to_string(),
        temperature: 0.0,
        max_tokens: Some(1),
    });

    let request = crate::llm::ChatRequest {
        model: "deepseek-chat".to_string(),
        temperature: 0.0,
        max_tokens: Some(1),
        stream: false,
        messages: vec![crate::llm::Message {
            role: crate::llm::MessageRole::User,
            content: "Hi".to_string(),
        }],
    };

    let result = tokio::time::timeout(
        std::time::Duration::from_secs(8),
        client.test_connectivity(request),
    )
    .await;

    match result {
        Ok(Ok(())) => KeyValidation {
            valid: true,
            message: "DeepSeek key is valid — API accepted the request".to_string(),
        },
        Ok(Err(error)) => {
            let msg = error.to_string();
            let msg = sanitize_error(&msg);
            KeyValidation {
                valid: false,
                message: format!("DeepSeek rejected the key: {msg}"),
            }
        }
        Err(_) => KeyValidation {
            valid: false,
            message: "DeepSeek connectivity test timed out — check network".to_string(),
        },
    }
}

fn sanitize_error(msg: &str) -> String {
    // Replace any sk-... patterns to prevent key leakage
    let mut sanitized = String::new();
    let chars: Vec<char> = msg.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if i + 2 < chars.len() && chars[i] == 's' && chars[i + 1] == 'k' && chars[i + 2] == '-' {
            sanitized.push_str("key-redacted");
            i += 3;
            while i < chars.len()
                && !chars[i].is_whitespace()
                && !matches!(chars[i], '"' | '\'' | ',' | ';' | ')' | ']' | '}')
            {
                i += 1;
            }
        } else {
            sanitized.push(chars[i]);
            i += 1;
        }
    }
    sanitized
}

#[cfg(test)]
mod tests {
    use super::sanitize_error;

    #[test]
    fn sanitize_error_redacts_full_key_like_values() {
        let message = "provider echoed sk-test-redacted-value, then stopped";
        let sanitized = sanitize_error(message);

        assert!(!sanitized.contains("sk-"));
        assert!(!sanitized.contains("redacted-value"));
        assert!(sanitized.contains("key-redacted"));
    }
}
