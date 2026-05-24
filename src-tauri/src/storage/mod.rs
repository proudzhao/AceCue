use std::{
    error::Error,
    fmt, fs,
    path::{Path, PathBuf},
};

use rusqlite::Connection;
use serde::Serialize;
use tauri::{AppHandle, Manager};
use uuid::Uuid;

const DATABASE_FILE_NAME: &str = "acecue.sqlite3";
const CURRENT_SCHEMA_VERSION: i64 = 2;

const MIGRATION_001_INITIAL_SCHEMA: &str = r#"
CREATE TABLE interview_config (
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
);

CREATE TABLE history_sessions (
    id TEXT PRIMARY KEY,
    started_at INTEGER NOT NULL,
    ended_at INTEGER,
    job_title TEXT,
    mode TEXT NOT NULL,
    config_snapshot_json TEXT NOT NULL
);

CREATE TABLE transcripts (
    id TEXT PRIMARY KEY,
    history_session_id TEXT NOT NULL REFERENCES history_sessions(id),
    timestamp_ms INTEGER NOT NULL,
    speaker TEXT NOT NULL,
    text TEXT NOT NULL,
    is_final INTEGER NOT NULL,
    confidence REAL
);

CREATE TABLE answers (
    id TEXT PRIMARY KEY,
    history_session_id TEXT NOT NULL REFERENCES history_sessions(id),
    trigger_timestamp_ms INTEGER NOT NULL,
    context_snapshot TEXT NOT NULL,
    answer_text TEXT NOT NULL,
    llm_provider TEXT NOT NULL,
    llm_model TEXT NOT NULL,
    usage_input_tokens INTEGER,
    usage_output_tokens INTEGER,
    user_edited INTEGER DEFAULT 0
);

CREATE INDEX idx_transcripts_session
    ON transcripts(history_session_id, timestamp_ms);

CREATE INDEX idx_answers_session
    ON answers(history_session_id, trigger_timestamp_ms);
"#;

const MIGRATION_002_APP_SETTINGS: &str = r#"
CREATE TABLE app_settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);
"#;

pub type StorageResult<T> = Result<T, StorageError>;

#[derive(Debug, Clone)]
pub struct StorageError {
    message: String,
}

impl StorageError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for StorageError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl Error for StorageError {}

impl From<rusqlite::Error> for StorageError {
    fn from(error: rusqlite::Error) -> Self {
        Self::new(format!("database error: {error}"))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct StorageStatus {
    pub database_path: String,
    pub database_exists: bool,
    pub database_key_stored: bool,
    pub initialized: bool,
    pub cipher_version: Option<String>,
    pub schema_version: Option<i64>,
}

#[tauri::command]
pub fn get_storage_status(app: AppHandle) -> Result<StorageStatus, String> {
    let path = database_path(&app)?;
    let database_key_stored = crate::keychain::database_key_exists();
    let (initialized, cipher_version, schema_version) = if database_key_stored && path.exists() {
        let status: Result<(String, i64), String> = (|| {
            let key = load_or_create_database_key()?;
            let connection =
                open_encrypted_database_at(&path, &key).map_err(|error| error.to_string())?;
            let cipher_version =
                read_cipher_version(&connection).map_err(|error| error.to_string())?;
            let schema_version =
                current_schema_version(&connection).map_err(|error| error.to_string())?;
            Ok((cipher_version, schema_version))
        })();

        match status {
            Ok((cipher_version, schema_version)) => {
                (true, Some(cipher_version), Some(schema_version))
            }
            Err(_) => (false, None, None),
        }
    } else {
        (false, None, None)
    };

    Ok(StorageStatus {
        database_path: path.display().to_string(),
        database_exists: path.exists(),
        database_key_stored,
        initialized,
        cipher_version,
        schema_version,
    })
}

#[tauri::command]
pub fn initialize_storage(app: AppHandle) -> Result<StorageStatus, String> {
    let path = database_path(&app)?;
    let connection = open_app_database(&app)?;
    let cipher_version = read_cipher_version(&connection).map_err(|error| error.to_string())?;
    let schema_version = current_schema_version(&connection).map_err(|error| error.to_string())?;

    Ok(StorageStatus {
        database_path: path.display().to_string(),
        database_exists: path.exists(),
        database_key_stored: crate::keychain::database_key_exists(),
        initialized: true,
        cipher_version: Some(cipher_version),
        schema_version: Some(schema_version),
    })
}

#[tauri::command]
pub fn delete_storage_database_key() -> Result<(), String> {
    crate::keychain::delete_database_key()
}

fn database_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|error| format!("failed to resolve app data directory: {error}"))?;
    Ok(dir.join(DATABASE_FILE_NAME))
}

pub fn open_app_database(app: &AppHandle) -> Result<Connection, String> {
    let path = database_path(app)?;
    let key = load_or_create_database_key()?;
    let connection = open_encrypted_database_at(&path, &key).map_err(|error| error.to_string())?;
    run_migrations(&connection).map_err(|error| error.to_string())?;
    Ok(connection)
}

fn load_or_create_database_key() -> Result<String, String> {
    if let Ok(key) = crate::keychain::load_database_key() {
        let key = key.trim().to_string();
        if !key.is_empty() {
            return Ok(key);
        }
    }

    let key = generate_database_key();
    crate::keychain::save_database_key(&key)?;
    Ok(key)
}

fn generate_database_key() -> String {
    [
        Uuid::new_v4().simple().to_string(),
        Uuid::new_v4().simple().to_string(),
        Uuid::new_v4().simple().to_string(),
        Uuid::new_v4().simple().to_string(),
    ]
    .join("")
}

fn open_encrypted_database_at(path: &Path, key: &str) -> StorageResult<Connection> {
    if key.trim().is_empty() {
        return Err(StorageError::new("database encryption key is missing"));
    }

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|error| {
            StorageError::new(format!(
                "failed to create database directory {}: {error}",
                parent.display()
            ))
        })?;
    }

    let connection = Connection::open(path)?;
    apply_database_key(&connection, key)?;
    let cipher_version = read_cipher_version(&connection)?;
    if cipher_version.trim().is_empty() {
        return Err(StorageError::new(
            "SQLCipher is not available; cipher_version is empty",
        ));
    }
    connection.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(connection)
}

fn apply_database_key(connection: &Connection, key: &str) -> StorageResult<()> {
    let escaped = key.replace('\'', "''");
    connection.execute_batch(&format!("PRAGMA key = '{escaped}';"))?;
    Ok(())
}

fn read_cipher_version(connection: &Connection) -> StorageResult<String> {
    connection
        .query_row("PRAGMA cipher_version;", [], |row| row.get::<_, String>(0))
        .map_err(StorageError::from)
}

fn run_migrations(connection: &Connection) -> StorageResult<()> {
    connection.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at INTEGER NOT NULL
        );",
    )?;

    apply_migration(
        connection,
        1,
        "initial_m3_schema",
        MIGRATION_001_INITIAL_SCHEMA,
    )?;
    apply_migration(connection, 2, "app_settings", MIGRATION_002_APP_SETTINGS)?;

    let version = current_schema_version(connection)?;
    if version != CURRENT_SCHEMA_VERSION {
        return Err(StorageError::new(format!(
            "unexpected schema version {version}, expected {CURRENT_SCHEMA_VERSION}"
        )));
    }

    Ok(())
}

fn apply_migration(
    connection: &Connection,
    version: i64,
    name: &str,
    sql: &str,
) -> StorageResult<()> {
    if migration_applied(connection, version)? {
        return Ok(());
    }

    let transaction = connection.unchecked_transaction()?;
    transaction.execute_batch(sql)?;
    transaction.execute(
        "INSERT INTO schema_migrations (version, name, applied_at)
         VALUES (?1, ?2, strftime('%s', 'now'));",
        (version, name),
    )?;
    transaction.commit()?;
    Ok(())
}

fn migration_applied(connection: &Connection, version: i64) -> StorageResult<bool> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM schema_migrations WHERE version = ?1;",
        [version],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

fn current_schema_version(connection: &Connection) -> StorageResult<i64> {
    let table_exists = object_exists(connection, "table", "schema_migrations")?;
    if !table_exists {
        return Ok(0);
    }

    connection
        .query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations;",
            [],
            |row| row.get(0),
        )
        .map_err(StorageError::from)
}

fn object_exists(connection: &Connection, object_type: &str, name: &str) -> StorageResult<bool> {
    let count: i64 = connection.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = ?1 AND name = ?2;",
        (object_type, name),
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

#[cfg(test)]
mod tests {
    use super::{
        current_schema_version, generate_database_key, object_exists, open_encrypted_database_at,
        read_cipher_version, run_migrations,
    };

    #[test]
    fn generated_database_key_has_enough_entropy_text() {
        let key = generate_database_key();

        assert_eq!(key.len(), 128);
        assert!(key.chars().all(|character| character.is_ascii_hexdigit()));
    }

    #[test]
    fn opens_encrypted_database_with_sqlcipher() {
        let path = std::env::temp_dir().join(format!(
            "acecue-storage-test-{}.sqlite3",
            uuid::Uuid::new_v4()
        ));
        let key = generate_database_key();

        {
            let connection = open_encrypted_database_at(&path, &key).unwrap();
            let cipher_version = read_cipher_version(&connection).unwrap();
            assert!(!cipher_version.trim().is_empty());
            connection
                .execute_batch("CREATE TABLE smoke (id INTEGER PRIMARY KEY, value TEXT);")
                .unwrap();
        }

        {
            let connection = open_encrypted_database_at(&path, &key).unwrap();
            let count: i64 = connection
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'smoke';",
                    [],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(count, 1);
        }

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn rejects_empty_database_key() {
        let path = std::env::temp_dir().join(format!(
            "acecue-storage-empty-key-{}.sqlite3",
            uuid::Uuid::new_v4()
        ));

        let result = open_encrypted_database_at(&path, "");

        assert!(result.is_err());
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn migrates_empty_database_to_current_schema() {
        let path = std::env::temp_dir().join(format!(
            "acecue-storage-schema-{}.sqlite3",
            uuid::Uuid::new_v4()
        ));
        let key = generate_database_key();
        let connection = open_encrypted_database_at(&path, &key).unwrap();

        assert_eq!(current_schema_version(&connection).unwrap(), 0);

        run_migrations(&connection).unwrap();

        assert_eq!(current_schema_version(&connection).unwrap(), 2);
        for table in [
            "schema_migrations",
            "interview_config",
            "history_sessions",
            "transcripts",
            "answers",
            "app_settings",
        ] {
            assert!(object_exists(&connection, "table", table).unwrap());
        }
        assert!(object_exists(&connection, "index", "idx_transcripts_session").unwrap());
        assert!(object_exists(&connection, "index", "idx_answers_session").unwrap());

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn migrations_are_idempotent() {
        let path = std::env::temp_dir().join(format!(
            "acecue-storage-idempotent-{}.sqlite3",
            uuid::Uuid::new_v4()
        ));
        let key = generate_database_key();
        let connection = open_encrypted_database_at(&path, &key).unwrap();

        run_migrations(&connection).unwrap();
        run_migrations(&connection).unwrap();

        let migration_count: i64 = connection
            .query_row("SELECT COUNT(*) FROM schema_migrations;", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(migration_count, 2);

        let _ = std::fs::remove_file(path);
    }
}
