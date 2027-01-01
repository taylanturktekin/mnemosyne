use anyhow::{Context, Result};
use chrono::Utc;
use rand::RngCore;
use rusqlite::{params, Connection};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard};

const SCHEMA_SQL: &str = include_str!("schema.sql");

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
            crate::config::enforce_dir_mode_0700(parent);
        }
        let conn = Connection::open(path)
            .with_context(|| format!("failed to open SQLite db at {}", path.display()))?;
        let db = Self::init_connection(conn)?;
        crate::config::enforce_file_mode_0600(path);
        let wal = path.with_extension("db-wal");
        if wal.exists() {
            crate::config::enforce_file_mode_0600(&wal);
        }
        let shm = path.with_extension("db-shm");
        if shm.exists() {
            crate::config::enforce_file_mode_0600(&shm);
        }
        Ok(db)
    }

    #[allow(dead_code)]
    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init_connection(conn)
    }

    fn init_connection(conn: Connection) -> Result<Self> {
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch(SCHEMA_SQL)?;
        Self::ensure_migrations(&conn)?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.seed_defaults()?;
        Ok(db)
    }

    /// Idempotent additive migrations for existing SQLite databases and restored pre-v1.0.7 backups.
    pub fn ensure_migrations(conn: &Connection) -> Result<()> {
        let mut stmt = conn.prepare("PRAGMA table_info(memories)")?;
        let existing_cols: std::collections::HashSet<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))?
            .filter_map(|r| r.ok())
            .collect();
        drop(stmt);

        if !existing_cols.contains("hit_count") {
            conn.execute(
                "ALTER TABLE memories ADD COLUMN hit_count INTEGER NOT NULL DEFAULT 0",
                [],
            )?;
        }
        if !existing_cols.contains("last_hit_at") {
            conn.execute("ALTER TABLE memories ADD COLUMN last_hit_at TEXT", [])?;
        }
        if !existing_cols.contains("last_hit_by") {
            conn.execute("ALTER TABLE memories ADD COLUMN last_hit_by TEXT", [])?;
        }
        conn.execute(
            "CREATE INDEX IF NOT EXISTS idx_memories_hit_count ON memories(hit_count DESC)",
            [],
        )?;
        Ok(())
    }

    pub fn lock(&self) -> MutexGuard<'_, Connection> {
        self.conn.lock().expect("database mutex poisoned")
    }

    fn seed_defaults(&self) -> Result<()> {
        let conn = self.lock();
        let now = Utc::now().to_rfc3339();

        let state_defaults = [
            ("privacy_mode", "false"),
            ("owner_name", "User"),
        ];
        for (k, v) in state_defaults {
            conn.execute(
                "INSERT OR IGNORE INTO system_state (key, value, updated_at) VALUES (?1, ?2, ?3)",
                params![k, v, now],
            )?;
        }
        conn.execute(
            "INSERT INTO system_state (key, value, updated_at) VALUES ('protocol_version', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![crate::domain::PROTOCOL_VERSION, now],
        )?;

        let default_categories = [
            ("identity", None, "Core personal identity and background", "shared"),
            ("preferences", None, "Personal preferences and habits", "shared"),
            (
                "preferences.communication",
                Some("preferences"),
                "Communication style, language, response format",
                "shared",
            ),
            (
                "preferences.work",
                Some("preferences"),
                "Work habits, workflow, tooling preferences",
                "shared",
            ),
            (
                "preferences.learning",
                Some("preferences"),
                "Learning style and study preferences",
                "shared",
            ),
            ("education", None, "Schools, degrees, courses, study objectives", "shared"),
            ("technology", None, "Hardware, software, tools, configurations", "shared"),
            (
                "technology.devices",
                Some("technology"),
                "Owned computers, tablets, phones, gadgets",
                "shared",
            ),
            ("projects", None, "Active and past personal/work projects", "shared"),
            ("finance", None, "Financial goals and portfolio information", "restricted"),
            (
                "finance.investments",
                Some("finance"),
                "Investment instruments, holdings, strategy",
                "restricted",
            ),
            ("people", None, "Important people and relationships", "restricted"),
            ("plans", None, "Short- and long-term plans and commitments", "shared"),
            ("events", None, "Notable personal milestones and events", "shared"),
            ("interests", None, "Hobbies, likes, dislikes, media", "shared"),
        ];

        for (name, parent, desc, sensitivity) in default_categories {
            conn.execute(
                "INSERT OR IGNORE INTO categories (name, parent, description, sensitivity, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![name, parent, desc, sensitivity, now],
            )?;
        }

        // Seed minimal core profile if empty
        let core_defaults = [
            ("name", "User", "identity", "shared"),
        ];
        for (k, v, cat, vis) in core_defaults {
            conn.execute(
                "INSERT OR IGNORE INTO core_profile (key, value, category, visibility, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![k, v, cat, vis, now],
            )?;
        }

        // Seed default global working memory row
        conn.execute(
            "INSERT OR IGNORE INTO working_memory (scope, active_objectives, recent_context, unresolved_questions, source_app, updated_at)
             VALUES ('global', '[]', '', '[]', 'system', ?1)",
            params![now],
        )?;

        Ok(())
    }

    /// Updates the stored owner name in `system_state` and `core_profile` during initialization.
    pub fn set_owner_name(&self, owner: &str) -> Result<()> {
        let trimmed = owner.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let conn = self.lock();
        let now = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO system_state (key, value, updated_at) VALUES ('owner_name', ?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![trimmed, now],
        )?;
        conn.execute(
            "INSERT INTO core_profile (key, value, category, visibility, updated_at)
             VALUES ('name', ?1, 'identity', 'shared', ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![trimmed, now],
        )?;
        Ok(())
    }

    /// Ensures a dot-separated category and all of its ancestors exist in `categories`.
    pub fn ensure_category(conn: &Connection, category: &str) -> Result<()> {
        let cleaned = category.trim().to_lowercase();
        if cleaned.is_empty() {
            return Ok(());
        }
        let now = Utc::now().to_rfc3339();
        let parts: Vec<&str> = cleaned.split('.').filter(|p| !p.is_empty()).collect();
        let mut accum = String::new();
        let mut parent: Option<String> = None;
        for part in parts {
            if !accum.is_empty() {
                accum.push('.');
            }
            accum.push_str(part);
            let sensitivity = if accum == "finance"
                || accum.starts_with("finance.")
                || accum == "medical"
                || accum.starts_with("medical.")
                || accum == "people"
                || accum.starts_with("people.")
            {
                "restricted"
            } else {
                "shared"
            };
            conn.execute(
                "INSERT OR IGNORE INTO categories (name, parent, description, sensitivity, created_at)
                 VALUES (?1, ?2, '', ?3, ?4)",
                params![accum, parent, sensitivity, now],
            )?;
            parent = Some(accum.clone());
        }
        Ok(())
    }
}

pub fn generate_token() -> String {
    let mut bytes = [0u8; 24];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!("mne_{}", hex::encode(bytes))
}

pub fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn new_id(prefix: &str) -> String {
    let raw = uuid::Uuid::new_v4().simple().to_string();
    format!("{}_{}", prefix, &raw[..12])
}
