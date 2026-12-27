use chrono::Utc;
use directories::ProjectDirs;
use oxidekit_core::{OxideError, PipelineSpec, Result, SecurityLimits, ToolId};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppPreferences {
    pub dark_mode: bool,
    pub editor_font_size: f32,
    pub word_wrap: bool,
    pub restore_session: bool,
    pub disable_history: bool,
    pub show_inspector: bool,
    pub limits: SecurityLimits,
}

impl Default for AppPreferences {
    fn default() -> Self {
        Self {
            dark_mode: true,
            editor_font_size: 13.0,
            word_wrap: false,
            restore_session: false,
            disable_history: false,
            show_inspector: true,
            limits: SecurityLimits::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RecentFileRecord {
    pub path: String,
    pub size_bytes: u64,
    pub opened_at_utc: String,
}

pub struct WorkspaceStore {
    conn: Connection,
}

impl WorkspaceStore {
    pub fn default_db_path() -> PathBuf {
        ProjectDirs::from("io", "oxidekit", "OxideKit")
            .map(|d| d.config_dir().join("workspace.sqlite3"))
            .unwrap_or_else(|| PathBuf::from("oxidekit-workspace.sqlite3"))
    }

    pub fn open_default() -> Result<Self> {
        let path = Self::default_db_path();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path).map_err(|e| OxideError::Storage(e.to_string()))?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory().map_err(|e| OxideError::Storage(e.to_string()))?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<()> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS preferences (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS favorites (
                    tool_id TEXT PRIMARY KEY
                );
                CREATE TABLE IF NOT EXISTS recent_tools (
                    tool_id TEXT PRIMARY KEY,
                    used_at_utc TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS recent_files (
                    path TEXT PRIMARY KEY,
                    size_bytes INTEGER NOT NULL,
                    opened_at_utc TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS saved_pipelines (
                    name TEXT PRIMARY KEY,
                    spec_toml TEXT NOT NULL,
                    updated_at_utc TEXT NOT NULL
                );",
            )
            .map_err(|e| OxideError::Storage(e.to_string()))
    }

    pub fn load_preferences(&self) -> AppPreferences {
        let raw: std::result::Result<String, _> = self.conn.query_row(
            "SELECT value FROM preferences WHERE key = 'app_prefs'",
            [],
            |r| r.get(0),
        );
        raw.ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_preferences(&self, prefs: &AppPreferences) -> Result<()> {
        let raw = serde_json::to_string(prefs).map_err(|e| OxideError::Storage(e.to_string()))?;
        self.conn
            .execute(
                "INSERT INTO preferences (key, value) VALUES ('app_prefs', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![raw],
            )
            .map_err(|e| OxideError::Storage(e.to_string()))?;
        if prefs.disable_history {
            self.clear_history()?;
        }
        Ok(())
    }

    pub fn list_favorites(&self) -> Vec<ToolId> {
        let mut stmt = match self
            .conn
            .prepare("SELECT tool_id FROM favorites ORDER BY tool_id")
        {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map([], |r| r.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        rows.filter_map(|r| r.ok())
            .filter_map(|s| serde_json::from_value(serde_json::Value::String(s)).ok())
            .collect()
    }

    pub fn toggle_favorite(&self, tool: ToolId) -> Result<bool> {
        let key = tool_key(tool);
        let exists: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(1) FROM favorites WHERE tool_id = ?1",
                params![key],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if exists > 0 {
            self.conn
                .execute("DELETE FROM favorites WHERE tool_id = ?1", params![key])
                .map_err(|e| OxideError::Storage(e.to_string()))?;
            Ok(false)
        } else {
            self.conn
                .execute("INSERT INTO favorites (tool_id) VALUES (?1)", params![key])
                .map_err(|e| OxideError::Storage(e.to_string()))?;
            Ok(true)
        }
    }

    pub fn record_tool_used(&self, tool: ToolId, prefs: &AppPreferences) -> Result<()> {
        if prefs.disable_history || tool == ToolId::Settings {
            return Ok(());
        }
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO recent_tools (tool_id, used_at_utc) VALUES (?1, ?2)
                 ON CONFLICT(tool_id) DO UPDATE SET used_at_utc = excluded.used_at_utc",
                params![tool_key(tool), now],
            )
            .map_err(|e| OxideError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn list_recent_tools(&self, limit: usize) -> Vec<ToolId> {
        let mut stmt = match self
            .conn
            .prepare("SELECT tool_id FROM recent_tools ORDER BY used_at_utc DESC LIMIT ?1")
        {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map(params![limit as i64], |r| r.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        rows.filter_map(|r| r.ok())
            .filter_map(|s| serde_json::from_value(serde_json::Value::String(s)).ok())
            .collect()
    }

    /// Stores only path + byte size metadata, never file contents or secrets.
    pub fn record_recent_file(
        &self,
        path: &Path,
        size_bytes: u64,
        prefs: &AppPreferences,
    ) -> Result<()> {
        if prefs.disable_history {
            return Ok(());
        }
        let now = Utc::now().to_rfc3339();
        let path_str = path.to_string_lossy().into_owned();
        self.conn
            .execute(
                "INSERT INTO recent_files (path, size_bytes, opened_at_utc) VALUES (?1, ?2, ?3)
                 ON CONFLICT(path) DO UPDATE SET size_bytes = excluded.size_bytes, opened_at_utc = excluded.opened_at_utc",
                params![path_str, size_bytes as i64, now],
            )
            .map_err(|e| OxideError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn list_recent_files(&self, limit: usize) -> Vec<RecentFileRecord> {
        let mut stmt = match self.conn.prepare(
            "SELECT path, size_bytes, opened_at_utc FROM recent_files ORDER BY opened_at_utc DESC LIMIT ?1",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map(params![limit as i64], |r| {
            Ok(RecentFileRecord {
                path: r.get(0)?,
                size_bytes: r.get::<_, i64>(1)?.max(0) as u64,
                opened_at_utc: r.get(2)?,
            })
        }) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        rows.filter_map(|r| r.ok()).collect()
    }

    pub fn save_pipeline(&self, spec: &PipelineSpec) -> Result<()> {
        let toml_text = spec.to_toml()?;
        let now = Utc::now().to_rfc3339();
        self.conn
            .execute(
                "INSERT INTO saved_pipelines (name, spec_toml, updated_at_utc) VALUES (?1, ?2, ?3)
                 ON CONFLICT(name) DO UPDATE SET spec_toml = excluded.spec_toml, updated_at_utc = excluded.updated_at_utc",
                params![spec.name, toml_text, now],
            )
            .map_err(|e| OxideError::Storage(e.to_string()))?;
        Ok(())
    }

    pub fn list_pipelines(&self) -> Vec<PipelineSpec> {
        let mut stmt = match self
            .conn
            .prepare("SELECT spec_toml FROM saved_pipelines ORDER BY updated_at_utc DESC")
        {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = match stmt.query_map([], |r| r.get::<_, String>(0)) {
            Ok(r) => r,
            Err(_) => return Vec::new(),
        };
        rows.filter_map(|r| r.ok())
            .filter_map(|t| PipelineSpec::from_toml(&t).ok())
            .collect()
    }

    pub fn clear_history(&self) -> Result<()> {
        self.conn
            .execute_batch("DELETE FROM recent_tools; DELETE FROM recent_files;")
            .map_err(|e| OxideError::Storage(e.to_string()))
    }
}

fn tool_key(tool: ToolId) -> String {
    serde_json::to_value(tool)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_preferences_favorites_and_respects_disable_history() {
        let store = WorkspaceStore::open_in_memory().unwrap();
        let mut prefs = AppPreferences::default();
        assert!(store.toggle_favorite(ToolId::JsonFormatter).unwrap());
        assert_eq!(store.list_favorites(), vec![ToolId::JsonFormatter]);

        store.record_tool_used(ToolId::Base64, &prefs).unwrap();
        assert_eq!(store.list_recent_tools(10), vec![ToolId::Base64]);

        prefs.disable_history = true;
        store.save_preferences(&prefs).unwrap();
        assert!(store.list_recent_tools(10).is_empty());
        store.record_tool_used(ToolId::UrlEncoder, &prefs).unwrap();
        assert!(store.list_recent_tools(10).is_empty());
    }
}
