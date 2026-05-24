use std::{fs, path::Path};

pub fn load_deepseek_api_key() -> Result<String, String> {
    // 1. Environment variable
    if let Ok(api_key) = std::env::var("ACECUE_DEEPSEEK_API_KEY") {
        let api_key = api_key.trim();
        if !api_key.is_empty() {
            return Ok(api_key.to_string());
        }
    }

    // 2. macOS Keychain
    #[cfg(target_os = "macos")]
    if let Ok(api_key) = crate::keychain::load_deepseek_key() {
        if !api_key.trim().is_empty() {
            return Ok(api_key);
        }
    }

    // 3. docs/key/ fallback
    for dir in ["../docs/key", "docs/key"] {
        let dir = Path::new(dir);
        if !dir.exists() {
            continue;
        }

        for entry in fs::read_dir(dir).map_err(|error| {
            format!(
                "failed to read DeepSeek key directory {}: {error}",
                dir.display()
            )
        })? {
            let path = entry
                .map_err(|error| format!("failed to read DeepSeek key entry: {error}"))?
                .path();
            if !path.is_file() {
                continue;
            }
            if !path
                .file_name()
                .and_then(|name| name.to_str())
                .map(|name| name.to_ascii_lowercase().contains("deepseek"))
                .unwrap_or(false)
            {
                continue;
            }

            let content = fs::read_to_string(&path).map_err(|error| {
                format!(
                    "failed to read DeepSeek key file {}: {error}",
                    path.display()
                )
            })?;
            if let Some(api_key) = extract_api_key(&content) {
                return Ok(api_key);
            }
        }
    }

    Err("DeepSeek API Key not found. Set ACECUE_DEEPSEEK_API_KEY or place a DeepSeek key file under docs/key/.".to_string())
}

pub(super) fn extract_api_key(content: &str) -> Option<String> {
    content
        .split(|character: char| {
            character == ',' || character == '\n' || character == '\r' || character == '"'
        })
        .map(str::trim)
        .find(|field| field.starts_with("sk-") && field.len() > 12)
        .map(ToString::to_string)
}
