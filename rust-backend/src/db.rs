use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use rusqlite::{params, Connection};
use tokio::sync::{Mutex, Notify};

use crate::error::ApiError;

#[derive(Clone)]
pub struct AppContext {
    pub db_path: PathBuf,
    pub uploads_dir: PathBuf,
    pub static_dir: PathBuf,
    pub dist_dir: PathBuf,
    pub apk_path: PathBuf,
    pub db_lock: Arc<Mutex<()>>,
    pub pg_url: Option<String>,
    pub pg_sync_lock: Arc<Mutex<()>>,
    pub pg_notify: Arc<Notify>,
}

impl AppContext {
    pub fn open_conn(&self) -> Result<Connection, ApiError> {
        open_sqlite_conn(&self.db_path)
    }

    pub fn trigger_cloud_sync(&self, blocking_hint: bool) {
        if self.pg_url.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
            return;
        }
        if blocking_hint {
            self.pg_notify.notify_one();
        } else {
            self.pg_notify.notify_one();
        }
    }
}

pub fn open_sqlite_conn(db_path: &Path) -> Result<Connection, ApiError> {
    let conn = Connection::open(db_path)?;
    conn.busy_timeout(Duration::from_secs(20))?;
    conn.execute_batch("PRAGMA foreign_keys = ON;")?;
    Ok(conn)
}

pub fn checkpoint_wal(conn: &Connection) {
    let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
}

pub fn now_iso() -> String {
    chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%.6f").to_string()
}

pub fn init_migrations(db_path: &Path) -> Result<(), ApiError> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(ApiError::db)?;
    }
    let conn = open_sqlite_conn(db_path)?;
    conn.execute_batch(
        "
        PRAGMA journal_mode = WAL;
        PRAGMA synchronous = NORMAL;

        CREATE TABLE IF NOT EXISTS users (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            role TEXT NOT NULL DEFAULT 'OPERATOR',
            phone TEXT DEFAULT '',
            avatar TEXT DEFAULT '🎬',
            password_hash TEXT DEFAULT '',
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS sessions (
            token TEXT PRIMARY KEY,
            user_id TEXT NOT NULL,
            created_at TEXT NOT NULL,
            expires_at TEXT DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS studios (
            id TEXT PRIMARY KEY,
            code TEXT NOT NULL,
            name TEXT NOT NULL,
            description TEXT DEFAULT ''
        );

        CREATE TABLE IF NOT EXISTS items (
            id TEXT PRIMARY KEY,
            code TEXT UNIQUE NOT NULL,
            category TEXT NOT NULL,
            name TEXT NOT NULL,
            unit_number INTEGER NOT NULL,
            total_units INTEGER NOT NULL,
            home_location TEXT REFERENCES studios(id),
            current_location TEXT REFERENCES studios(id),
            is_stationary INTEGER DEFAULT 0,
            current_holder_id TEXT REFERENCES users(id),
            status TEXT NOT NULL DEFAULT 'available',
            condition TEXT NOT NULL DEFAULT 'good',
            note TEXT DEFAULT '',
            photo_url TEXT,
            last_action_date TEXT,
            last_action_by TEXT,
            active_kit_id TEXT DEFAULT NULL,
            active_kit_name TEXT DEFAULT NULL
        );

        CREATE TABLE IF NOT EXISTS kits (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            description TEXT DEFAULT '',
            icon TEXT DEFAULT '🎒',
            created_by TEXT,
            created_at TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS kit_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            kit_id TEXT REFERENCES kits(id) ON DELETE CASCADE,
            category TEXT NOT NULL,
            model_name TEXT NOT NULL,
            quantity INTEGER NOT NULL DEFAULT 1,
            UNIQUE(kit_id, category, model_name)
        );

        CREATE TABLE IF NOT EXISTS history (
            id TEXT PRIMARY KEY,
            action TEXT NOT NULL,
            item_code TEXT,
            item_name TEXT,
            unit_number INTEGER,
            user_id TEXT,
            user_name TEXT,
            from_user_id TEXT,
            from_user_name TEXT,
            to_user_id TEXT,
            to_user_name TEXT,
            from_location TEXT,
            studio_name TEXT,
            note TEXT,
            timestamp TEXT NOT NULL
        );

        CREATE TABLE IF NOT EXISTS damages (
            id TEXT PRIMARY KEY,
            item_code TEXT NOT NULL,
            item_name TEXT NOT NULL,
            unit_number INTEGER,
            reported_by_id TEXT,
            reported_by_name TEXT,
            responsible_user_id TEXT,
            responsible_user_name TEXT,
            severity TEXT NOT NULL,
            description TEXT DEFAULT '',
            photo_url TEXT,
            created_at TEXT NOT NULL,
            resolved INTEGER DEFAULT 0,
            resolved_at TEXT,
            resolved_by TEXT,
            resolve_note TEXT
        );

        CREATE TABLE IF NOT EXISTS chat_messages (
            id TEXT PRIMARY KEY,
            channel TEXT NOT NULL DEFAULT 'general',
            sender_id TEXT NOT NULL,
            sender_name TEXT NOT NULL,
            sender_role TEXT DEFAULT 'OPERATOR',
            sender_avatar TEXT DEFAULT '👤',
            message TEXT DEFAULT '',
            photo_url TEXT,
            item_code TEXT,
            item_name TEXT,
            media_type TEXT,
            media_url TEXT,
            file_name TEXT,
            file_size INTEGER DEFAULT 0,
            duration_sec INTEGER DEFAULT 0,
            created_at TEXT NOT NULL
        );

        CREATE INDEX IF NOT EXISTS idx_items_code ON items(code);
        CREATE INDEX IF NOT EXISTS idx_items_holder ON items(current_holder_id);
        CREATE INDEX IF NOT EXISTS idx_items_status ON items(status);
        CREATE INDEX IF NOT EXISTS idx_items_location ON items(current_location);
        CREATE INDEX IF NOT EXISTS idx_history_item ON history(item_code);
        CREATE INDEX IF NOT EXISTS idx_history_time ON history(timestamp DESC);
        CREATE INDEX IF NOT EXISTS idx_damages_item ON damages(item_code);
        CREATE INDEX IF NOT EXISTS idx_damages_resolved ON damages(resolved);
        CREATE INDEX IF NOT EXISTS idx_chat_channel_time ON chat_messages (channel, created_at);
        ",
    )?;

    ensure_column(&conn, "users", "password_hash", "TEXT DEFAULT ''")?;
    ensure_column(&conn, "sessions", "expires_at", "TEXT DEFAULT ''")?;
    ensure_column(&conn, "items", "active_kit_id", "TEXT DEFAULT NULL")?;
    ensure_column(&conn, "items", "active_kit_name", "TEXT DEFAULT NULL")?;
    ensure_column(&conn, "chat_messages", "media_type", "TEXT")?;
    ensure_column(&conn, "chat_messages", "media_url", "TEXT")?;
    ensure_column(&conn, "chat_messages", "file_name", "TEXT")?;
    ensure_column(&conn, "chat_messages", "file_size", "INTEGER DEFAULT 0")?;
    ensure_column(&conn, "chat_messages", "duration_sec", "INTEGER DEFAULT 0")?;

    // Legacy 'baza' -> 's1' consolidation only if 's1' exists
    let s1_exists: Option<i64> = conn
        .query_row("SELECT 1 FROM studios WHERE id = 's1'", [], |r| r.get(0))
        .ok();
    if s1_exists.is_some() {
        conn.execute("UPDATE items SET home_location = 's1' WHERE home_location = 'baza'", params![])?;
        conn.execute("UPDATE items SET current_location = 's1' WHERE current_location = 'baza'", params![])?;
        conn.execute("DELETE FROM studios WHERE id = 'baza'", params![])?;
    }

    Ok(())
}

fn ensure_column(conn: &Connection, table: &str, col_name: &str, col_def: &str) -> Result<(), ApiError> {
    let pragma_sql = format!("PRAGMA table_info({})", table);
    let mut stmt = conn.prepare(&pragma_sql)?;
    let cols: Vec<String> = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<Result<Vec<_>, _>>()?;
    if !cols.iter().any(|c| c == col_name) {
        let alter_sql = format!("ALTER TABLE {} ADD COLUMN {} {}", table, col_name, col_def);
        conn.execute(&alter_sql, [])?;
    }
    Ok(())
}
