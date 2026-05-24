use std::{fs, path::Path};

pub fn load_dashscope_api_key() -> Result<String, String> {
    // 1. Environment variable
    if let Ok(api_key) = std::env::var("ACECUE_DASHSCOPE_API_KEY") {
        let api_key = api_key.trim();
        if !api_key.is_empty() {
            return Ok(api_key.to_string());
        }
    }

    // 2. macOS Keychain
    #[cfg(target_os = "macos")]
    if let Ok(api_key) = crate::keychain::load_dashscope_key() {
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
        let mut fallback_paths = Vec::new();

        for entry in fs::read_dir(dir).map_err(|error| {
            format!(
                "failed to read DashScope key directory {}: {error}",
                dir.display()
            )
        })? {
            let path = entry
                .map_err(|error| format!("failed to read DashScope key entry: {error}"))?
                .path();
            if !path.is_file() {
                continue;
            }

            let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            if !is_dashscope_key_file_candidate(file_name) {
                continue;
            }
            if !is_preferred_dashscope_key_file(file_name) {
                fallback_paths.push(path);
                continue;
            }

            let content = fs::read_to_string(&path).map_err(|error| {
                format!(
                    "failed to read DashScope key file {}: {error}",
                    path.display()
                )
            })?;
            if let Some(api_key) = extract_api_key(&content) {
                return Ok(api_key);
            }
        }

        for path in fallback_paths {
            let content = fs::read_to_string(&path).map_err(|error| {
                format!(
                    "failed to read DashScope key file {}: {error}",
                    path.display()
                )
            })?;
            if let Some(api_key) = extract_api_key(&content) {
                return Ok(api_key);
            }
        }
    }

    Err("DashScope API Key not found. Set ACECUE_DASHSCOPE_API_KEY or place a key file under docs/key/.".to_string())
}

pub(super) fn is_dashscope_key_file_candidate(file_name: &str) -> bool {
    let name = file_name.to_ascii_lowercase();

    !["deepseek", "openai", "claude", "gemini", "anthropic", "llm"]
        .iter()
        .any(|marker| name.contains(marker))
}

pub(super) fn is_preferred_dashscope_key_file(file_name: &str) -> bool {
    let name = file_name.to_ascii_lowercase();

    name.contains("dashscope")
        || name.contains("aliyun")
        || name.contains("alibaba")
        || file_name.contains("阿里")
        || file_name.contains("百炼")
        || file_name.contains("业务空间")
}

fn extract_api_key(content: &str) -> Option<String> {
    content
        .split(|character: char| {
            character == ',' || character == '\n' || character == '\r' || character == '"'
        })
        .map(str::trim)
        .find(|field| field.starts_with("sk-") && field.len() > 12)
        .map(ToString::to_string)
}
