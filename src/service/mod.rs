pub mod doctor;
pub mod extractor;
pub mod importers;
pub mod mirror;
pub mod search;

use crate::config::Config;
use crate::db::{generate_token, hash_token, new_id, Database};
use crate::domain::secrets::detect_secret;
use crate::domain::text::{build_fts_query, estimate_tokens, fold_tr_en, slugify};
use crate::domain::{
    default_confidence_for_source, normalize_source_type, ActionEvent, AdminMemoryRecord, ArchiveHit,
    CategoryInfo, ClientContext, ForgetRequestRecord, MemoryRecord, OpStatus, ProjectRecord,
    ProtocolResponse, WorkingMemoryRecord, PROTOCOL_VERSION,
};
use crate::service::search::{cosine_similarity, decode_vector, encode_vector, OllamaEmbedder};
use anyhow::{anyhow, Result};
use chrono::Utc;
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct MnemosyneService {
    pub cfg: Config,
    pub db: Database,
    pub embedder: OllamaEmbedder,
    pub action_tx: broadcast::Sender<ActionEvent>,
    pub admin_token: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SearchParams {
    pub query: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default = "default_search_limit")]
    pub limit: usize,
    pub max_tokens: Option<usize>,
    #[serde(default)]
    pub include_historical: bool,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
}

fn default_search_limit() -> usize {
    5
}

#[derive(Debug, Clone, Deserialize)]
pub struct ArchiveSearchParams {
    pub query: String,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub source_app: Option<String>,
    #[serde(default = "default_archive_limit")]
    pub limit: usize,
    pub max_tokens: Option<usize>,
}

fn default_archive_limit() -> usize {
    3
}

#[derive(Debug, Clone, Deserialize)]
pub struct SaveParams {
    pub category: String,
    #[serde(rename = "type", default = "default_memory_type")]
    pub memory_type: String,
    pub content: String,
    #[serde(default = "default_source_type")]
    pub source: String,
    #[serde(default = "default_importance")]
    pub importance: i64,
    #[serde(default = "default_visibility")]
    pub visibility: String,
    pub confidence: Option<f64>,
    pub valid_from: Option<String>,
    pub valid_until: Option<String>,
    pub source_session: Option<String>,
}

fn default_memory_type() -> String {
    "fact".to_string()
}
fn default_source_type() -> String {
    "assistant_inference".to_string()
}
fn default_importance() -> i64 {
    5
}
fn default_visibility() -> String {
    "shared".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateParams {
    pub id: String,
    pub expected_version: i64,
    pub content: String,
    #[serde(default)]
    pub reason: String,
    #[serde(default = "default_true")]
    pub preserve_history: bool,
    pub valid_from: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Deserialize)]
pub struct RelateParams {
    pub source_id: String,
    pub target_id: String,
    pub relationship: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProjectQuery {
    pub project: String,
    #[serde(default)]
    pub include: Vec<String>,
    pub max_tokens: Option<usize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ProjectUpsertParams {
    pub name: String,
    pub slug: Option<String>,
    pub objective: Option<String>,
    pub current_status: Option<String>,
    pub latest_decisions: Option<Vec<String>>,
    pub pending_tasks: Option<Vec<String>>,
    pub handoff_path: Option<String>,
    pub visibility: Option<String>,
    pub expected_version: Option<i64>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ForgetParams {
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct WorkingUpdateParams {
    #[serde(default = "default_scope")]
    pub scope: String,
    pub active_objectives: Option<Vec<String>>,
    pub recent_context: Option<String>,
    pub unresolved_questions: Option<Vec<String>>,
}

fn default_scope() -> String {
    "global".to_string()
}

#[derive(Debug, Clone, Deserialize)]
pub struct ArchiveTurnInput {
    pub role: String,
    pub content: String,
    pub timestamp: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ArchiveIngestParams {
    pub source_app: String,
    pub external_id: Option<String>,
    pub title: Option<String>,
    pub started_at: Option<String>,
    pub visibility: Option<String>,
    pub messages: Vec<ArchiveTurnInput>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ClientSummary {
    pub id: String,
    pub name: String,
    pub role: String,
    pub allowed_categories: Vec<String>,
    pub denied_categories: Vec<String>,
    pub can_read: bool,
    pub can_write: bool,
    pub can_auto_approve_explicit: bool,
    pub can_delete: bool,
    pub can_read_archive: bool,
    pub can_write_archive: bool,
    pub created_at: String,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateClientRequest {
    pub name: String,
    #[serde(default = "default_role")]
    pub role: String,
    #[serde(default = "default_allowed_cats")]
    pub allowed_categories: Vec<String>,
    #[serde(default)]
    pub denied_categories: Vec<String>,
    #[serde(default = "default_true")]
    pub can_read: bool,
    #[serde(default = "default_true")]
    pub can_write: bool,
    #[serde(default = "default_true")]
    pub can_auto_approve_explicit: bool,
    #[serde(default)]
    pub can_delete: bool,
    #[serde(default = "default_true")]
    pub can_read_archive: bool,
    #[serde(default = "default_true")]
    pub can_write_archive: bool,
}

fn default_role() -> String {
    "client".to_string()
}
fn default_allowed_cats() -> Vec<String> {
    vec![
        "identity".into(),
        "preferences".into(),
        "education".into(),
        "technology".into(),
        "projects".into(),
        "plans".into(),
        "interests".into(),
    ]
}

#[derive(Debug, Clone, Serialize)]
pub struct ConversationSummary {
    pub id: String,
    pub source_app: String,
    pub title: String,
    pub started_at: String,
    pub message_count: i64,
    pub extracted_at: Option<String>,
}

impl MnemosyneService {
    pub fn new(cfg: Config, db: Database) -> Self {
        let embedder = OllamaEmbedder::new(cfg.ollama.clone());
        let (action_tx, _) = broadcast::channel(256);
        let admin_token = generate_token();
        Self {
            cfg,
            db,
            embedder,
            action_tx,
            admin_token,
        }
    }

    pub fn subscribe_actions(&self) -> broadcast::Receiver<ActionEvent> {
        self.action_tx.subscribe()
    }

    #[allow(clippy::too_many_arguments)]
    fn record_action(
        &self,
        ctx: &ClientContext,
        action_type: &str,
        summary: String,
        target_layer: &str,
        target_path: String,
        category: &str,
        record_id: Option<String>,
        source_type: &str,
        visibility: &str,
        status: &str,
        reason: Option<String>,
        before_json: Option<Value>,
        after_json: Option<Value>,
    ) {
        // Section 14: Never record sensitive content into logs/action feed when Privacy Mode is active
        if self.effective_privacy(ctx) {
            return;
        }
        let now = Utc::now().to_rfc3339();
        let before_str = before_json.as_ref().map(|v| v.to_string());
        let after_str = after_json.as_ref().map(|v| v.to_string());

        let inserted_id = {
            let conn = self.db.lock();
            match conn.execute(
                "INSERT INTO action_events (
                    timestamp, action_type, summary, target_layer, target_path, category,
                    record_id, client_name, source_type, visibility, status, reason,
                    before_json, after_json
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
                params![
                    now,
                    action_type,
                    summary,
                    target_layer,
                    target_path,
                    category,
                    record_id,
                    ctx.name,
                    source_type,
                    visibility,
                    status,
                    reason,
                    before_str,
                    after_str
                ],
            ) {
                Ok(_) => conn.last_insert_rowid(),
                Err(_) => return,
            }
        };

        let ev = ActionEvent {
            id: inserted_id,
            timestamp: now,
            action_type: action_type.to_string(),
            summary,
            target_layer: target_layer.to_string(),
            target_path,
            category: category.to_string(),
            record_id,
            client_name: ctx.name.clone(),
            source_type: source_type.to_string(),
            visibility: visibility.to_string(),
            status: status.to_string(),
            reason,
            before_json,
            after_json,
        };
        let _ = self.action_tx.send(ev);
    }

    pub fn list_action_events(&self, limit: usize, after_id: Option<i64>) -> Result<Vec<ActionEvent>> {
        let conn = self.db.lock();
        let mut out = Vec::new();
        if let Some(aid) = after_id {
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, action_type, summary, target_layer, target_path, category,
                        record_id, client_name, source_type, visibility, status, reason,
                        before_json, after_json
                 FROM action_events
                 WHERE id > ?1
                 ORDER BY id ASC
                 LIMIT ?2",
            )?;
            for row in stmt.query_map(params![aid, limit as i64], Self::row_to_action)?.flatten() {
                out.push(row);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, timestamp, action_type, summary, target_layer, target_path, category,
                        record_id, client_name, source_type, visibility, status, reason,
                        before_json, after_json
                 FROM action_events
                 ORDER BY id DESC
                 LIMIT ?1",
            )?;
            for row in stmt.query_map(params![limit as i64], Self::row_to_action)?.flatten() {
                out.push(row);
            }
        }
        Ok(out)
    }

    fn row_to_action(r: &rusqlite::Row<'_>) -> rusqlite::Result<ActionEvent> {
        let b_str: Option<String> = r.get(13)?;
        let a_str: Option<String> = r.get(14)?;
        Ok(ActionEvent {
            id: r.get(0)?,
            timestamp: r.get(1)?,
            action_type: r.get(2)?,
            summary: r.get(3)?,
            target_layer: r.get(4)?,
            target_path: r.get(5)?,
            category: r.get(6)?,
            record_id: r.get(7)?,
            client_name: r.get(8)?,
            source_type: r.get(9)?,
            visibility: r.get(10)?,
            status: r.get(11)?,
            reason: r.get(12)?,
            before_json: b_str.and_then(|s| serde_json::from_str(&s).ok()),
            after_json: a_str.and_then(|s| serde_json::from_str(&s).ok()),
        })
    }

    pub fn owner_context(&self) -> ClientContext {
        ClientContext {
            id: "cli_owner_local".to_string(),
            name: "owner-local".to_string(),
            role: "owner".to_string(),
            allowed_categories: vec!["*".to_string()],
            denied_categories: vec![],
            can_read: true,
            can_write: true,
            can_auto_approve_explicit: true,
            can_delete: true,
            can_read_archive: true,
            can_write_archive: true,
            session_id: None,
            session_private: false,
        }
    }

    pub fn authenticate_token(
        &self,
        raw_token: &str,
        session_id: Option<String>,
        session_private: bool,
    ) -> Result<Option<ClientContext>> {
        let hash = hash_token(raw_token.trim());
        let conn = self.db.lock();
        let row = conn
            .query_row(
                "SELECT id, name, role, allowed_categories, denied_categories,
                        can_read, can_write, can_auto_approve_explicit, can_delete,
                        can_read_archive, can_write_archive
                 FROM clients
                 WHERE token_hash = ?1 AND revoked_at IS NULL",
                params![hash],
                |r| {
                    let allowed_s: String = r.get(3)?;
                    let denied_s: String = r.get(4)?;
                    Ok(ClientContext {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        role: r.get(2)?,
                        allowed_categories: serde_json::from_str(&allowed_s).unwrap_or_default(),
                        denied_categories: serde_json::from_str(&denied_s).unwrap_or_default(),
                        can_read: r.get::<_, i64>(5)? != 0,
                        can_write: r.get::<_, i64>(6)? != 0,
                        can_auto_approve_explicit: r.get::<_, i64>(7)? != 0,
                        can_delete: r.get::<_, i64>(8)? != 0,
                        can_read_archive: r.get::<_, i64>(9)? != 0,
                        can_write_archive: r.get::<_, i64>(10)? != 0,
                        session_id: session_id.clone(),
                        session_private,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn lookup_client_by_name(
        &self,
        name: &str,
        session_private: bool,
    ) -> Result<Option<ClientContext>> {
        let conn = self.db.lock();
        let row = conn
            .query_row(
                "SELECT id, name, role, allowed_categories, denied_categories,
                        can_read, can_write, can_auto_approve_explicit, can_delete,
                        can_read_archive, can_write_archive
                 FROM clients
                 WHERE name = ?1 AND revoked_at IS NULL",
                params![name],
                |r| {
                    let allowed_s: String = r.get(3)?;
                    let denied_s: String = r.get(4)?;
                    Ok(ClientContext {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        role: r.get(2)?,
                        allowed_categories: serde_json::from_str(&allowed_s).unwrap_or_default(),
                        denied_categories: serde_json::from_str(&denied_s).unwrap_or_default(),
                        can_read: r.get::<_, i64>(5)? != 0,
                        can_write: r.get::<_, i64>(6)? != 0,
                        can_auto_approve_explicit: r.get::<_, i64>(7)? != 0,
                        can_delete: r.get::<_, i64>(8)? != 0,
                        can_read_archive: r.get::<_, i64>(9)? != 0,
                        can_write_archive: r.get::<_, i64>(10)? != 0,
                        session_id: None,
                        session_private,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn create_client(&self, req: CreateClientRequest) -> Result<(ClientSummary, String)> {
        let token = generate_token();
        let hash = hash_token(&token);
        let id = new_id("cli");
        let now = Utc::now().to_rfc3339();
        let allowed_json = serde_json::to_string(&req.allowed_categories)?;
        let denied_json = serde_json::to_string(&req.denied_categories)?;

        {
            let conn = self.db.lock();
            conn.execute(
                "INSERT INTO clients (
                    id, name, token_hash, role, allowed_categories, denied_categories,
                    can_read, can_write, can_auto_approve_explicit, can_delete,
                    can_read_archive, can_write_archive, created_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
                params![
                    id,
                    req.name,
                    hash,
                    req.role,
                    allowed_json,
                    denied_json,
                    req.can_read as i64,
                    req.can_write as i64,
                    req.can_auto_approve_explicit as i64,
                    req.can_delete as i64,
                    req.can_read_archive as i64,
                    req.can_write_archive as i64,
                    now
                ],
            )?;
        }

        let summary = ClientSummary {
            id,
            name: req.name,
            role: req.role,
            allowed_categories: req.allowed_categories,
            denied_categories: req.denied_categories,
            can_read: req.can_read,
            can_write: req.can_write,
            can_auto_approve_explicit: req.can_auto_approve_explicit,
            can_delete: req.can_delete,
            can_read_archive: req.can_read_archive,
            can_write_archive: req.can_write_archive,
            created_at: now,
            revoked_at: None,
        };
        Ok((summary, token))
    }

    pub fn list_clients(&self) -> Result<Vec<ClientSummary>> {
        let conn = self.db.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, role, allowed_categories, denied_categories,
                    can_read, can_write, can_auto_approve_explicit, can_delete,
                    can_read_archive, can_write_archive, created_at, revoked_at
             FROM clients ORDER BY created_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let allowed_s: String = r.get(3)?;
                let denied_s: String = r.get(4)?;
                Ok(ClientSummary {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    role: r.get(2)?,
                    allowed_categories: serde_json::from_str(&allowed_s).unwrap_or_default(),
                    denied_categories: serde_json::from_str(&denied_s).unwrap_or_default(),
                    can_read: r.get::<_, i64>(5)? != 0,
                    can_write: r.get::<_, i64>(6)? != 0,
                    can_auto_approve_explicit: r.get::<_, i64>(7)? != 0,
                    can_delete: r.get::<_, i64>(8)? != 0,
                    can_read_archive: r.get::<_, i64>(9)? != 0,
                    can_write_archive: r.get::<_, i64>(10)? != 0,
                    created_at: r.get(11)?,
                    revoked_at: r.get(12)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    }

    pub fn revoke_client(&self, id_or_name: &str) -> Result<bool> {
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock();
        let changed = conn.execute(
            "UPDATE clients SET revoked_at = ?1 WHERE (id = ?2 OR name = ?2) AND revoked_at IS NULL",
            params![now, id_or_name],
        )?;
        Ok(changed > 0)
    }

    pub fn is_global_privacy_mode(&self) -> bool {
        let conn = self.db.lock();
        conn.query_row(
            "SELECT value FROM system_state WHERE key = 'privacy_mode'",
            [],
            |r| r.get::<_, String>(0),
        )
        .map(|v| v == "true")
        .unwrap_or(false)
    }

    pub fn set_global_privacy_mode(&self, enabled: bool) -> Result<()> {
        let now = Utc::now().to_rfc3339();
        {
            let conn = self.db.lock();
            conn.execute(
                "INSERT INTO system_state (key, value, updated_at) VALUES ('privacy_mode', ?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                params![if enabled { "true" } else { "false" }, now],
            )?;
        }
        self.maybe_sync_mirror();
        Ok(())
    }

    fn effective_privacy(&self, ctx: &ClientContext) -> bool {
        ctx.session_private || self.is_global_privacy_mode()
    }

    fn log_audit(&self, ctx: &ClientContext, operation: &str, status: &str, detail: &str) {
        if self.effective_privacy(ctx) {
            // Section 14: Do not retain sensitive content in diagnostic logs in private mode.
            return;
        }
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock();
        let _ = conn.execute(
            "INSERT INTO audit_log (timestamp, client_name, operation, status, detail)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![now, ctx.name, operation, status, detail],
        );
    }

    pub fn maybe_sync_mirror(&self) {
        if self.cfg.mirror.auto_sync {
            let _ = mirror::sync_markdown_mirror(&self.cfg, &self.db);
        }
    }

    pub fn sync_mirror(&self) -> Result<()> {
        mirror::sync_markdown_mirror(&self.cfg, &self.db)
    }

    // =========================================================================
    // 1. memory_status
    // =========================================================================
    pub fn memory_status(&self, ctx: &ClientContext) -> ProtocolResponse<Value> {
        let global_privacy = self.is_global_privacy_mode();
        let effective_privacy = self.effective_privacy(ctx);
        let (active_memories, pending_approvals, project_count, archive_conversations) = {
            let conn = self.db.lock();
            let a: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM memories WHERE status = 'active'",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let p: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM memories WHERE status = 'pending_approval'",
                    [],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let pr: i64 = conn
                .query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))
                .unwrap_or(0);
            let ac: i64 = conn
                .query_row("SELECT COUNT(*) FROM conversations", [], |r| r.get(0))
                .unwrap_or(0);
            (a, p, pr, ac)
        };

        let payload = json!({
            "service": "mnemosyne",
            "protocol_version": PROTOCOL_VERSION,
            "owner": self.cfg.owner,
            "languages": ["tr", "en"],
            "privacy_mode": effective_privacy,
            "global_privacy_mode": global_privacy,
            "session_privacy_mode": ctx.session_private,
            "client": {
                "name": ctx.name,
                "role": ctx.role,
                "allowed_categories": ctx.allowed_categories,
                "denied_categories": ctx.denied_categories,
                "can_read": ctx.can_read,
                "can_write": ctx.can_write && !effective_privacy,
                "can_delete": ctx.can_delete && !effective_privacy,
                "can_read_archive": ctx.can_read_archive,
                "can_write_archive": ctx.can_write_archive && !effective_privacy
            },
            "budgets": self.cfg.budgets,
            "counts": {
                "active_memories": active_memories,
                "pending_approvals": pending_approvals,
                "projects": project_count,
                "archive_conversations": archive_conversations
            },
            "supported_operations": [
                "memory_status",
                "memory_get_core",
                "memory_get_working",
                "memory_update_working",
                "memory_list_categories",
                "memory_search",
                "memory_get",
                "memory_search_archive",
                "memory_archive_ingest",
                "memory_save",
                "memory_update",
                "memory_relate",
                "memory_list_projects",
                "memory_get_project",
                "memory_upsert_project",
                "memory_forget_request"
            ]
        });
        let est = estimate_tokens(&payload.to_string());
        ProtocolResponse::ok(payload, est, false)
    }

    // =========================================================================
    // 2. memory_get_core
    // =========================================================================
    pub fn memory_get_core(
        &self,
        ctx: &ClientContext,
        max_tokens: Option<usize>,
    ) -> ProtocolResponse<Value> {
        if !ctx.can_read {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks read permission.",
            );
        }
        let budget = max_tokens.unwrap_or(self.cfg.budgets.core_default).max(50);

        let (entries, projects) = {
            let conn = self.db.lock();
            let mut stmt = conn
                .prepare("SELECT key, value, category, visibility FROM core_profile ORDER BY key")
                .unwrap();
            let entries: Vec<(String, String, String, String)> = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .unwrap()
                .filter_map(|r| r.ok())
                .collect();

            let mut pstmt = conn
                .prepare("SELECT slug, name, objective, current_status, category, visibility FROM projects ORDER BY updated_at DESC")
                .unwrap();
            let projects: Vec<(String, String, String, String, String, String)> = pstmt
                .query_map([], |r| {
                    Ok((
                        r.get(0)?,
                        r.get(1)?,
                        r.get(2)?,
                        r.get(3)?,
                        r.get(4)?,
                        r.get(5)?,
                    ))
                })
                .unwrap()
                .filter_map(|r| r.ok())
                .collect();
            (entries, projects)
        };

        let mut profile_map = serde_json::Map::new();
        let mut used_tokens = 20usize;
        let mut has_more = false;

        for (k, v, cat, vis) in entries {
            if !ctx.can_access_category(&cat, &vis) {
                continue;
            }
            let cost = estimate_tokens(&k) + estimate_tokens(&v) + 4;
            if used_tokens + cost > budget {
                has_more = true;
                break;
            }
            profile_map.insert(k, Value::String(v));
            used_tokens += cost;
        }

        // Projeleri yaşam döngüsü önceliğine göre sırala: [ACTIVE] -> [STABLE / LIVE] -> diğerleri.
        // core_profile'daki active_projects haritasında yalnızca aktif/canlı projeler kısa özetle döner.
        let mut projects = projects;
        projects.sort_by_key(|(_, _, _, status, _, _)| {
            let s = status.trim();
            if s.starts_with("[ACTIVE]") {
                0u8
            } else if s.starts_with("[STABLE") {
                1u8
            } else if s.starts_with("[PARKED") {
                3u8
            } else {
                2u8
            }
        });

        let mut active_projects = Vec::new();
        for (slug, name, objective, status, cat, vis) in projects {
            if !ctx.can_access_category(&cat, &vis) {
                continue;
            }
            // Park edilmiş projeleri core active_projects haritasına doldurma (memory_list_projects tümünü döner).
            if status.trim().starts_with("[PARKED") {
                continue;
            }
            let raw_summary = if !status.is_empty() { &status } else { &objective };
            let summary: String = if raw_summary.chars().count() > 110 {
                format!("{}...", raw_summary.chars().take(107).collect::<String>())
            } else {
                raw_summary.to_string()
            };
            let snippet = format!("{name} ({slug}): {summary}");
            let cost = estimate_tokens(&snippet) + 4;
            if used_tokens + cost > budget {
                has_more = true;
                break;
            }
            active_projects.push(json!({
                "slug": slug,
                "name": name,
                "summary": summary
            }));
            used_tokens += cost;
        }

        let result = json!({
            "owner": self.cfg.owner,
            "profile": profile_map,
            "active_projects": active_projects,
            "privacy_mode": self.effective_privacy(ctx)
        });
        ProtocolResponse::ok(result, used_tokens, has_more)
    }

    // =========================================================================
    // 2b. memory_list_projects
    // =========================================================================
    pub fn memory_list_projects(
        &self,
        ctx: &ClientContext,
        status_filter: Option<String>,
        max_tokens: Option<usize>,
    ) -> ProtocolResponse<Value> {
        if !ctx.can_read {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks read permission.",
            );
        }
        let budget = max_tokens
            .unwrap_or(self.cfg.budgets.complex_retrieval)
            .max(100);
        let filter_norm = status_filter
            .unwrap_or_else(|| "all".to_string())
            .trim()
            .to_lowercase();

        let all = match self.list_projects() {
            Ok(p) => p,
            Err(e) => {
                return ProtocolResponse::with_status(
                    OpStatus::Error,
                    format!("Failed to list projects: {e}"),
                );
            }
        };

        let mut filtered: Vec<ProjectRecord> = all
            .into_iter()
            .filter(|p| ctx.can_access_category(&p.category, &p.visibility))
            .filter(|p| {
                let s = p.current_status.trim().to_lowercase();
                match filter_norm.as_str() {
                    "" | "all" => true,
                    "active" => s.starts_with("[active]"),
                    "stable" | "live" => s.starts_with("[stable"),
                    "paused" | "parked" => s.starts_with("[paused") || s.starts_with("[parked"),
                    "archived" => s.starts_with("[archived"),
                    other => s.contains(other),
                }
            })
            .collect();

        filtered.sort_by_key(|p| {
            let s = p.current_status.trim();
            if s.starts_with("[ACTIVE]") {
                0u8
            } else if s.starts_with("[STABLE") {
                1u8
            } else if s.starts_with("[PAUSED") || s.starts_with("[PARKED") {
                2u8
            } else if s.starts_with("[ARCHIVED") {
                3u8
            } else {
                4u8
            }
        });

        let total = filtered.len();
        let mut items = Vec::new();
        let mut used_tokens = 24usize;
        let mut has_more = false;

        for p in filtered {
            let raw = if !p.current_status.is_empty() {
                &p.current_status
            } else {
                &p.objective
            };
            let summary: String = if raw.chars().count() > 160 {
                format!("{}...", raw.chars().take(157).collect::<String>())
            } else {
                raw.to_string()
            };
            let cost = estimate_tokens(&p.name)
                + estimate_tokens(&p.slug)
                + estimate_tokens(&summary)
                + 8;
            if used_tokens + cost > budget {
                has_more = true;
                break;
            }
            items.push(json!({
                "slug": p.slug,
                "name": p.name,
                "summary": summary,
                "visibility": p.visibility,
                "handoff_path": p.handoff_path,
                "updated_at": p.updated_at
            }));
            used_tokens += cost;
        }

        ProtocolResponse::ok(
            json!({
                "total": total,
                "filter": filter_norm,
                "projects": items
            }),
            used_tokens,
            has_more,
        )
    }

    // =========================================================================
    // 3. memory_list_categories
    // =========================================================================
    pub fn memory_list_categories(
        &self,
        ctx: &ClientContext,
        parent: Option<String>,
        limit: usize,
    ) -> ProtocolResponse<Vec<CategoryInfo>> {
        if !ctx.can_read {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks read permission.",
            );
        }
        let lim = limit.clamp(1, 50);
        let conn = self.db.lock();
        let rows: Vec<CategoryInfo> = match parent.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(par) => {
                let mut stmt = conn
                    .prepare(
                        "SELECT c.name, c.parent, c.description, c.sensitivity,
                                (SELECT COUNT(*) FROM memories m WHERE (m.category = c.name OR m.category LIKE c.name || '.%') AND m.status = 'active')
                         FROM categories c
                         WHERE c.parent = ?1 OR c.name LIKE ?2
                         ORDER BY c.name",
                    )
                    .unwrap();
                stmt.query_map(params![par, format!("{par}.%")], |r| {
                    Ok(CategoryInfo {
                        name: r.get(0)?,
                        parent: r.get(1)?,
                        description: r.get(2)?,
                        sensitivity: r.get(3)?,
                        record_count: r.get(4)?,
                    })
                })
                .unwrap()
                .filter_map(|r| r.ok())
                .collect()
            }
            None => {
                let mut stmt = conn
                    .prepare(
                        "SELECT c.name, c.parent, c.description, c.sensitivity,
                                (SELECT COUNT(*) FROM memories m WHERE (m.category = c.name OR m.category LIKE c.name || '.%') AND m.status = 'active')
                         FROM categories c
                         WHERE c.parent IS NULL
                         ORDER BY c.name",
                    )
                    .unwrap();
                stmt.query_map([], |r| {
                    Ok(CategoryInfo {
                        name: r.get(0)?,
                        parent: r.get(1)?,
                        description: r.get(2)?,
                        sensitivity: r.get(3)?,
                        record_count: r.get(4)?,
                    })
                })
                .unwrap()
                .filter_map(|r| r.ok())
                .collect()
            }
        };

        let authorized: Vec<CategoryInfo> = rows
            .into_iter()
            .filter(|c| ctx.can_access_category(&c.name, &c.sensitivity))
            .collect();
        let has_more = authorized.len() > lim;
        let out: Vec<CategoryInfo> = authorized.into_iter().take(lim).collect();
        let est = estimate_tokens(&serde_json::to_string(&out).unwrap_or_default());
        if out.is_empty() {
            ProtocolResponse {
                status: OpStatus::Empty,
                message: Some("No matching accessible categories.".to_string()),
                results: Some(out),
                estimated_tokens: 0,
                has_more: false,
                data_notice: None,
            }
        } else {
            ProtocolResponse::ok(out, est, has_more)
        }
    }

    // =========================================================================
    // 4. memory_search (Hybrid FTS5 + Local Multilingual Vector RRF)
    // =========================================================================
    pub async fn memory_search(
        &self,
        ctx: &ClientContext,
        params: SearchParams,
    ) -> ProtocolResponse<Vec<MemoryRecord>> {
        self.memory_search_opts(ctx, params, true).await
    }

    pub async fn memory_search_opts(
        &self,
        ctx: &ClientContext,
        params: SearchParams,
        record_hits: bool,
    ) -> ProtocolResponse<Vec<MemoryRecord>> {
        if !ctx.can_read {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks read permission.",
            );
        }

        let budget = params
            .max_tokens
            .unwrap_or(self.cfg.budgets.ordinary_retrieval)
            .min(self.cfg.budgets.historical_max);
        let limit = params.limit.clamp(1, 25);

        // Best-effort query embedding (local Ollama)
        let query_vec = self.embedder.embed(&params.query).await;
        let fts_query = build_fts_query(&params.query);
        let folded_query = fold_tr_en(&params.query);

        let ranked_ids: Vec<(String, f64)> = {
            let conn = self.db.lock();
            let mut rrf_scores: HashMap<String, f64> = HashMap::new();

            // 1. FTS5 search
            if let Some(ref fq) = fts_query {
                if let Ok(mut stmt) = conn.prepare(
                    "SELECT memory_id, bm25(memories_fts) as score
                     FROM memories_fts
                     WHERE memories_fts MATCH ?1
                     ORDER BY score
                     LIMIT 60",
                ) {
                    if let Ok(rows) = stmt.query_map(params![fq], |r| {
                        Ok(r.get::<_, String>(0)?)
                    }) {
                        for (rank, id) in rows.filter_map(|r| r.ok()).enumerate() {
                            *rrf_scores.entry(id).or_insert(0.0) += 1.0 / (60.0 + (rank as f64) + 1.0);
                        }
                    }
                }
            }

            // 2. Vector similarity search (if Ollama embedding is available)
            // bge-m3 ölçümü: alakasız sorgular <= 0.41; global eşik 0.45,
            // açık kategori filtresi verildiğinde çapraz-dil tek kelime eşleşmeleri için 0.42.
            let vec_threshold: f32 = if params.categories.is_empty() { 0.45 } else { 0.42 };
            if let Some(ref qv) = query_vec {
                let status_sql = if params.include_historical {
                    "SELECT me.memory_id, me.vector
                     FROM memory_embeddings me
                     JOIN memories m ON m.id = me.memory_id
                     WHERE m.status IN ('active', 'superseded')"
                } else {
                    "SELECT me.memory_id, me.vector
                     FROM memory_embeddings me
                     JOIN memories m ON m.id = me.memory_id
                     WHERE m.status = 'active'"
                };
                if let Ok(mut stmt) = conn.prepare(status_sql) {
                    let mut scored: Vec<(String, f32)> = stmt
                        .query_map([], |r| {
                            Ok((r.get::<_, String>(0)?, r.get::<_, Vec<u8>>(1)?))
                        })
                        .ok()
                        .into_iter()
                        .flatten()
                        .filter_map(|r| r.ok())
                        .map(|(id, blob)| {
                            let vec = decode_vector(&blob);
                            (id, cosine_similarity(qv, &vec))
                        })
                        .filter(|(_, sim)| *sim >= vec_threshold)
                        .collect();
                    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
                    for (rank, (id, sim)) in scored.into_iter().take(60).enumerate() {
                        // Yüksek benzerlikli vektör eşleşmelerine ağırlık ver (tek kelimelik FTS gürültüsüne ezilmesin).
                        let boost = 1.0 + ((sim as f64) - (vec_threshold as f64)).max(0.0) * 3.0;
                        *rrf_scores.entry(id).or_insert(0.0) += boost / (60.0 + (rank as f64) + 1.0);
                    }
                }
            }

            // 3. Fallback substring match on folded content/category if FTS + vector yielded nothing
            if rrf_scores.is_empty() && !folded_query.trim().is_empty() {
                let like_pat = format!("%{}%", folded_query.trim());
                let fallback_sql = if params.include_historical {
                    "SELECT id FROM memories
                     WHERE status IN ('active', 'superseded') AND (content_folded LIKE ?1 OR LOWER(category) LIKE ?1)
                     ORDER BY importance DESC, updated_at DESC
                     LIMIT 30"
                } else {
                    "SELECT id FROM memories
                     WHERE status = 'active' AND (content_folded LIKE ?1 OR LOWER(category) LIKE ?1)
                     ORDER BY importance DESC, updated_at DESC
                     LIMIT 30"
                };
                if let Ok(mut stmt) = conn.prepare(fallback_sql) {
                    if let Ok(rows) = stmt.query_map(params![like_pat], |r| r.get::<_, String>(0)) {
                        for (rank, id) in rows.filter_map(|r| r.ok()).enumerate() {
                            *rrf_scores.entry(id).or_insert(0.0) += 0.5 / (60.0 + (rank as f64) + 1.0);
                        }
                    }
                }
            }

            // 4. Historical search: include superseded records and prior memory_versions snapshots
            if params.include_historical && !folded_query.trim().is_empty() {
                let terms: Vec<String> = folded_query
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|t| t.len() >= 2)
                    .map(String::from)
                    .take(8)
                    .collect();
                if !terms.is_empty() {
                    if let Ok(mut stmt) = conn.prepare(
                        "SELECT id, content_folded, category FROM memories WHERE status = 'superseded'",
                    ) {
                        if let Ok(rows) = stmt.query_map([], |r| {
                            Ok((
                                r.get::<_, String>(0)?,
                                r.get::<_, String>(1)?,
                                r.get::<_, String>(2)?,
                            ))
                        }) {
                            for (id, cf, cat) in rows.filter_map(|r| r.ok()) {
                                let hay = format!("{} {}", cf, cat.to_lowercase());
                                if terms.iter().any(|t| hay.contains(t.as_str())) {
                                    *rrf_scores.entry(id).or_insert(0.0) += 0.4 / 61.0;
                                }
                            }
                        }
                    }
                }
            }

            let mut list: Vec<(String, f64)> = rrf_scores.into_iter().collect();
            list.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
            list
        };

        // Load full records, apply ACL, category filter, temporal validity, and token budget
        let candidates: Vec<MemoryRecord> = {
            let conn = self.db.lock();
            let mut out = Vec::new();
            let mut seen_keys: std::collections::HashSet<(String, i64)> =
                std::collections::HashSet::new();

            for (id, _score) in ranked_ids {
                if let Ok(Some(rec)) = Self::fetch_memory_by_id(&conn, &id) {
                    let status_ok = if params.include_historical {
                        rec.status == "active" || rec.status == "superseded"
                    } else {
                        rec.status == "active"
                    };
                    if !status_ok {
                        continue;
                    }
                    if !params.include_historical && rec.valid_until.is_some() {
                        continue;
                    }
                    if !ctx.can_access_category(&rec.category, &rec.visibility) {
                        continue;
                    }
                    if !params.categories.is_empty()
                        && !params
                            .categories
                            .iter()
                            .any(|c| crate::domain::category_matches(&rec.category, c))
                    {
                        continue;
                    }
                    if let Some(ref df) = params.date_from {
                        if rec.valid_from.as_str() < df.as_str() {
                            continue;
                        }
                    }
                    if let Some(ref dt) = params.date_to {
                        if rec.valid_from.as_str() > dt.as_str() {
                            continue;
                        }
                    }
                    seen_keys.insert((rec.id.clone(), rec.version));
                    out.push(rec);
                }
            }

            // Also include matching prior versions from memory_versions when include_historical=true
            if params.include_historical && !folded_query.trim().is_empty() {
                let terms: Vec<String> = folded_query
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|t| t.len() >= 2)
                    .map(String::from)
                    .take(8)
                    .collect();
                if !terms.is_empty() {
                    if let Ok(mut stmt) = conn.prepare(
                        "SELECT mv.memory_id, mv.version, mv.content, mv.source_app, mv.valid_from, mv.valid_until, mv.created_at,
                                m.category, m.memory_type, m.confidence, m.source_type, m.source_session, m.importance, m.visibility, m.created_at
                         FROM memory_versions mv
                         JOIN memories m ON m.id = mv.memory_id
                         WHERE mv.version < m.version
                         ORDER BY mv.created_at DESC
                         LIMIT 100",
                    ) {
                        if let Ok(rows) = stmt.query_map([], |r| {
                            Ok(MemoryRecord {
                                id: r.get(0)?,
                                version: r.get(1)?,
                                content: r.get(2)?,
                                source_app: r.get(3)?,
                                valid_from: r.get(4)?,
                                valid_until: r.get(5)?,
                                updated_at: r.get(6)?,
                                category: r.get(7)?,
                                memory_type: r.get(8)?,
                                confidence: r.get(9)?,
                                source_type: r.get(10)?,
                                source_session: r.get(11)?,
                                importance: r.get(12)?,
                                visibility: r.get(13)?,
                                created_at: r.get(14)?,
                                status: "historical_version".to_string(),
                            })
                        }) {
                            for hist in rows.filter_map(|r| r.ok()) {
                                if seen_keys.contains(&(hist.id.clone(), hist.version)) {
                                    continue;
                                }
                                if !ctx.can_access_category(&hist.category, &hist.visibility) {
                                    continue;
                                }
                                if !params.categories.is_empty()
                                    && !params
                                        .categories
                                        .iter()
                                        .any(|c| crate::domain::category_matches(&hist.category, c))
                                {
                                    continue;
                                }
                                if let Some(ref df) = params.date_from {
                                    if hist.valid_from.as_str() < df.as_str() {
                                        continue;
                                    }
                                }
                                if let Some(ref dt) = params.date_to {
                                    if hist.valid_from.as_str() > dt.as_str() {
                                        continue;
                                    }
                                }
                                let hay = format!(
                                    "{} {}",
                                    fold_tr_en(&hist.content),
                                    hist.category.to_lowercase()
                                );
                                if terms.iter().any(|t| hay.contains(t.as_str())) {
                                    seen_keys.insert((hist.id.clone(), hist.version));
                                    out.push(hist);
                                }
                            }
                        }
                    }
                }
            }
            out
        };

        let mut results = Vec::new();
        let mut used_tokens = 0usize;
        let mut has_more = false;

        for mut rec in candidates {
            if results.len() >= limit {
                has_more = true;
                break;
            }
            let overhead = estimate_tokens(&rec.category) + 16;
            let cost = estimate_tokens(&rec.content) + overhead;
            if !results.is_empty() && used_tokens + cost > budget {
                has_more = true;
                break;
            }
            if results.is_empty() && cost > budget {
                if budget <= overhead + 1 {
                    return ProtocolResponse {
                        status: OpStatus::BudgetExceeded,
                        message: Some(format!(
                            "Requested max_tokens ({budget}) is too small to fit a matching record (minimum ~{} tokens).",
                            overhead + 4
                        )),
                        results: Some(Vec::new()),
                        estimated_tokens: 0,
                        has_more: true,
                        data_notice: None,
                    };
                }
                let avail_tokens = budget.saturating_sub(overhead);
                let max_chars = ((avail_tokens as f64) * 3.0).floor() as usize;
                if rec.content.chars().count() > max_chars {
                    if max_chars >= 4 {
                        let clipped: String = rec
                            .content
                            .chars()
                            .take(max_chars.saturating_sub(3))
                            .collect();
                        rec.content = format!("{clipped}...");
                    } else {
                        rec.content = "...".to_string();
                    }
                }
                has_more = true;
                used_tokens += estimate_tokens(&rec.content) + overhead;
                results.push(rec);
                break;
            }
            used_tokens += cost;
            results.push(rec);
        }

        if results.is_empty() {
            ProtocolResponse {
                status: OpStatus::Empty,
                message: Some(
                    "No matching records found. Empty results do not prove the user never provided this information."
                        .to_string(),
                ),
                results: Some(results),
                estimated_tokens: 0,
                has_more: false,
                data_notice: None,
            }
        } else {
            if record_hits && !self.effective_privacy(ctx) {
                let mut seen: HashSet<&str> = HashSet::new();
                let active_ids: Vec<&str> = results
                    .iter()
                    .filter(|r| r.status == "active" && seen.insert(r.id.as_str()))
                    .map(|r| r.id.as_str())
                    .collect();
                if !active_ids.is_empty() {
                    self.record_memory_hits(&active_ids, &ctx.name);
                }
            }
            ProtocolResponse::ok(results, used_tokens, has_more)
        }
    }

    // =========================================================================
    // 5. memory_get
    // =========================================================================
    pub fn memory_get(&self, ctx: &ClientContext, id: &str) -> ProtocolResponse<MemoryRecord> {
        self.memory_get_opts(ctx, id, true)
    }

    pub fn memory_get_opts(
        &self,
        ctx: &ClientContext,
        id: &str,
        record_hits: bool,
    ) -> ProtocolResponse<MemoryRecord> {
        if !ctx.can_read {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks read permission.",
            );
        }
        let privacy_active = self.effective_privacy(ctx);
        let conn = self.db.lock();
        match Self::fetch_memory_by_id(&conn, id) {
            Ok(Some(rec)) => {
                if !ctx.can_access_category(&rec.category, &rec.visibility) {
                    return ProtocolResponse::with_status(
                        OpStatus::PermissionDenied,
                        "Access to this memory category/visibility is restricted.",
                    );
                }
                if record_hits && rec.status == "active" && !privacy_active {
                    Self::record_memory_hits_on_conn(&conn, &[rec.id.as_str()], &ctx.name);
                }
                let est = estimate_tokens(&rec.content) + 20;
                ProtocolResponse::ok(rec, est, false)
            }
            Ok(None) => ProtocolResponse::with_status(OpStatus::Empty, "Memory record not found."),
            Err(e) => ProtocolResponse::with_status(OpStatus::Error, e.to_string()),
        }
    }

    // =========================================================================
    // 6. memory_search_archive
    // =========================================================================
    pub fn memory_search_archive(
        &self,
        ctx: &ClientContext,
        params: ArchiveSearchParams,
    ) -> ProtocolResponse<Vec<ArchiveHit>> {
        if !ctx.can_read || !ctx.can_read_archive {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks archive read permission.",
            );
        }

        let limit = params.limit.clamp(1, 20);
        let budget = params
            .max_tokens
            .unwrap_or(600)
            .min(self.cfg.budgets.historical_max);
        let fts_query = match build_fts_query(&params.query) {
            Some(q) => q,
            None => {
                return ProtocolResponse::with_status(OpStatus::Empty, "Query too short.");
            }
        };

        let hits: Vec<ArchiveHit> = {
            let conn = self.db.lock();
            let mut stmt = match conn.prepare(
                "SELECT cm.id, cm.conversation_id, c.title, c.source_app, cm.role, cm.content, cm.timestamp, c.visibility
                 FROM archive_fts af
                 JOIN conversation_messages cm ON cm.id = af.message_id
                 JOIN conversations c ON c.id = cm.conversation_id
                 WHERE archive_fts MATCH ?1
                 ORDER BY bm25(archive_fts)
                 LIMIT 60",
            ) {
                Ok(s) => s,
                Err(e) => return ProtocolResponse::with_status(OpStatus::Error, e.to_string()),
            };

            stmt.query_map(params![fts_query], |r| {
                Ok((
                    ArchiveHit {
                        message_id: r.get(0)?,
                        conversation_id: r.get(1)?,
                        title: r.get(2)?,
                        source_app: r.get(3)?,
                        role: r.get(4)?,
                        content: r.get(5)?,
                        timestamp: r.get(6)?,
                    },
                    r.get::<_, String>(7)?,
                ))
            })
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|r| r.ok())
            .filter(|(hit, vis)| {
                if vis == "private" && !ctx.is_owner() {
                    return false;
                }
                if let Some(ref app) = params.source_app {
                    if !hit.source_app.eq_ignore_ascii_case(app) {
                        return false;
                    }
                }
                if let Some(ref df) = params.date_from {
                    if hit.timestamp.as_str() < df.as_str() {
                        return false;
                    }
                }
                if let Some(ref dt) = params.date_to {
                    if hit.timestamp.as_str() > dt.as_str() {
                        return false;
                    }
                }
                true
            })
            .map(|(h, _)| h)
            .collect()
        };

        let mut out = Vec::new();
        let mut used = 0usize;
        let mut has_more = false;
        for mut hit in hits {
            if out.len() >= limit {
                has_more = true;
                break;
            }
            let overhead = 20usize;
            let cost = estimate_tokens(&hit.content) + overhead;
            if !out.is_empty() && used + cost > budget {
                has_more = true;
                break;
            }
            if out.is_empty() && cost > budget {
                if budget <= overhead + 1 {
                    return ProtocolResponse {
                        status: OpStatus::BudgetExceeded,
                        message: Some(format!(
                            "Requested max_tokens ({budget}) is too small to fit a matching archive passage (minimum ~{} tokens).",
                            overhead + 4
                        )),
                        results: Some(Vec::new()),
                        estimated_tokens: 0,
                        has_more: true,
                        data_notice: None,
                    };
                }
                let avail_tokens = budget.saturating_sub(overhead);
                let max_chars = ((avail_tokens as f64) * 3.0).floor() as usize;
                if hit.content.chars().count() > max_chars {
                    if max_chars >= 4 {
                        let clipped: String = hit
                            .content
                            .chars()
                            .take(max_chars.saturating_sub(3))
                            .collect();
                        hit.content = format!("{clipped}...");
                    } else {
                        hit.content = "...".to_string();
                    }
                }
                has_more = true;
                used += estimate_tokens(&hit.content) + overhead;
                out.push(hit);
                break;
            }
            used += cost;
            out.push(hit);
        }

        if out.is_empty() {
            ProtocolResponse {
                status: OpStatus::Empty,
                message: Some("No matching archive passages found.".to_string()),
                results: Some(out),
                estimated_tokens: 0,
                has_more: false,
                data_notice: None,
            }
        } else {
            ProtocolResponse::ok(out, used, has_more)
        }
    }

    // =========================================================================
    // 7. memory_save
    // =========================================================================
    pub async fn memory_save(
        &self,
        ctx: &ClientContext,
        params: SaveParams,
    ) -> ProtocolResponse<MemoryRecord> {
        if self.effective_privacy(ctx) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Privacy mode is active: persistent memory creation is disabled.",
            );
        }
        if !ctx.can_write {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks write permission.",
            );
        }
        let category = params.category.trim().to_lowercase();
        let visibility = match params.visibility.trim().to_lowercase().as_str() {
            "private" => "private".to_string(),
            "restricted" => "restricted".to_string(),
            _ => "shared".to_string(),
        };
        if !ctx.can_access_category(&category, &visibility) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client is not permitted to write to this category or visibility.",
            );
        }
        let content = params.content.trim().to_string();
        if content.is_empty() {
            return ProtocolResponse::with_status(OpStatus::Error, "Content cannot be empty.");
        }
        if let Some(secret_kind) = detect_secret(&content) {
            self.log_audit(ctx, "memory_save", "blocked_secret", secret_kind);
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                format!(
                    "Rejected: content appears to contain a forbidden secret ({secret_kind}). Section 11 prohibits storing credentials in personal memory."
                ),
            );
        }

        let source_type = normalize_source_type(&params.source);
        let confidence = params
            .confidence
            .unwrap_or_else(|| default_confidence_for_source(&source_type))
            .clamp(0.0, 1.0);
        let importance = params.importance.clamp(1, 10);
        let folded = fold_tr_en(&content);
        let now = Utc::now().to_rfc3339();
        let valid_from = params
            .valid_from
            .unwrap_or_else(|| Utc::now().format("%Y-%m-%d").to_string());

        // Deduplication check (same category + identical folded content among active/pending)
        {
            let conn = self.db.lock();
            if let Ok(Some(existing_id)) = conn
                .query_row(
                    "SELECT id FROM memories
                     WHERE category = ?1 AND content_folded = ?2 AND status IN ('active', 'pending_approval')
                     LIMIT 1",
                    params![category, folded],
                    |r| r.get::<_, String>(0),
                )
                .optional()
            {
                if let Ok(Some(existing)) = Self::fetch_memory_by_id(&conn, &existing_id) {
                    let est = estimate_tokens(&existing.content) + 16;
                    return ProtocolResponse {
                        status: OpStatus::Ok,
                        message: Some("Duplicate avoided: matching memory already exists.".to_string()),
                        results: Some(existing),
                        estimated_tokens: est,
                        has_more: false,
                        data_notice: None,
                    };
                }
            }
        }

        // Governance policy:
        // - Owner writes or explicit_user_statement/user_confirmed from trusted clients auto-activate.
        // - assistant_inference, unverified_observation, or untrusted clients go to pending_approval.
        let auto_approve = ctx.is_owner()
            || (ctx.can_auto_approve_explicit
                && matches!(
                    source_type.as_str(),
                    "explicit_user_statement" | "user_confirmed" | "project_documentation"
                ));
        let status_str = if auto_approve {
            "active"
        } else {
            "pending_approval"
        };

        let id = new_id("mem");
        let rec = MemoryRecord {
            id: id.clone(),
            category: category.clone(),
            memory_type: params.memory_type.clone(),
            content: content.clone(),
            confidence,
            source_type: source_type.clone(),
            source_app: ctx.name.clone(),
            source_session: params.source_session.or_else(|| ctx.session_id.clone()),
            importance,
            visibility: visibility.clone(),
            status: status_str.to_string(),
            version: 1,
            valid_from: valid_from.clone(),
            valid_until: params.valid_until.clone(),
            created_at: now.clone(),
            updated_at: now.clone(),
        };

        {
            let conn = self.db.lock();
            let _ = Database::ensure_category(&conn, &category);
            if let Err(e) = conn.execute(
                "INSERT INTO memories (
                    id, category, memory_type, content, content_folded, confidence,
                    source_type, source_app, source_session, importance, visibility,
                    status, version, valid_from, valid_until, created_at, updated_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, 1, ?13, ?14, ?15, ?16)",
                params![
                    rec.id,
                    rec.category,
                    rec.memory_type,
                    rec.content,
                    folded,
                    rec.confidence,
                    rec.source_type,
                    rec.source_app,
                    rec.source_session,
                    rec.importance,
                    rec.visibility,
                    rec.status,
                    rec.valid_from,
                    rec.valid_until,
                    rec.created_at,
                    rec.updated_at
                ],
            ) {
                return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
            }

            let _ = conn.execute(
                "INSERT INTO memory_versions (memory_id, version, content, reason, source_app, valid_from, valid_until, created_at)
                 VALUES (?1, 1, ?2, 'initial', ?3, ?4, ?5, ?6)",
                params![rec.id, rec.content, rec.source_app, rec.valid_from, rec.valid_until, now],
            );

            if auto_approve {
                let _ = conn.execute(
                    "INSERT INTO memories_fts (memory_id, category, content, content_folded)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![rec.id, rec.category, rec.content, folded],
                );
            }
        }

        // Compute & store local embedding if active
        if auto_approve {
            if let Some(vec) = self.embedder.embed(&format!("{}: {}", rec.category, rec.content)).await {
                let blob = encode_vector(&vec);
                let conn = self.db.lock();
                let _ = conn.execute(
                    "INSERT OR REPLACE INTO memory_embeddings (memory_id, model, dims, vector, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![rec.id, self.embedder.model_name(), vec.len() as i64, blob, Utc::now().to_rfc3339()],
                );
            }
            self.maybe_sync_mirror();
        }

        self.log_audit(ctx, "memory_save", status_str, &rec.id);
        let cat_trail = rec.category.replace('.', " - ");
        let preview: String = rec.content.chars().take(90).collect();
        let action_kind = if auto_approve {
            "memory_added"
        } else {
            "memory_pending"
        };
        let action_prefix = if auto_approve {
            "added new memory entry"
        } else {
            "queued pending memory entry"
        };
        self.record_action(
            ctx,
            action_kind,
            format!("{action_prefix} - {cat_trail} - {} - {preview}", rec.memory_type),
            "Long-Term Memory",
            format!("memories → {} ({})", rec.category, rec.id),
            &rec.category,
            Some(rec.id.clone()),
            &rec.source_type,
            &rec.visibility,
            status_str,
            None,
            None,
            serde_json::to_value(&rec).ok(),
        );
        let est = estimate_tokens(&rec.content) + 20;
        if auto_approve {
            ProtocolResponse::ok(rec, est, false)
        } else {
            ProtocolResponse {
                status: OpStatus::PendingApproval,
                message: Some(
                    "Memory queued for owner review (pending_approval). Do not treat it as accepted yet."
                        .to_string(),
                ),
                results: Some(rec),
                estimated_tokens: est,
                has_more: false,
                data_notice: None,
            }
        }
    }

    // =========================================================================
    // 8. memory_update (Optimistic locking + version history)
    // =========================================================================
    pub async fn memory_update(
        &self,
        ctx: &ClientContext,
        params: UpdateParams,
    ) -> ProtocolResponse<MemoryRecord> {
        if self.effective_privacy(ctx) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Privacy mode is active: memory updates are disabled.",
            );
        }
        if !ctx.can_write {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks write permission.",
            );
        }
        if let Some(secret_kind) = detect_secret(&params.content) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                format!("Rejected: content appears to contain a forbidden secret ({secret_kind})."),
            );
        }
        if let Some(secret_kind) = detect_secret(&params.reason) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                format!("Rejected: update reason appears to contain a forbidden secret ({secret_kind})."),
            );
        }

        let new_content = params.content.trim().to_string();
        let folded = fold_tr_en(&new_content);
        let now = Utc::now().to_rfc3339();
        let today = Utc::now().format("%Y-%m-%d").to_string();
        let new_valid_from = params.valid_from.unwrap_or_else(|| today.clone());

        let (before_rec, updated_rec) = {
            let conn = self.db.lock();
            if let Err(e) = conn.execute_batch("BEGIN IMMEDIATE") {
                return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
            }

            let existing = match Self::fetch_memory_by_id(&conn, &params.id) {
                Ok(Some(r)) => r,
                Ok(None) => {
                    let _ = conn.execute_batch("ROLLBACK");
                    return ProtocolResponse::with_status(OpStatus::Empty, "Memory record not found.");
                }
                Err(e) => {
                    let _ = conn.execute_batch("ROLLBACK");
                    return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
                }
            };

            if !ctx.can_access_category(&existing.category, &existing.visibility) {
                let _ = conn.execute_batch("ROLLBACK");
                return ProtocolResponse::with_status(
                    OpStatus::PermissionDenied,
                    "Access to this memory category is restricted.",
                );
            }
            if existing.version != params.expected_version {
                let _ = conn.execute_batch("ROLLBACK");
                return ProtocolResponse::with_status(
                    OpStatus::Conflict,
                    format!(
                        "Version conflict: expected {}, current version is {}. Reload before updating.",
                        params.expected_version, existing.version
                    ),
                );
            }

            let next_version = existing.version + 1;
            let changed = match conn.execute(
                "UPDATE memories
                 SET content = ?1, content_folded = ?2, version = ?3, valid_from = ?4, updated_at = ?5, source_app = ?6
                 WHERE id = ?7 AND version = ?8",
                params![
                    new_content,
                    folded,
                    next_version,
                    new_valid_from,
                    now,
                    ctx.name,
                    existing.id,
                    params.expected_version
                ],
            ) {
                Ok(n) => n,
                Err(e) => {
                    let _ = conn.execute_batch("ROLLBACK");
                    return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
                }
            };

            if changed != 1 {
                let _ = conn.execute_batch("ROLLBACK");
                return ProtocolResponse::with_status(
                    OpStatus::Conflict,
                    "Concurrent update detected while saving memory. Reload and retry.",
                );
            }

            if params.preserve_history {
                let _ = conn.execute(
                    "UPDATE memory_versions SET valid_until = ?1
                     WHERE memory_id = ?2 AND version = ?3 AND valid_until IS NULL",
                    params![today, existing.id, existing.version],
                );
                let _ = conn.execute(
                    "INSERT INTO memory_versions (memory_id, version, content, reason, source_app, valid_from, valid_until, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, NULL, ?7)",
                    params![
                        existing.id,
                        next_version,
                        new_content,
                        params.reason,
                        ctx.name,
                        new_valid_from,
                        now
                    ],
                );
            }

            // Refresh FTS5
            let _ = conn.execute("DELETE FROM memories_fts WHERE memory_id = ?1", params![existing.id]);
            if existing.status == "active" {
                let _ = conn.execute(
                    "INSERT INTO memories_fts (memory_id, category, content, content_folded)
                     VALUES (?1, ?2, ?3, ?4)",
                    params![existing.id, existing.category, new_content, folded],
                );
            }

            if let Err(e) = conn.execute_batch("COMMIT") {
                let _ = conn.execute_batch("ROLLBACK");
                return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
            }

            let updated = Self::fetch_memory_by_id(&conn, &existing.id)
                .ok()
                .flatten()
                .unwrap();
            (existing, updated)
        };

        if updated_rec.status == "active" {
            if let Some(vec) = self
                .embedder
                .embed(&format!("{}: {}", updated_rec.category, updated_rec.content))
                .await
            {
                let blob = encode_vector(&vec);
                let conn = self.db.lock();
                let _ = conn.execute(
                    "INSERT OR REPLACE INTO memory_embeddings (memory_id, model, dims, vector, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        updated_rec.id,
                        self.embedder.model_name(),
                        vec.len() as i64,
                        blob,
                        Utc::now().to_rfc3339()
                    ],
                );
            }
            self.maybe_sync_mirror();
        }

        self.log_audit(ctx, "memory_update", "ok", &updated_rec.id);
        let cat_trail = updated_rec.category.replace('.', " - ");
        let preview: String = updated_rec.content.chars().take(90).collect();
        self.record_action(
            ctx,
            "memory_updated",
            format!(
                "updated memory entry - {cat_trail} - v{} → v{} - {preview}",
                before_rec.version, updated_rec.version
            ),
            "Long-Term Memory",
            format!("memories → {} ({})", updated_rec.category, updated_rec.id),
            &updated_rec.category,
            Some(updated_rec.id.clone()),
            &updated_rec.source_type,
            &updated_rec.visibility,
            "ok",
            if params.reason.is_empty() {
                None
            } else {
                Some(params.reason.clone())
            },
            serde_json::to_value(&before_rec).ok(),
            serde_json::to_value(&updated_rec).ok(),
        );
        let est = estimate_tokens(&updated_rec.content) + 20;
        ProtocolResponse::ok(updated_rec, est, false)
    }

    // =========================================================================
    // 9. memory_relate
    // =========================================================================
    pub fn memory_relate(&self, ctx: &ClientContext, params: RelateParams) -> ProtocolResponse<Value> {
        if self.effective_privacy(ctx) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Privacy mode is active.",
            );
        }
        if !ctx.can_write {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks write permission.",
            );
        }
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock();
        let src = Self::fetch_memory_by_id(&conn, &params.source_id).ok().flatten();
        let dst = Self::fetch_memory_by_id(&conn, &params.target_id).ok().flatten();
        let (Some(src), Some(dst)) = (src, dst) else {
            return ProtocolResponse::with_status(
                OpStatus::Empty,
                "Source or target memory record not found.",
            );
        };
        if !ctx.can_access_category(&src.category, &src.visibility)
            || !ctx.can_access_category(&dst.category, &dst.visibility)
        {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Not permitted to relate restricted records.",
            );
        }
        if let Err(e) = conn.execute(
            "INSERT OR IGNORE INTO memory_relations (source_id, target_id, relationship, created_by, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![src.id, dst.id, params.relationship, ctx.name, now],
        ) {
            return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
        }
        ProtocolResponse::ok(
            json!({
                "source_id": src.id,
                "target_id": dst.id,
                "relationship": params.relationship
            }),
            20,
            false,
        )
    }

    // =========================================================================
    // 10. memory_get_project & memory_upsert_project
    // =========================================================================
    pub fn memory_get_project(
        &self,
        ctx: &ClientContext,
        query: ProjectQuery,
    ) -> ProtocolResponse<Value> {
        if !ctx.can_read {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks read permission.",
            );
        }
        let wanted_slug = slugify(&query.project);
        let wanted_folded = fold_tr_en(&query.project);
        let budget = query.max_tokens.unwrap_or(700).min(self.cfg.budgets.historical_max);

        let project = {
            let conn = self.db.lock();
            let mut stmt = conn
                .prepare(
                    "SELECT slug, name, category, objective, current_status, latest_decisions,
                            pending_tasks, handoff_path, visibility, version, updated_at
                     FROM projects ORDER BY updated_at DESC",
                )
                .unwrap();
            let all: Vec<ProjectRecord> = stmt
                .query_map([], |r| {
                    let dec_s: String = r.get(5)?;
                    let task_s: String = r.get(6)?;
                    Ok(ProjectRecord {
                        slug: r.get(0)?,
                        name: r.get(1)?,
                        category: r.get(2)?,
                        objective: r.get(3)?,
                        current_status: r.get(4)?,
                        latest_decisions: serde_json::from_str(&dec_s).unwrap_or_default(),
                        pending_tasks: serde_json::from_str(&task_s).unwrap_or_default(),
                        handoff_path: r.get(7)?,
                        visibility: r.get(8)?,
                        version: r.get(9)?,
                        updated_at: r.get(10)?,
                    })
                })
                .unwrap()
                .filter_map(|r| r.ok())
                .collect();

            // Exact slug/name first, then fuzzy folded substring match (great for "ya şöyle bir projem vardı")
            all.iter()
                .find(|p| p.slug == wanted_slug || p.name.eq_ignore_ascii_case(&query.project))
                .or_else(|| {
                    all.iter().find(|p| {
                        let hay = fold_tr_en(&format!(
                            "{} {} {} {}",
                            p.name, p.slug, p.objective, p.current_status
                        ));
                        wanted_folded
                            .split_whitespace()
                            .filter(|w| w.len() >= 2)
                            .any(|w| hay.contains(w))
                    })
                })
                .cloned()
        };

        let Some(p) = project else {
            return ProtocolResponse::with_status(OpStatus::Empty, "Project not found.");
        };
        if !ctx.can_access_category(&p.category, &p.visibility) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Project access denied.",
            );
        }

        let inc_all = query.include.is_empty();
        let has = |field: &str| inc_all || query.include.iter().any(|f| f == field);
        let mut obj = serde_json::Map::new();
        obj.insert("slug".into(), json!(p.slug));
        obj.insert("name".into(), json!(p.name));
        obj.insert("visibility".into(), json!(p.visibility));
        obj.insert("version".into(), json!(p.version));
        obj.insert("updated_at".into(), json!(p.updated_at));
        if let Some(hp) = p.handoff_path {
            obj.insert("handoff_path".into(), json!(hp));
        }

        let mut over = false;
        let current_tokens = |m: &serde_json::Map<String, Value>| -> usize {
            estimate_tokens(&Value::Object(m.clone()).to_string())
        };
        let insert_text_within_budget =
            |m: &mut serde_json::Map<String, Value>, key: &str, text: &str| -> bool {
                let used = current_tokens(m);
                if used >= budget {
                    return true;
                }
                let full_cost = estimate_tokens(text) + 6;
                if used + full_cost <= budget {
                    m.insert(key.into(), json!(text));
                    false
                } else {
                    let remaining_tokens = budget.saturating_sub(used + 8);
                    let max_chars = (remaining_tokens as f64 * 3.2) as usize;
                    if max_chars >= 24 {
                        let clipped: String = text.chars().take(max_chars.saturating_sub(3)).collect();
                        m.insert(key.into(), json!(format!("{clipped}...")));
                    }
                    true
                }
            };
        let insert_list_within_budget =
            |m: &mut serde_json::Map<String, Value>, key: &str, items: &[String]| -> bool {
                let used = current_tokens(m);
                if used >= budget {
                    return !items.is_empty();
                }
                let mut kept: Vec<String> = Vec::new();
                let mut running = used + 6;
                let mut clipped = false;
                for item in items {
                    let c = estimate_tokens(item) + 3;
                    if running + c > budget {
                        clipped = true;
                        break;
                    }
                    running += c;
                    kept.push(item.clone());
                }
                m.insert(key.into(), json!(kept));
                clipped
            };

        if has("current_status") {
            over |= insert_text_within_budget(&mut obj, "current_status", &p.current_status);
        }
        if has("objective") {
            over |= insert_text_within_budget(&mut obj, "objective", &p.objective);
        }
        if has("latest_decisions") {
            over |= insert_list_within_budget(&mut obj, "latest_decisions", &p.latest_decisions);
        }
        if has("pending_tasks") {
            over |= insert_list_within_budget(&mut obj, "pending_tasks", &p.pending_tasks);
        }

        let val = Value::Object(obj);
        let est = estimate_tokens(&val.to_string());
        if est > budget {
            over = true;
        }
        ProtocolResponse::ok(val, est, over)
    }

    pub fn memory_upsert_project(
        &self,
        ctx: &ClientContext,
        params: ProjectUpsertParams,
    ) -> ProtocolResponse<ProjectRecord> {
        if self.effective_privacy(ctx) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Privacy mode is active.",
            );
        }
        if !ctx.can_write {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks write permission.",
            );
        }

        // Secret guardrail across every project field
        if let Some(secret_kind) = detect_secret(&params.name) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                format!("Rejected: project name contains a forbidden secret ({secret_kind})."),
            );
        }
        if let Some(ref obj) = params.objective {
            if let Some(secret_kind) = detect_secret(obj) {
                return ProtocolResponse::with_status(
                    OpStatus::PermissionDenied,
                    format!("Rejected: project objective contains a forbidden secret ({secret_kind})."),
                );
            }
        }
        if let Some(ref st) = params.current_status {
            if let Some(secret_kind) = detect_secret(st) {
                return ProtocolResponse::with_status(
                    OpStatus::PermissionDenied,
                    format!("Rejected: project current_status contains a forbidden secret ({secret_kind})."),
                );
            }
        }
        if let Some(ref decs) = params.latest_decisions {
            for d in decs {
                if let Some(secret_kind) = detect_secret(d) {
                    return ProtocolResponse::with_status(
                        OpStatus::PermissionDenied,
                        format!("Rejected: project decision contains a forbidden secret ({secret_kind})."),
                    );
                }
            }
        }
        if let Some(ref tasks) = params.pending_tasks {
            for t in tasks {
                if let Some(secret_kind) = detect_secret(t) {
                    return ProtocolResponse::with_status(
                        OpStatus::PermissionDenied,
                        format!("Rejected: project pending task contains a forbidden secret ({secret_kind})."),
                    );
                }
            }
        }

        let slug = params
            .slug
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .map(slugify)
            .unwrap_or_else(|| slugify(&params.name));
        if slug.is_empty() {
            return ProtocolResponse::with_status(OpStatus::Error, "Project name/slug required.");
        }
        let category = format!("projects.{slug}");

        let now = Utc::now().to_rfc3339();
        let (before_proj, rec) = {
            let conn = self.db.lock();
            if let Err(e) = conn.execute_batch("BEGIN IMMEDIATE") {
                return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
            }

            let existing: Option<ProjectRecord> = conn
                .query_row(
                    "SELECT slug, name, category, objective, current_status, latest_decisions,
                            pending_tasks, handoff_path, visibility, version, updated_at
                     FROM projects WHERE slug = ?1",
                    params![slug],
                    |r| {
                        let dec_s: String = r.get(5)?;
                        let task_s: String = r.get(6)?;
                        Ok(ProjectRecord {
                            slug: r.get(0)?,
                            name: r.get(1)?,
                            category: r.get(2)?,
                            objective: r.get(3)?,
                            current_status: r.get(4)?,
                            latest_decisions: serde_json::from_str(&dec_s).unwrap_or_default(),
                            pending_tasks: serde_json::from_str(&task_s).unwrap_or_default(),
                            handoff_path: r.get(7)?,
                            visibility: r.get(8)?,
                            version: r.get(9)?,
                            updated_at: r.get(10)?,
                        })
                    },
                )
                .optional()
                .ok()
                .flatten();

            // Preserve existing project visibility when caller omits `visibility`.
            let requested_vis = params
                .visibility
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_lowercase);
            let visibility = match (&existing, requested_vis) {
                (Some(ex), None) => ex.visibility.clone(),
                (None, None) => "shared".to_string(),
                (_, Some(v)) => match v.as_str() {
                    "shared" | "restricted" | "private" => v,
                    _ => {
                        let _ = conn.execute_batch("ROLLBACK");
                        return ProtocolResponse::with_status(
                            OpStatus::Error,
                            "Invalid visibility (must be shared, restricted, or private).",
                        );
                    }
                },
            };

            // Enforce ACL on existing project and target visibility, and forbid non-owner visibility downgrade.
            if let Some(ref ex) = existing {
                if !ctx.can_access_category(&ex.category, &ex.visibility) {
                    let _ = conn.execute_batch("ROLLBACK");
                    return ProtocolResponse::with_status(
                        OpStatus::PermissionDenied,
                        "Not permitted to update this project.",
                    );
                }
                if !ctx.is_owner() && ex.visibility != "shared" && visibility == "shared" {
                    let _ = conn.execute_batch("ROLLBACK");
                    return ProtocolResponse::with_status(
                        OpStatus::PermissionDenied,
                        "Non-owner clients cannot downgrade a restricted/private project to shared.",
                    );
                }
            }
            if !ctx.can_access_category(&category, &visibility) {
                let _ = conn.execute_batch("ROLLBACK");
                return ProtocolResponse::with_status(
                    OpStatus::PermissionDenied,
                    "Not permitted to write to this project category/visibility.",
                );
            }

            // Optimistic concurrency check (`expected_version`):
            // Required for non-owner clients updating an existing project so concurrent models cannot silently overwrite.
            if let Some(ev) = params.expected_version {
                let cur_ver = existing.as_ref().map(|e| e.version).unwrap_or(0);
                if cur_ver != ev {
                    let _ = conn.execute_batch("ROLLBACK");
                    return ProtocolResponse::with_status(
                        OpStatus::Conflict,
                        format!(
                            "Project version conflict: expected {}, current version is {}. Reload project before updating.",
                            ev, cur_ver
                        ),
                    );
                }
            } else if !ctx.is_owner() {
                if let Some(ref ex) = existing {
                    let _ = conn.execute_batch("ROLLBACK");
                    return ProtocolResponse::with_status(
                        OpStatus::Conflict,
                        format!(
                            "Existing project '{}' is at version {}. Pass expected_version: {} to update safely.",
                            ex.slug, ex.version, ex.version
                        ),
                    );
                }
            }

            let _ = Database::ensure_category(&conn, &category);
            if visibility != "shared" {
                let _ = conn.execute(
                    "UPDATE categories SET sensitivity = ?1 WHERE name = ?2",
                    params![visibility, category],
                );
            }

            let next_ver = existing.as_ref().map(|e| e.version + 1).unwrap_or(1);
            let objective = params
                .objective
                .or_else(|| existing.as_ref().map(|e| e.objective.clone()))
                .unwrap_or_default();
            let current_status = params
                .current_status
                .or_else(|| existing.as_ref().map(|e| e.current_status.clone()))
                .unwrap_or_default();
            let latest_decisions = params
                .latest_decisions
                .or_else(|| existing.as_ref().map(|e| e.latest_decisions.clone()))
                .unwrap_or_default();
            let pending_tasks = params
                .pending_tasks
                .or_else(|| existing.as_ref().map(|e| e.pending_tasks.clone()))
                .unwrap_or_default();
            let handoff_path = params
                .handoff_path
                .or_else(|| existing.as_ref().and_then(|e| e.handoff_path.clone()));

            let dec_json = serde_json::to_string(&latest_decisions).unwrap_or_else(|_| "[]".into());
            let task_json = serde_json::to_string(&pending_tasks).unwrap_or_else(|_| "[]".into());

            let write_res = if let Some(ref ex) = existing {
                conn.execute(
                    "UPDATE projects SET
                        name = ?1,
                        objective = ?2,
                        current_status = ?3,
                        latest_decisions = ?4,
                        pending_tasks = ?5,
                        handoff_path = ?6,
                        visibility = ?7,
                        version = ?8,
                        updated_at = ?9
                     WHERE slug = ?10 AND version = ?11",
                    params![
                        params.name,
                        objective,
                        current_status,
                        dec_json,
                        task_json,
                        handoff_path,
                        visibility,
                        next_ver,
                        now,
                        slug,
                        ex.version
                    ],
                )
            } else {
                conn.execute(
                    "INSERT INTO projects (
                        slug, name, category, objective, current_status, latest_decisions,
                        pending_tasks, handoff_path, visibility, version, updated_at
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
                    params![
                        slug,
                        params.name,
                        category,
                        objective,
                        current_status,
                        dec_json,
                        task_json,
                        handoff_path,
                        visibility,
                        next_ver,
                        now
                    ],
                )
            };

            match write_res {
                Ok(changed) if changed == 1 => {
                    if let Err(e) = conn.execute_batch("COMMIT") {
                        let _ = conn.execute_batch("ROLLBACK");
                        return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
                    }
                }
                Ok(_) => {
                    let _ = conn.execute_batch("ROLLBACK");
                    return ProtocolResponse::with_status(
                        OpStatus::Conflict,
                        "Concurrent project update detected. Reload and retry.",
                    );
                }
                Err(e) => {
                    let _ = conn.execute_batch("ROLLBACK");
                    return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
                }
            }

            let created = ProjectRecord {
                slug,
                name: params.name,
                category,
                objective,
                current_status,
                latest_decisions,
                pending_tasks,
                handoff_path,
                visibility,
                version: next_ver,
                updated_at: now,
            };
            (existing, created)
        };

        self.maybe_sync_mirror();
        self.log_audit(ctx, "memory_upsert_project", "ok", &rec.slug);
        let status_preview: String = if !rec.current_status.is_empty() {
            rec.current_status.chars().take(80).collect()
        } else {
            rec.objective.chars().take(80).collect()
        };
        let verb = if before_proj.is_some() {
            "updated project"
        } else {
            "added new project"
        };
        self.record_action(
            ctx,
            "project_updated",
            format!("{verb} - projects - {} - {status_preview}", rec.name),
            "Projects",
            format!("projects → {} (v{})", rec.slug, rec.version),
            &rec.category,
            Some(rec.slug.clone()),
            "project_documentation",
            &rec.visibility,
            "ok",
            None,
            before_proj.as_ref().and_then(|b| serde_json::to_value(b).ok()),
            serde_json::to_value(&rec).ok(),
        );
        let est = estimate_tokens(&serde_json::to_string(&rec).unwrap_or_default());
        ProtocolResponse::ok(rec, est, false)
    }

    // =========================================================================
    // 11. memory_forget_request + cascading deletion
    // =========================================================================
    pub fn memory_forget_request(
        &self,
        ctx: &ClientContext,
        params: ForgetParams,
    ) -> ProtocolResponse<ForgetRequestRecord> {
        if self.effective_privacy(ctx) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Privacy mode is active: forget/delete mutations are paused.",
            );
        }
        if let Some(secret_kind) = detect_secret(&params.reason) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                format!("Rejected: forget reason appears to contain a forbidden secret ({secret_kind})."),
            );
        }
        let now = Utc::now().to_rfc3339();
        let req_id = new_id("fgt");

        let exists = {
            let conn = self.db.lock();
            Self::fetch_memory_by_id(&conn, &params.id).ok().flatten()
        };
        let Some(rec) = exists else {
            return ProtocolResponse::with_status(OpStatus::Empty, "Memory record not found.");
        };
        if !ctx.can_access_category(&rec.category, &rec.visibility) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Not permitted to forget this record.",
            );
        }

        let immediate = ctx.is_owner() || ctx.can_delete;
        let status_str = if immediate { "approved" } else { "pending" };
        let resolved_at = if immediate { Some(now.clone()) } else { None };
        // On immediate deletion, normalize stored reason so caller text cannot echo forgotten personal data.
        let stored_reason = if immediate {
            "forgotten_by_owner".to_string()
        } else {
            params.reason.clone()
        };

        {
            let conn = self.db.lock();
            if let Err(e) = conn.execute(
                "INSERT INTO forget_requests (id, memory_id, reason, requested_by, status, created_at, resolved_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![req_id, params.id, stored_reason, ctx.name, status_str, now, resolved_at],
            ) {
                return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
            }
            if immediate {
                Self::cascade_delete_memory(&conn, &params.id);
            }
        }

        if immediate {
            self.maybe_sync_mirror();
            let cat_trail = rec.category.replace('.', " - ");
            // Never copy deleted memory text, JSON, or raw free-text forget reason into action_events.
            self.record_action(
                ctx,
                "memory_deleted",
                format!("deleted memory entry - {cat_trail} - [FORGOTTEN]"),
                "Long-Term Memory",
                format!("memories → {} ({})", rec.category, rec.id),
                &rec.category,
                Some(rec.id.clone()),
                &rec.source_type,
                &rec.visibility,
                "deleted",
                Some("forgotten_by_owner".to_string()),
                None,
                None,
            );
        }

        let out = ForgetRequestRecord {
            id: req_id,
            memory_id: params.id,
            reason: stored_reason,
            requested_by: ctx.name.clone(),
            status: status_str.to_string(),
            created_at: now,
            resolved_at,
        };
        if immediate {
            ProtocolResponse::ok(out, 30, false)
        } else {
            ProtocolResponse {
                status: OpStatus::PendingApproval,
                message: Some(
                    "Forget request queued for owner authorization in Web UI/CLI.".to_string(),
                ),
                results: Some(out),
                estimated_tokens: 30,
                has_more: false,
                data_notice: None,
            }
        }
    }

    fn cascade_delete_memory(conn: &rusqlite::Connection, memory_id: &str) {
        let _ = conn.execute("DELETE FROM memories_fts WHERE memory_id = ?1", params![memory_id]);
        let _ = conn.execute("DELETE FROM memory_embeddings WHERE memory_id = ?1", params![memory_id]);
        let _ = conn.execute(
            "DELETE FROM memory_relations WHERE source_id = ?1 OR target_id = ?1",
            params![memory_id],
        );
        let _ = conn.execute("DELETE FROM memory_versions WHERE memory_id = ?1", params![memory_id]);
        let _ = conn.execute("DELETE FROM memories WHERE id = ?1", params![memory_id]);
        // Scrub ALL related action_events & forget_requests (approved, rejected, or duplicate pending)
        // so forgotten text or free-text reasons never linger under any status.
        let _ = conn.execute(
            "UPDATE action_events
             SET summary = '[FORGOTTEN] deleted memory record (' || COALESCE(category, 'unknown') || ')',
                 reason = NULL,
                 before_json = NULL,
                 after_json = NULL
             WHERE record_id = ?1 AND target_layer = 'Long-Term Memory'",
            params![memory_id],
        );
        let _ = conn.execute(
            "UPDATE forget_requests
             SET reason = 'forgotten_by_owner',
                 status = CASE WHEN status = 'pending' THEN 'approved' ELSE status END,
                 resolved_at = COALESCE(resolved_at, ?2)
             WHERE memory_id = ?1",
            params![memory_id, Utc::now().to_rfc3339()],
        );
    }

    // =========================================================================
    // 12 & 13. Working Memory (get / update)
    // =========================================================================
    pub fn memory_get_working(
        &self,
        ctx: &ClientContext,
        scope: Option<String>,
        max_tokens: Option<usize>,
    ) -> ProtocolResponse<WorkingMemoryRecord> {
        if !ctx.can_read {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks read permission.",
            );
        }
        let scope = scope.unwrap_or_else(|| "global".to_string());
        let budget = max_tokens.unwrap_or(self.cfg.budgets.working_default);
        let conn = self.db.lock();
        let row = conn
            .query_row(
                "SELECT scope, active_objectives, recent_context, unresolved_questions, source_app, updated_at
                 FROM working_memory WHERE scope = ?1",
                params![scope],
                |r| {
                    let obj_s: String = r.get(1)?;
                    let q_s: String = r.get(3)?;
                    Ok(WorkingMemoryRecord {
                        scope: r.get(0)?,
                        active_objectives: serde_json::from_str(&obj_s).unwrap_or_default(),
                        recent_context: r.get(2)?,
                        unresolved_questions: serde_json::from_str(&q_s).unwrap_or_default(),
                        source_app: r.get(4)?,
                        updated_at: r.get(5)?,
                    })
                },
            )
            .optional();

        match row {
            Ok(Some(rec)) => {
                let est = estimate_tokens(&serde_json::to_string(&rec).unwrap_or_default());
                ProtocolResponse::ok(rec, est, est > budget)
            }
            Ok(None) => ProtocolResponse::with_status(OpStatus::Empty, "Working scope not found."),
            Err(e) => ProtocolResponse::with_status(OpStatus::Error, e.to_string()),
        }
    }

    pub fn memory_update_working(
        &self,
        ctx: &ClientContext,
        params: WorkingUpdateParams,
    ) -> ProtocolResponse<WorkingMemoryRecord> {
        if self.effective_privacy(ctx) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Privacy mode is active.",
            );
        }
        if !ctx.can_write {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks write permission.",
            );
        }
        if let Some(ref rc) = params.recent_context {
            if let Some(secret_kind) = detect_secret(rc) {
                return ProtocolResponse::with_status(
                    OpStatus::PermissionDenied,
                    format!("Rejected: secret detected in recent_context ({secret_kind})."),
                );
            }
        }
        if let Some(ref objs) = params.active_objectives {
            for o in objs {
                if let Some(secret_kind) = detect_secret(o) {
                    return ProtocolResponse::with_status(
                        OpStatus::PermissionDenied,
                        format!("Rejected: secret detected in active_objectives ({secret_kind})."),
                    );
                }
            }
        }
        if let Some(ref qs) = params.unresolved_questions {
            for q in qs {
                if let Some(secret_kind) = detect_secret(q) {
                    return ProtocolResponse::with_status(
                        OpStatus::PermissionDenied,
                        format!("Rejected: secret detected in unresolved_questions ({secret_kind})."),
                    );
                }
            }
        }
        let now = Utc::now().to_rfc3339();
        let conn = self.db.lock();
        let existing: Option<WorkingMemoryRecord> = conn
            .query_row(
                "SELECT scope, active_objectives, recent_context, unresolved_questions, source_app, updated_at
                 FROM working_memory WHERE scope = ?1",
                params![params.scope],
                |r| {
                    let obj_s: String = r.get(1)?;
                    let q_s: String = r.get(3)?;
                    Ok(WorkingMemoryRecord {
                        scope: r.get(0)?,
                        active_objectives: serde_json::from_str(&obj_s).unwrap_or_default(),
                        recent_context: r.get(2)?,
                        unresolved_questions: serde_json::from_str(&q_s).unwrap_or_default(),
                        source_app: r.get(4)?,
                        updated_at: r.get(5)?,
                    })
                },
            )
            .optional()
            .ok()
            .flatten();

        let objectives = params
            .active_objectives
            .or_else(|| existing.as_ref().map(|e| e.active_objectives.clone()))
            .unwrap_or_default();
        let recent_context = params
            .recent_context
            .or_else(|| existing.as_ref().map(|e| e.recent_context.clone()))
            .unwrap_or_default();
        let unresolved = params
            .unresolved_questions
            .or_else(|| existing.as_ref().map(|e| e.unresolved_questions.clone()))
            .unwrap_or_default();

        let obj_json = serde_json::to_string(&objectives).unwrap_or_else(|_| "[]".into());
        let q_json = serde_json::to_string(&unresolved).unwrap_or_else(|_| "[]".into());

        if let Err(e) = conn.execute(
            "INSERT INTO working_memory (scope, active_objectives, recent_context, unresolved_questions, source_app, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(scope) DO UPDATE SET
                active_objectives = excluded.active_objectives,
                recent_context = excluded.recent_context,
                unresolved_questions = excluded.unresolved_questions,
                source_app = excluded.source_app,
                updated_at = excluded.updated_at",
            params![params.scope, obj_json, recent_context, q_json, ctx.name, now],
        ) {
            return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
        }
        drop(conn);

        let rec = WorkingMemoryRecord {
            scope: params.scope,
            active_objectives: objectives,
            recent_context,
            unresolved_questions: unresolved,
            source_app: Some(ctx.name.clone()),
            updated_at: now,
        };
        let preview: String = rec.recent_context.chars().take(80).collect();
        self.record_action(
            ctx,
            "working_updated",
            format!("updated working memory - {} - {preview}", rec.scope),
            "Working Memory",
            format!("working_memory → {}", rec.scope),
            "working",
            Some(rec.scope.clone()),
            "explicit_user_statement",
            "shared",
            "ok",
            None,
            existing.as_ref().and_then(|e| serde_json::to_value(e).ok()),
            serde_json::to_value(&rec).ok(),
        );
        let est = estimate_tokens(&serde_json::to_string(&rec).unwrap_or_default());
        ProtocolResponse::ok(rec, est, false)
    }

    // =========================================================================
    // 14. memory_archive_ingest
    // =========================================================================
    pub fn memory_archive_ingest(
        &self,
        ctx: &ClientContext,
        params: ArchiveIngestParams,
    ) -> ProtocolResponse<Value> {
        if self.effective_privacy(ctx) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Privacy mode is active: conversation archiving is disabled.",
            );
        }
        if !ctx.can_write_archive {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                "Client lacks archive write permission.",
            );
        }
        if params.messages.is_empty() {
            return ProtocolResponse::with_status(OpStatus::Error, "No messages supplied.");
        }

        let now = Utc::now().to_rfc3339();
        let started_at = params.started_at.unwrap_or_else(|| now.clone());
        let title = params.title.unwrap_or_else(|| "Untitled conversation".to_string());
        if let Some(secret_kind) = detect_secret(&title) {
            return ProtocolResponse::with_status(
                OpStatus::PermissionDenied,
                format!("Rejected: archive title appears to contain a forbidden secret ({secret_kind})."),
            );
        }
        let visibility = params.visibility.unwrap_or_else(|| "shared".to_string());

        let conn = self.db.lock();

        // Deduplicate by (source_app, external_id)
        if let Some(ref ext_id) = params.external_id {
            if let Ok(Some(existing_conv_id)) = conn
                .query_row(
                    "SELECT id FROM conversations WHERE source_app = ?1 AND external_id = ?2",
                    params![params.source_app, ext_id],
                    |r| r.get::<_, String>(0),
                )
                .optional()
            {
                return ProtocolResponse::ok(
                    json!({
                        "conversation_id": existing_conv_id,
                        "deduplicated": true,
                        "ingested_messages": 0
                    }),
                    20,
                    false,
                );
            }
        }

        let conv_id = new_id("conv");
        if let Err(e) = conn.execute(
            "INSERT INTO conversations (id, source_app, external_id, title, started_at, visibility, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                conv_id,
                params.source_app,
                params.external_id,
                title,
                started_at,
                visibility,
                now
            ],
        ) {
            return ProtocolResponse::with_status(OpStatus::Error, e.to_string());
        }

        let mut ingested = 0usize;
        let mut redacted = 0usize;
        for (idx, turn) in params.messages.iter().enumerate() {
            let trimmed = turn.content.trim();
            if trimmed.is_empty() {
                continue;
            }
            let safe_content = if detect_secret(trimmed).is_some() {
                redacted += 1;
                "[REDACTED_SECRET_BY_MNEMOSYNE]".to_string()
            } else {
                trimmed.to_string()
            };
            let folded = fold_tr_en(&safe_content);
            let msg_id = new_id("msg");
            let ts = turn.timestamp.clone().unwrap_or_else(|| started_at.clone());
            let _ = conn.execute(
                "INSERT INTO conversation_messages (id, conversation_id, seq, role, content, content_folded, timestamp)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![msg_id, conv_id, idx as i64, turn.role, safe_content, folded, ts],
            );
            let _ = conn.execute(
                "INSERT INTO archive_fts (message_id, conversation_id, title, content, content_folded)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![msg_id, conv_id, title, safe_content, folded],
            );
            ingested += 1;
        }
        drop(conn);

        self.record_action(
            ctx,
            "archive_ingested",
            format!(
                "ingested conversation - archive - {} - {} ({} msgs)",
                params.source_app, title, ingested
            ),
            "Conversation Archive",
            format!("conversations → {} ({})", params.source_app, conv_id),
            "archive",
            Some(conv_id.clone()),
            "authorized_external",
            &visibility,
            "ok",
            None,
            None,
            Some(json!({
                "conversation_id": conv_id,
                "source_app": params.source_app,
                "title": title,
                "ingested_messages": ingested,
                "redacted_secret_messages": redacted
            })),
        );

        ProtocolResponse::ok(
            json!({
                "conversation_id": conv_id,
                "deduplicated": false,
                "ingested_messages": ingested,
                "redacted_secret_messages": redacted
            }),
            30,
            false,
        )
    }

    // =========================================================================
    // Governance & Owner Dashboard Operations
    // =========================================================================
    pub fn list_all_categories(&self) -> Result<Vec<CategoryInfo>> {
        let conn = self.db.lock();
        let mut stmt = conn.prepare(
            "SELECT c.name, c.parent, c.description, c.sensitivity,
                    (SELECT COUNT(*) FROM memories m
                     WHERE (m.category = c.name OR m.category LIKE c.name || '.%')
                       AND m.status = 'active')
             FROM categories c
             ORDER BY c.name",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(CategoryInfo {
                    name: r.get(0)?,
                    parent: r.get(1)?,
                    description: r.get(2)?,
                    sensitivity: r.get(3)?,
                    record_count: r.get(4)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    }

    pub fn list_memories_by_status(&self, status: Option<&str>, limit: usize) -> Result<Vec<MemoryRecord>> {
        let conn = self.db.lock();
        let mut out = Vec::new();
        if let Some(st) = status {
            let mut stmt = conn.prepare(
                "SELECT id, category, memory_type, content, confidence, source_type, source_app,
                        source_session, importance, visibility, status, version, valid_from,
                        valid_until, created_at, updated_at
                 FROM memories WHERE status = ?1 ORDER BY updated_at DESC LIMIT ?2",
            )?;
            for rec in stmt.query_map(params![st, limit as i64], Self::row_to_memory)?.flatten() {
                out.push(rec);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, category, memory_type, content, confidence, source_type, source_app,
                        source_session, importance, visibility, status, version, valid_from,
                        valid_until, created_at, updated_at
                 FROM memories ORDER BY updated_at DESC LIMIT ?1",
            )?;
            for rec in stmt.query_map(params![limit as i64], Self::row_to_memory)?.flatten() {
                out.push(rec);
            }
        }
        Ok(out)
    }

    pub fn list_admin_memories_by_status(
        &self,
        status: Option<&str>,
        limit: usize,
    ) -> Result<Vec<AdminMemoryRecord>> {
        let conn = self.db.lock();
        let mut out = Vec::new();
        if let Some(st) = status {
            let mut stmt = conn.prepare(
                "SELECT id, category, memory_type, content, confidence, source_type, source_app,
                        source_session, importance, visibility, status, version, valid_from,
                        valid_until, created_at, updated_at, hit_count, last_hit_at, last_hit_by
                 FROM memories WHERE status = ?1 ORDER BY updated_at DESC LIMIT ?2",
            )?;
            for rec in stmt
                .query_map(params![st, limit as i64], Self::row_to_admin_memory)?
                .flatten()
            {
                out.push(rec);
            }
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, category, memory_type, content, confidence, source_type, source_app,
                        source_session, importance, visibility, status, version, valid_from,
                        valid_until, created_at, updated_at, hit_count, last_hit_at, last_hit_by
                 FROM memories ORDER BY updated_at DESC LIMIT ?1",
            )?;
            for rec in stmt
                .query_map(params![limit as i64], Self::row_to_admin_memory)?
                .flatten()
            {
                out.push(rec);
            }
        }
        Ok(out)
    }

    pub async fn admin_search_memories(
        &self,
        ctx: &ClientContext,
        params: SearchParams,
    ) -> ProtocolResponse<Vec<AdminMemoryRecord>> {
        let resp = self.memory_search_opts(ctx, params, false).await;
        let enriched = resp.results.map(|recs| self.enrich_admin_memories(recs));
        ProtocolResponse {
            status: resp.status,
            message: resp.message,
            results: enriched,
            estimated_tokens: resp.estimated_tokens,
            has_more: resp.has_more,
            data_notice: resp.data_notice,
        }
    }

    fn enrich_admin_memories(&self, records: Vec<MemoryRecord>) -> Vec<AdminMemoryRecord> {
        if records.is_empty() {
            return Vec::new();
        }
        let conn = self.db.lock();
        let mut stats: HashMap<String, (i64, Option<String>, Option<String>)> = HashMap::new();
        for rec in &records {
            if stats.contains_key(&rec.id) {
                continue;
            }
            if let Ok(Some(row)) = conn
                .query_row(
                    "SELECT hit_count, last_hit_at, last_hit_by FROM memories WHERE id = ?1",
                    params![rec.id],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Option<String>>(1)?,
                            r.get::<_, Option<String>>(2)?,
                        ))
                    },
                )
                .optional()
            {
                stats.insert(rec.id.clone(), row);
            }
        }
        records
            .into_iter()
            .map(|record| {
                let (hit_count, last_hit_at, last_hit_by) = stats
                    .get(&record.id)
                    .cloned()
                    .unwrap_or((0, None, None));
                AdminMemoryRecord {
                    record,
                    hit_count,
                    last_hit_at,
                    last_hit_by,
                }
            })
            .collect()
    }

    /// Best-effort bot hit counter. Never touches `updated_at`, never writes `action_events`,
    /// and never fails a read if SQLite is transiently busy.
    fn record_memory_hits(&self, ids: &[&str], client_name: &str) {
        if ids.is_empty() {
            return;
        }
        let conn = self.db.lock();
        Self::record_memory_hits_on_conn(&conn, ids, client_name);
    }

    fn record_memory_hits_on_conn(conn: &rusqlite::Connection, ids: &[&str], client_name: &str) {
        if ids.is_empty() {
            return;
        }
        let now = Utc::now().to_rfc3339();
        let _ = conn.execute_batch("BEGIN IMMEDIATE");
        let mut ok = true;
        if let Ok(mut stmt) = conn.prepare(
            "UPDATE memories
             SET hit_count = hit_count + 1, last_hit_at = ?1, last_hit_by = ?2
             WHERE id = ?3 AND status = 'active'",
        ) {
            for id in ids {
                if stmt.execute(params![now, client_name, id]).is_err() {
                    ok = false;
                    break;
                }
            }
        } else {
            ok = false;
        }
        if ok {
            let _ = conn.execute_batch("COMMIT");
        } else {
            let _ = conn.execute_batch("ROLLBACK");
        }
    }

    /// Read-only memory audit (`mnemosyne audit`): surfaces hot-and-stale records (high bot reliance,
    /// older updated_at), cold low-importance prune candidates (0 hits, importance <= 6), and
    /// high-similarity duplicate candidates without mutating the database.
    pub fn audit_memories(
        &self,
        stale_days: i64,
        cold_days: i64,
        min_hot_hits: i64,
    ) -> Result<Value> {
        let conn = self.db.lock();
        let now = Utc::now();
        let stale_cutoff = (now - chrono::Duration::days(stale_days.max(1))).to_rfc3339();
        let cold_cutoff = (now - chrono::Duration::days(cold_days.max(1))).to_rfc3339();

        let active_rows: Vec<AdminMemoryRecord> = {
            let mut stmt = conn.prepare(
                "SELECT id, category, memory_type, content, confidence, source_type, source_app,
                        source_session, importance, visibility, status, version, valid_from,
                        valid_until, created_at, updated_at, hit_count, last_hit_at, last_hit_by
                 FROM memories WHERE status = 'active'
                 ORDER BY hit_count DESC, updated_at DESC",
            )?;
            let mapped = stmt
                .query_map([], Self::row_to_admin_memory)?
                .filter_map(|r| r.ok())
                .collect();
            mapped
        };

        let pending_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM memories WHERE status = 'pending_approval'",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let total_hits: i64 = active_rows.iter().map(|r| r.hit_count).sum();
        let with_hits = active_rows.iter().filter(|r| r.hit_count > 0).count();
        let never_hit = active_rows.len().saturating_sub(with_hits);

        let preview = |text: &str| -> String {
            let clean = text.replace('\n', " ");
            if clean.chars().count() > 110 {
                let s: String = clean.chars().take(107).collect();
                format!("{s}...")
            } else {
                clean
            }
        };

        let top_hit: Vec<Value> = active_rows
            .iter()
            .filter(|r| r.hit_count > 0)
            .take(15)
            .map(|r| {
                json!({
                    "id": r.record.id,
                    "category": r.record.category,
                    "hit_count": r.hit_count,
                    "last_hit_at": r.last_hit_at,
                    "last_hit_by": r.last_hit_by,
                    "updated_at": r.record.updated_at,
                    "importance": r.record.importance,
                    "preview": preview(&r.record.content),
                })
            })
            .collect();

        let mut hot_stale_items: Vec<&AdminMemoryRecord> = active_rows
            .iter()
            .filter(|r| r.hit_count >= min_hot_hits && r.record.updated_at < stale_cutoff)
            .collect();
        hot_stale_items.sort_by(|a, b| {
            b.hit_count
                .cmp(&a.hit_count)
                .then_with(|| a.record.updated_at.cmp(&b.record.updated_at))
        });
        let hot_and_stale: Vec<Value> = hot_stale_items
            .into_iter()
            .take(20)
            .map(|r| {
                json!({
                    "id": r.record.id,
                    "category": r.record.category,
                    "hit_count": r.hit_count,
                    "last_hit_at": r.last_hit_at,
                    "last_hit_by": r.last_hit_by,
                    "updated_at": r.record.updated_at,
                    "importance": r.record.importance,
                    "preview": preview(&r.record.content),
                })
            })
            .collect();

        let mut cold_items: Vec<&AdminMemoryRecord> = active_rows
            .iter()
            .filter(|r| {
                r.hit_count == 0
                    && r.record.updated_at < cold_cutoff
                    && r.record.importance <= 6
            })
            .collect();
        cold_items.sort_by(|a, b| {
            a.record
                .importance
                .cmp(&b.record.importance)
                .then_with(|| a.record.updated_at.cmp(&b.record.updated_at))
        });
        let cold_prune_candidates: Vec<Value> = cold_items
            .into_iter()
            .take(25)
            .map(|r| {
                json!({
                    "id": r.record.id,
                    "category": r.record.category,
                    "updated_at": r.record.updated_at,
                    "importance": r.record.importance,
                    "preview": preview(&r.record.content),
                })
            })
            .collect();

        // Check high-similarity pairs using existing local embeddings (read-only)
        let mut emb_rows: Vec<(String, String, Vec<f32>, String)> = Vec::new();
        if let Ok(mut stmt) = conn.prepare(
            "SELECT me.memory_id, m.category, me.vector, m.content
             FROM memory_embeddings me
             JOIN memories m ON m.id = me.memory_id
             WHERE m.status = 'active'",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, String>(3)?,
                ))
            }) {
                for (id, cat, blob, content) in rows.filter_map(|r| r.ok()) {
                    emb_rows.push((id, cat, decode_vector(&blob), content));
                }
            }
        }
        let mut dup_pairs: Vec<(f32, Value)> = Vec::new();
        for i in 0..emb_rows.len() {
            for j in (i + 1)..emb_rows.len() {
                let sim = cosine_similarity(&emb_rows[i].2, &emb_rows[j].2);
                if sim >= 0.85 {
                    dup_pairs.push((
                        sim,
                        json!({
                            "similarity": (sim * 1000.0).round() / 1000.0,
                            "a": { "id": emb_rows[i].0, "category": emb_rows[i].1, "preview": preview(&emb_rows[i].3) },
                            "b": { "id": emb_rows[j].0, "category": emb_rows[j].1, "preview": preview(&emb_rows[j].3) },
                        }),
                    ));
                }
            }
        }
        dup_pairs.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
        let potential_duplicates: Vec<Value> = dup_pairs.into_iter().take(15).map(|(_, v)| v).collect();

        Ok(json!({
            "read_only": true,
            "generated_at": now.to_rfc3339(),
            "thresholds": {
                "stale_days": stale_days,
                "cold_days": cold_days,
                "min_hot_hits": min_hot_hits,
                "protected_importance_min": 7,
                "duplicate_cosine_min": 0.85
            },
            "summary": {
                "active_memories": active_rows.len(),
                "pending_approval": pending_count,
                "total_bot_hits": total_hits,
                "memories_with_hits": with_hits,
                "memories_never_hit": never_hit
            },
            "top_hit": top_hit,
            "hot_and_stale": hot_and_stale,
            "cold_prune_candidates": cold_prune_candidates,
            "potential_duplicates": potential_duplicates,
            "note": "Read-only audit. Review candidates and update or forget explicitly; nothing was modified."
        }))
    }

    pub async fn approve_memory(&self, id: &str) -> Result<MemoryRecord> {
        if self.is_global_privacy_mode() {
            return Err(anyhow!(
                "Privacy mode is active: approving pending memories is disabled."
            ));
        }
        let now = Utc::now().to_rfc3339();
        let rec = {
            let conn = self.db.lock();
            let existing = Self::fetch_memory_by_id(&conn, id)?
                .ok_or_else(|| anyhow!("Memory {id} not found"))?;
            if existing.status != "pending_approval" {
                return Err(anyhow!(
                    "Memory {id} is not pending approval (current status: {})",
                    existing.status
                ));
            }
            let folded = fold_tr_en(&existing.content);
            let changed = conn.execute(
                "UPDATE memories SET status = 'active', updated_at = ?1 WHERE id = ?2 AND status = 'pending_approval'",
                params![now, id],
            )?;
            if changed == 0 {
                return Err(anyhow!("Memory {id} is no longer pending approval"));
            }
            conn.execute("DELETE FROM memories_fts WHERE memory_id = ?1", params![id])?;
            conn.execute(
                "INSERT INTO memories_fts (memory_id, category, content, content_folded)
                 VALUES (?1, ?2, ?3, ?4)",
                params![existing.id, existing.category, existing.content, folded],
            )?;
            Self::fetch_memory_by_id(&conn, id)?.unwrap()
        };

        if let Some(vec) = self
            .embedder
            .embed(&format!("{}: {}", rec.category, rec.content))
            .await
        {
            let blob = encode_vector(&vec);
            let conn = self.db.lock();
            let _ = conn.execute(
                "INSERT OR REPLACE INTO memory_embeddings (memory_id, model, dims, vector, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    rec.id,
                    self.embedder.model_name(),
                    vec.len() as i64,
                    blob,
                    Utc::now().to_rfc3339()
                ],
            );
        }

        self.maybe_sync_mirror();
        let owner_ctx = self.owner_context();
        self.log_audit(&owner_ctx, "memory_approve", "ok", &rec.id);
        let cat_trail = rec.category.replace('.', " - ");
        let preview: String = rec.content.chars().take(90).collect();
        self.record_action(
            &owner_ctx,
            "memory_approved",
            format!("approved memory entry - {cat_trail} - {} - {preview}", rec.memory_type),
            "Long-Term Memory",
            format!("memories → {} ({})", rec.category, rec.id),
            &rec.category,
            Some(rec.id.clone()),
            &rec.source_type,
            &rec.visibility,
            "ok",
            Some("Approved by owner".to_string()),
            Some(json!({ "status": "pending_approval", "id": rec.id })),
            serde_json::to_value(&rec).ok(),
        );
        Ok(rec)
    }

    pub fn reject_memory(&self, id: &str) -> Result<bool> {
        if self.is_global_privacy_mode() {
            return Err(anyhow!(
                "Privacy mode is active: rejecting pending memories is disabled."
            ));
        }
        let now = Utc::now().to_rfc3339();
        let rejected_rec = {
            let conn = self.db.lock();
            let Some(existing) = Self::fetch_memory_by_id(&conn, id)? else {
                return Ok(false);
            };
            if existing.status != "pending_approval" {
                return Ok(false);
            }
            let changed = conn.execute(
                "UPDATE memories SET status = 'rejected', updated_at = ?1 WHERE id = ?2 AND status = 'pending_approval'",
                params![now, id],
            )?;
            if changed == 0 {
                return Ok(false);
            }
            let _ = conn.execute("DELETE FROM memories_fts WHERE memory_id = ?1", params![id]);
            let _ = conn.execute("DELETE FROM memory_embeddings WHERE memory_id = ?1", params![id]);
            existing
        };

        let owner_ctx = self.owner_context();
        self.log_audit(&owner_ctx, "memory_reject", "ok", &rejected_rec.id);
        let cat_trail = rejected_rec.category.replace('.', " - ");
        let preview: String = rejected_rec.content.chars().take(90).collect();
        self.record_action(
            &owner_ctx,
            "memory_rejected",
            format!(
                "rejected memory entry - {cat_trail} - {} - {preview}",
                rejected_rec.memory_type
            ),
            "Long-Term Memory",
            format!("memories → {} ({})", rejected_rec.category, rejected_rec.id),
            &rejected_rec.category,
            Some(rejected_rec.id.clone()),
            &rejected_rec.source_type,
            &rejected_rec.visibility,
            "rejected",
            Some("Rejected by owner".to_string()),
            serde_json::to_value(&rejected_rec).ok(),
            None,
        );
        Ok(true)
    }

    pub fn list_forget_requests(&self) -> Result<Vec<ForgetRequestRecord>> {
        let conn = self.db.lock();
        let mut stmt = conn.prepare(
            "SELECT id, memory_id, reason, requested_by, status, created_at, resolved_at
             FROM forget_requests ORDER BY created_at DESC LIMIT 100",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(ForgetRequestRecord {
                    id: r.get(0)?,
                    memory_id: r.get(1)?,
                    reason: r.get(2)?,
                    requested_by: r.get(3)?,
                    status: r.get(4)?,
                    created_at: r.get(5)?,
                    resolved_at: r.get(6)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    }

    pub fn resolve_forget_request(&self, req_id: &str, approve: bool) -> Result<bool> {
        if self.is_global_privacy_mode() {
            return Err(anyhow!(
                "Privacy mode is active: resolving forget requests is paused."
            ));
        }
        let now = Utc::now().to_rfc3339();
        let memory_info: Option<(String, String, String, String)> = {
            let conn = self.db.lock();
            let mid: Option<String> = conn
                .query_row(
                    "SELECT memory_id FROM forget_requests WHERE id = ?1 AND status = 'pending'",
                    params![req_id],
                    |r| r.get(0),
                )
                .optional()?;
            if let Some(ref m) = mid {
                let meta = Self::fetch_memory_by_id(&conn, m)?
                    .map(|r| (r.id, r.category, r.source_type, r.visibility));
                let st = if approve { "approved" } else { "rejected" };
                if approve {
                    conn.execute(
                        "UPDATE forget_requests SET status = ?1, reason = 'forgotten_by_owner', resolved_at = ?2 WHERE id = ?3",
                        params![st, now, req_id],
                    )?;
                    Self::cascade_delete_memory(&conn, m);
                } else {
                    conn.execute(
                        "UPDATE forget_requests SET status = ?1, resolved_at = ?2 WHERE id = ?3",
                        params![st, now, req_id],
                    )?;
                }
                meta.or_else(|| Some((m.clone(), "unknown".into(), "user_confirmed".into(), "shared".into())))
            } else {
                None
            }
        };
        if let Some((mid, cat, src, vis)) = memory_info {
            if approve {
                self.maybe_sync_mirror();
                let owner_ctx = self.owner_context();
                let cat_trail = cat.replace('.', " - ");
                self.record_action(
                    &owner_ctx,
                    "memory_deleted",
                    format!("deleted memory entry - {cat_trail} - [FORGOTTEN]"),
                    "Long-Term Memory",
                    format!("memories → {cat} ({mid})"),
                    &cat,
                    Some(mid),
                    &src,
                    &vis,
                    "deleted",
                    Some(format!("Approved forget request {req_id}")),
                    None,
                    None,
                );
            }
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectRecord>> {
        let conn = self.db.lock();
        let mut stmt = conn.prepare(
            "SELECT slug, name, category, objective, current_status, latest_decisions,
                    pending_tasks, handoff_path, visibility, version, updated_at
             FROM projects ORDER BY updated_at DESC",
        )?;
        let rows = stmt
            .query_map([], |r| {
                let dec_s: String = r.get(5)?;
                let task_s: String = r.get(6)?;
                Ok(ProjectRecord {
                    slug: r.get(0)?,
                    name: r.get(1)?,
                    category: r.get(2)?,
                    objective: r.get(3)?,
                    current_status: r.get(4)?,
                    latest_decisions: serde_json::from_str(&dec_s).unwrap_or_default(),
                    pending_tasks: serde_json::from_str(&task_s).unwrap_or_default(),
                    handoff_path: r.get(7)?,
                    visibility: r.get(8)?,
                    version: r.get(9)?,
                    updated_at: r.get(10)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    }

    pub fn list_conversations(&self, limit: usize) -> Result<Vec<ConversationSummary>> {
        let conn = self.db.lock();
        let mut stmt = conn.prepare(
            "SELECT c.id, c.source_app, c.title, c.started_at,
                    (SELECT COUNT(*) FROM conversation_messages cm WHERE cm.conversation_id = c.id),
                    c.extracted_at
             FROM conversations c
             ORDER BY c.started_at DESC
             LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], |r| {
                Ok(ConversationSummary {
                    id: r.get(0)?,
                    source_app: r.get(1)?,
                    title: r.get(2)?,
                    started_at: r.get(3)?,
                    message_count: r.get(4)?,
                    extracted_at: r.get(5)?,
                })
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    }

    pub fn list_core_entries(&self) -> Result<Vec<Value>> {
        let conn = self.db.lock();
        let mut stmt = conn.prepare(
            "SELECT key, value, category, visibility, updated_at FROM core_profile ORDER BY key",
        )?;
        let rows = stmt
            .query_map([], |r| {
                Ok(json!({
                    "key": r.get::<_, String>(0)?,
                    "value": r.get::<_, String>(1)?,
                    "category": r.get::<_, String>(2)?,
                    "visibility": r.get::<_, String>(3)?,
                    "updated_at": r.get::<_, String>(4)?,
                }))
            })?
            .filter_map(|r| r.ok())
            .collect();
        Ok(rows)
    }

    pub fn upsert_core_profile(
        &self,
        key: &str,
        value: &str,
        category: &str,
        visibility: &str,
    ) -> Result<()> {
        if self.is_global_privacy_mode() {
            return Err(anyhow!(
                "Privacy mode is active: core profile updates are disabled."
            ));
        }
        if let Some(secret_kind) = detect_secret(value) {
            return Err(anyhow!("Secret detected ({secret_kind})"));
        }
        let now = Utc::now().to_rfc3339();
        let before_val: Option<String> = {
            let conn = self.db.lock();
            let prev = conn
                .query_row(
                    "SELECT value FROM core_profile WHERE key = ?1",
                    params![key.trim()],
                    |r| r.get::<_, String>(0),
                )
                .optional()?;
            Database::ensure_category(&conn, category)?;
            conn.execute(
                "INSERT INTO core_profile (key, value, category, visibility, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT(key) DO UPDATE SET
                    value = excluded.value,
                    category = excluded.category,
                    visibility = excluded.visibility,
                    updated_at = excluded.updated_at",
                params![key.trim(), value.trim(), category.trim(), visibility.trim(), now],
            )?;
            prev
        };
        self.maybe_sync_mirror();
        let owner_ctx = self.owner_context();
        let cat_trail = category.trim().replace('.', " - ");
        let preview: String = value.trim().chars().take(80).collect();
        self.record_action(
            &owner_ctx,
            "core_updated",
            format!("updated core profile - {cat_trail} - {} - {preview}", key.trim()),
            "Core Profile",
            format!("core_profile → {}", key.trim()),
            category.trim(),
            Some(key.trim().to_string()),
            "user_confirmed",
            visibility.trim(),
            "ok",
            None,
            before_val.map(|v| json!({ "key": key.trim(), "value": v })),
            Some(json!({ "key": key.trim(), "value": value.trim(), "category": category.trim() })),
        );
        Ok(())
    }

    /// Aktif anılar için eksik (veya force=true ise tüm) yerel Ollama vektör gömmelerini oluşturur.
    pub async fn reindex_embeddings(&self, force: bool) -> Result<Value> {
        if self.is_global_privacy_mode() {
            return Err(anyhow!(
                "Privacy mode is active: generating persistent embeddings is disabled."
            ));
        }
        let model = self.embedder.model_name().to_string();
        let targets: Vec<(String, String, String)> = {
            let conn = self.db.lock();
            let sql = if force {
                "SELECT id, category, content FROM memories WHERE status = 'active' ORDER BY updated_at DESC"
            } else {
                "SELECT m.id, m.category, m.content
                 FROM memories m
                 LEFT JOIN memory_embeddings me
                   ON me.memory_id = m.id AND me.model = ?1
                 WHERE m.status = 'active' AND me.memory_id IS NULL
                 ORDER BY m.updated_at DESC"
            };
            let mut stmt = conn.prepare(sql)?;
            let rows = if force {
                stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .filter_map(|r| r.ok())
                    .collect()
            } else {
                stmt.query_map(params![model], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                    .filter_map(|r| r.ok())
                    .collect()
            };
            rows
        };

        let total_targets = targets.len();
        let mut embedded = 0usize;
        let mut failed = 0usize;

        for (id, category, content) in targets {
            let text = format!("{category}: {content}");
            if let Some(vec) = self.embedder.embed(&text).await {
                let blob = encode_vector(&vec);
                let conn = self.db.lock();
                conn.execute(
                    "INSERT OR REPLACE INTO memory_embeddings (memory_id, model, dims, vector, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![id, model, vec.len() as i64, blob, Utc::now().to_rfc3339()],
                )?;
                embedded += 1;
            } else {
                failed += 1;
            }
        }

        let total_indexed: i64 = {
            let conn = self.db.lock();
            conn.query_row(
                "SELECT COUNT(*) FROM memory_embeddings me
                 JOIN memories m ON m.id = me.memory_id
                 WHERE m.status = 'active' AND me.model = ?1",
                params![model],
                |r| r.get(0),
            )
            .unwrap_or(0)
        };

        Ok(json!({
            "model": model,
            "force": force,
            "targets": total_targets,
            "embedded": embedded,
            "failed": failed,
            "total_active_indexed": total_indexed
        }))
    }

    fn fetch_memory_by_id(conn: &rusqlite::Connection, id: &str) -> Result<Option<MemoryRecord>> {
        let rec = conn
            .query_row(
                "SELECT id, category, memory_type, content, confidence, source_type, source_app,
                        source_session, importance, visibility, status, version, valid_from,
                        valid_until, created_at, updated_at
                 FROM memories WHERE id = ?1",
                params![id],
                Self::row_to_memory,
            )
            .optional()?;
        Ok(rec)
    }

    fn row_to_memory(r: &rusqlite::Row<'_>) -> rusqlite::Result<MemoryRecord> {
        Ok(MemoryRecord {
            id: r.get(0)?,
            category: r.get(1)?,
            memory_type: r.get(2)?,
            content: r.get(3)?,
            confidence: r.get(4)?,
            source_type: r.get(5)?,
            source_app: r.get(6)?,
            source_session: r.get(7)?,
            importance: r.get(8)?,
            visibility: r.get(9)?,
            status: r.get(10)?,
            version: r.get(11)?,
            valid_from: r.get(12)?,
            valid_until: r.get(13)?,
            created_at: r.get(14)?,
            updated_at: r.get(15)?,
        })
    }

    fn row_to_admin_memory(r: &rusqlite::Row<'_>) -> rusqlite::Result<AdminMemoryRecord> {
        Ok(AdminMemoryRecord {
            record: Self::row_to_memory(r)?,
            hit_count: r.get(16)?,
            last_hit_at: r.get(17)?,
            last_hit_by: r.get(18)?,
        })
    }
}
