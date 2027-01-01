use crate::config::{enforce_dir_mode_0700, enforce_file_mode_0600, Config};
use crate::db::Database;
use crate::domain::text::fold_tr_en;
use crate::service::mirror::{audit_project_handoffs, sync_markdown_mirror};
use anyhow::Result;
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckSeverity {
    Ok,
    Fixed,
    Warn,
    Error,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorCheck {
    pub name: String,
    pub severity: CheckSeverity,
    pub message: String,
    pub auto_fixed: bool,
    pub fix_detail: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DoctorReport {
    pub timestamp: String,
    pub trigger: String,
    pub overall_status: String, // "healthy" | "healed" | "degraded" | "critical"
    pub checks: Vec<DoctorCheck>,
    pub unresolved_errors: Vec<String>,
    pub notified_user: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct WatchdogState {
    pub last_check: Option<String>,
    pub consecutive_failures: u32,
    pub total_restarts: u32,
    pub last_restart_at: Option<String>,
    pub last_status: String,
    #[serde(default)]
    pub last_backup_at: Option<String>,
}

pub fn state_dir(cfg: &Config) -> PathBuf {
    cfg.data_dir.join("state")
}

pub fn backups_dir(cfg: &Config) -> PathBuf {
    cfg.data_dir.join("backups")
}

pub fn logs_dir(cfg: &Config) -> PathBuf {
    cfg.data_dir.join("logs")
}

pub fn lock_file_path(cfg: &Config) -> PathBuf {
    state_dir(cfg).join("running.lock")
}

pub fn last_doctor_path(cfg: &Config) -> PathBuf {
    state_dir(cfg).join("last_doctor.json")
}

pub fn alerts_path(cfg: &Config) -> PathBuf {
    state_dir(cfg).join("alerts.json")
}

pub fn watchdog_state_path(cfg: &Config) -> PathBuf {
    state_dir(cfg).join("watchdog.json")
}

/// Checks if the previous server process crashed (running.lock still exists with a dead PID).
pub fn detect_unclean_shutdown(cfg: &Config) -> bool {
    let path = lock_file_path(cfg);
    if !path.exists() {
        return false;
    }
    if let Ok(raw) = fs::read_to_string(&path) {
        if let Ok(old_pid) = raw.trim().parse::<u32>() {
            let current_pid = std::process::id();
            if old_pid != current_pid {
                return true;
            }
        }
    }
    true
}

pub fn write_running_lock(cfg: &Config) {
    let _ = fs::create_dir_all(state_dir(cfg));
    let _ = fs::write(lock_file_path(cfg), std::process::id().to_string());
}

pub fn clear_running_lock(cfg: &Config) {
    let _ = fs::remove_file(lock_file_path(cfg));
}

pub fn load_last_doctor(cfg: &Config) -> Option<DoctorReport> {
    let raw = fs::read_to_string(last_doctor_path(cfg)).ok()?;
    serde_json::from_str(&raw).ok()
}

pub fn load_active_alerts(cfg: &Config) -> Vec<String> {
    fs::read_to_string(alerts_path(cfg))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn load_watchdog_state(cfg: &Config) -> WatchdogState {
    fs::read_to_string(watchdog_state_path(cfg))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Sends an immediate native macOS desktop notification with alert sound.
pub fn send_macos_notification(title: &str, subtitle: &str, body: &str) -> bool {
    let clean = |s: &str| {
        s.replace('\\', "\\\\")
            .replace('"', "'")
            .replace('\n', " ")
            .chars()
            .take(220)
            .collect::<String>()
    };
    let script = format!(
        "display notification \"{}\" with title \"{}\" subtitle \"{}\" sound name \"Basso\"",
        clean(body),
        clean(title),
        clean(subtitle)
    );
    Command::new("osascript")
        .arg("-e")
        .arg(&script)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Fast live health probe used by `GET /healthz`.
/// Verifies DB read + write canary + mirror directory availability.
pub fn quick_health_check(cfg: &Config, db: &Database) -> (bool, serde_json::Value) {
    let now = Utc::now().to_rfc3339();
    let mut errors: Vec<String> = Vec::new();

    // 1. SQLite read + FTS5 + write canary
    let db_ok = {
        let conn = db.lock();
        let read_ok = conn
            .query_row("SELECT COUNT(*) FROM memories", [], |r| r.get::<_, i64>(0))
            .is_ok();
        let fts_ok = conn
            .query_row("SELECT COUNT(*) FROM memories_fts", [], |r| r.get::<_, i64>(0))
            .is_ok();
        let write_ok = conn
            .execute(
                "INSERT INTO system_state (key, value, updated_at) VALUES ('last_healthz', ?1, ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
                params![now],
            )
            .is_ok();
        if !read_ok {
            errors.push("SQLite read query failed".to_string());
        }
        if !fts_ok {
            errors.push("FTS5 memories_fts table inaccessible".to_string());
        }
        if !write_ok {
            errors.push("SQLite write canary failed (database read-only or locked)".to_string());
        }
        read_ok && fts_ok && write_ok
    };

    // 2. Mirror files check
    let mirror_ok = cfg.exports_dir().join("INSTRUCTIONS.md").exists();
    if !mirror_ok {
        errors.push("INSTRUCTIONS.md mirror file missing".to_string());
    }

    let alerts = load_active_alerts(cfg);
    let healthy = db_ok && mirror_ok && errors.is_empty();
    let payload = serde_json::json!({
        "status": if healthy { "healthy" } else { "unhealthy" },
        "timestamp": now,
        "db_ok": db_ok,
        "mirror_ok": mirror_ok,
        "errors": errors,
        "active_alerts": alerts,
        "last_doctor": load_last_doctor(cfg),
        "watchdog": load_watchdog_state(cfg)
    });
    (healthy, payload)
}

/// Runs comprehensive Mnemosyne Doctor diagnostics with optional safe auto-repair & macOS alerts.
pub async fn run_doctor(
    cfg: &Config,
    db: &Database,
    auto_fix: bool,
    notify: bool,
    trigger: &str,
) -> Result<DoctorReport> {
    let now = Utc::now().to_rfc3339();
    let mut checks: Vec<DoctorCheck> = Vec::new();
    let mut unresolved: Vec<String> = Vec::new();
    let mut made_backup = false;

    // 1. Directory structure check
    let req_dirs = [
        cfg.data_dir.clone(),
        cfg.exports_dir(),
        cfg.exports_dir().join("projects"),
        state_dir(cfg),
        logs_dir(cfg),
        backups_dir(cfg),
    ];
    let missing_dirs: Vec<PathBuf> = req_dirs.into_iter().filter(|d| !d.exists()).collect();
    if missing_dirs.is_empty() {
        checks.push(DoctorCheck {
            name: "directories".into(),
            severity: CheckSeverity::Ok,
            message: "All Mnemosyne directories exist.".into(),
            auto_fixed: false,
            fix_detail: None,
        });
    } else if auto_fix {
        let mut all_ok = true;
        for d in &missing_dirs {
            if fs::create_dir_all(d).is_err() {
                all_ok = false;
            }
        }
        if all_ok {
            checks.push(DoctorCheck {
                name: "directories".into(),
                severity: CheckSeverity::Fixed,
                message: format!("Recreated {} missing directory(ies).", missing_dirs.len()),
                auto_fixed: true,
                fix_detail: Some("Created missing runtime directories".into()),
            });
        } else {
            let msg = "Failed to create required ~/.mnemosyne directories (check permissions).".to_string();
            unresolved.push(msg.clone());
            checks.push(DoctorCheck {
                name: "directories".into(),
                severity: CheckSeverity::Error,
                message: msg,
                auto_fixed: false,
                fix_detail: None,
            });
        }
    } else {
        checks.push(DoctorCheck {
            name: "directories".into(),
            severity: CheckSeverity::Warn,
            message: format!("{} directory(ies) missing (run with --auto-fix).", missing_dirs.len()),
            auto_fixed: false,
            fix_detail: None,
        });
    }

    // Helper closure for safe WAL-consistent pre-repair backup (propagates failure instead of ignoring)
    let mut ensure_backup = || -> Result<()> {
        if !made_backup {
            create_safe_db_backup(cfg, db)?;
            made_backup = true;
        }
        Ok(())
    };

    // 2. SQLite integrity check + WAL checkpoint
    {
        let conn = db.lock();
        let integrity: String = conn
            .query_row("PRAGMA quick_check", [], |r| r.get(0))
            .unwrap_or_else(|e| format!("error: {e}"));
        if integrity.eq_ignore_ascii_case("ok") {
            // Check WAL size and run gentle passive checkpoint if large
            let wal_path = cfg.db_path().with_extension("db-wal");
            let wal_size = fs::metadata(&wal_path).map(|m| m.len()).unwrap_or(0);
            if wal_size > 20 * 1024 * 1024 && auto_fix {
                let _ = conn.execute_batch("PRAGMA wal_checkpoint(PASSIVE);");
                checks.push(DoctorCheck {
                    name: "sqlite_integrity".into(),
                    severity: CheckSeverity::Fixed,
                    message: "SQLite quick_check OK; compacted oversized WAL file.".into(),
                    auto_fixed: true,
                    fix_detail: Some(format!("WAL was {} MB", wal_size / (1024 * 1024))),
                });
            } else {
                checks.push(DoctorCheck {
                    name: "sqlite_integrity".into(),
                    severity: CheckSeverity::Ok,
                    message: "SQLite quick_check passed (ok).".into(),
                    auto_fixed: false,
                    fix_detail: None,
                });
            }
        } else {
            let msg = format!(
                "SQLite integrity check FAILED ({integrity}). Manual recovery needed from backups."
            );
            unresolved.push(msg.clone());
            checks.push(DoctorCheck {
                name: "sqlite_integrity".into(),
                severity: CheckSeverity::Error,
                message: msg,
                auto_fixed: false,
                fix_detail: None,
            });
        }
    }

    // 3. Write-path canary test (ensures memories can actually be persisted!)
    {
        let conn = db.lock();
        match conn.execute(
            "INSERT INTO system_state (key, value, updated_at) VALUES ('last_doctor_check', ?1, ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value, updated_at = excluded.updated_at",
            params![now],
        ) {
            Ok(_) => checks.push(DoctorCheck {
                name: "write_canary".into(),
                severity: CheckSeverity::Ok,
                message: "Database write-path verified (writable, not locked).".into(),
                auto_fixed: false,
                fix_detail: None,
            }),
            Err(e) => {
                let msg = format!(
                    "Database write-path FAILED ({e}). New memories CANNOT be saved right now!"
                );
                unresolved.push(msg.clone());
                checks.push(DoctorCheck {
                    name: "write_canary".into(),
                    severity: CheckSeverity::Error,
                    message: msg,
                    auto_fixed: false,
                    fix_detail: None,
                });
            }
        }
    }

    // 4. FTS5 index consistency (`memories_fts` & `archive_fts`) + safe auto-rebuild
    {
        let (mem_active, mem_fts, msg_total, arch_fts) = {
            let conn = db.lock();
            let ma: i64 = conn
                .query_row("SELECT COUNT(*) FROM memories WHERE status = 'active'", [], |r| r.get(0))
                .unwrap_or(-1);
            let mf: i64 = conn
                .query_row("SELECT COUNT(*) FROM memories_fts", [], |r| r.get(0))
                .unwrap_or(-1);
            let mt: i64 = conn
                .query_row("SELECT COUNT(*) FROM conversation_messages", [], |r| r.get(0))
                .unwrap_or(-1);
            let af: i64 = conn
                .query_row("SELECT COUNT(*) FROM archive_fts", [], |r| r.get(0))
                .unwrap_or(-1);
            (ma, mf, mt, af)
        };

        if mem_active == mem_fts && msg_total == arch_fts && mem_active >= 0 && msg_total >= 0 {
            checks.push(DoctorCheck {
                name: "fts5_indexes".into(),
                severity: CheckSeverity::Ok,
                message: format!(
                    "FTS5 indexes in sync (memories: {mem_fts}/{mem_active}, archive: {arch_fts}/{msg_total})."
                ),
                auto_fixed: false,
                fix_detail: None,
            });
        } else if auto_fix {
            if let Err(e) = ensure_backup() {
                let msg = format!("Aborted FTS5 auto-rebuild because pre-repair backup failed: {e}");
                unresolved.push(msg.clone());
                checks.push(DoctorCheck {
                    name: "fts5_indexes".into(),
                    severity: CheckSeverity::Error,
                    message: msg,
                    auto_fixed: false,
                    fix_detail: None,
                });
            } else {
                let repair_res = rebuild_fts_indexes(db);
                match repair_res {
                    Ok((rebuilt_m, rebuilt_a)) => checks.push(DoctorCheck {
                        name: "fts5_indexes".into(),
                        severity: CheckSeverity::Fixed,
                        message: format!(
                            "Detected FTS5 drift (memories {mem_fts}/{mem_active}, archive {arch_fts}/{msg_total}) and rebuilt cleanly."
                        ),
                        auto_fixed: true,
                        fix_detail: Some(format!(
                            "Reindexed {rebuilt_m} active memories and {rebuilt_a} archive messages"
                        )),
                    }),
                    Err(e) => {
                        let msg = format!("Failed to rebuild FTS5 search indexes: {e}");
                        unresolved.push(msg.clone());
                        checks.push(DoctorCheck {
                            name: "fts5_indexes".into(),
                            severity: CheckSeverity::Error,
                            message: msg,
                            auto_fixed: false,
                            fix_detail: None,
                        });
                    }
                }
            }
        } else {
            checks.push(DoctorCheck {
                name: "fts5_indexes".into(),
                severity: CheckSeverity::Warn,
                message: format!(
                    "FTS5 index drift detected (memories {mem_fts}/{mem_active}, archive {arch_fts}/{msg_total})."
                ),
                auto_fixed: false,
                fix_detail: None,
            });
        }
    }

    // 5. Client access check (ensure at least one active token exists)
    {
        let conn = db.lock();
        let active_clients: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM clients WHERE revoked_at IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if active_clients > 0 {
            checks.push(DoctorCheck {
                name: "client_tokens".into(),
                severity: CheckSeverity::Ok,
                message: format!("{active_clients} active client token(s) configured."),
                auto_fixed: false,
                fix_detail: None,
            });
        } else {
            checks.push(DoctorCheck {
                name: "client_tokens".into(),
                severity: CheckSeverity::Warn,
                message: "No active client tokens found. Run `mnemosyne init` or create one in Clients tab.".into(),
                auto_fixed: false,
                fix_detail: None,
            });
        }
    }

    // 6. Live Markdown Mirror check (`INSTRUCTIONS.md`, `CORE_PROFILE.md`, `DIRECTORY.md`)
    {
        let required_files = ["INSTRUCTIONS.md", "CORE_PROFILE.md", "DIRECTORY.md"];
        let missing: Vec<&str> = required_files
            .iter()
            .copied()
            .filter(|f| {
                let p = cfg.exports_dir().join(f);
                !p.exists() || fs::metadata(&p).map(|m| m.len() == 0).unwrap_or(true)
            })
            .collect();
        if missing.is_empty() {
            checks.push(DoctorCheck {
                name: "markdown_mirror".into(),
                severity: CheckSeverity::Ok,
                message: "Universal INSTRUCTIONS.md, CORE_PROFILE.md, and DIRECTORY.md are present.".into(),
                auto_fixed: false,
                fix_detail: None,
            });
        } else if auto_fix {
            match sync_markdown_mirror(cfg, db) {
                Ok(()) => checks.push(DoctorCheck {
                    name: "markdown_mirror".into(),
                    severity: CheckSeverity::Fixed,
                    message: format!("Regenerated missing mirror file(s): {}", missing.join(", ")),
                    auto_fixed: true,
                    fix_detail: Some("Synced ~/.mnemosyne/exports/".into()),
                }),
                Err(e) => {
                    let msg = format!("Failed to regenerate Markdown mirror: {e}");
                    unresolved.push(msg.clone());
                    checks.push(DoctorCheck {
                        name: "markdown_mirror".into(),
                        severity: CheckSeverity::Error,
                        message: msg,
                        auto_fixed: false,
                        fix_detail: None,
                    });
                }
            }
        } else {
            checks.push(DoctorCheck {
                name: "markdown_mirror".into(),
                severity: CheckSeverity::Warn,
                message: format!("Missing mirror file(s): {}", missing.join(", ")),
                auto_fixed: false,
                fix_detail: None,
            });
        }
    }

    // 7. Local Ollama availability check (non-fatal warning so offline FTS5 still runs)
    if cfg.ollama.enabled {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(3))
            .build();
        let ollama_ok = match client {
            Ok(c) => {
                let url = format!("{}/api/tags", cfg.ollama.base_url.trim_end_matches('/'));
                c.get(&url).send().await.map(|r| r.status().is_success()).unwrap_or(false)
            }
            Err(_) => false,
        };
        if ollama_ok {
            checks.push(DoctorCheck {
                name: "local_ollama".into(),
                severity: CheckSeverity::Ok,
                message: format!(
                    "Local Ollama reachable at {} (extraction: {}, embedding: {}).",
                    cfg.ollama.base_url, cfg.ollama.extraction_model, cfg.ollama.embedding_model
                ),
                auto_fixed: false,
                fix_detail: None,
            });
        } else {
            checks.push(DoctorCheck {
                name: "local_ollama".into(),
                severity: CheckSeverity::Warn,
                message: "Local Ollama not reachable right now (FTS5 search works normally; semantic embeddings & extraction paused until Ollama starts).".into(),
                auto_fixed: false,
                fix_detail: None,
            });
        }
    }

    // 8. Unix file permissions hardening (`0700` dirs, `0600` files)
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut loose_dirs: Vec<PathBuf> = Vec::new();
        let mut loose_files: Vec<PathBuf> = Vec::new();

        let dir_targets = [
            cfg.data_dir.clone(),
            cfg.exports_dir(),
            cfg.exports_dir().join("projects"),
            backups_dir(cfg),
            state_dir(cfg),
            logs_dir(cfg),
        ];
        for d in &dir_targets {
            if let Ok(meta) = fs::metadata(d) {
                if (meta.permissions().mode() & 0o077) != 0 {
                    loose_dirs.push(d.clone());
                }
            }
        }

        let mut file_targets = vec![
            cfg.db_path(),
            cfg.db_path().with_extension("db-wal"),
            cfg.db_path().with_extension("db-shm"),
            cfg.config_path(),
        ];
        for scan_dir in [cfg.exports_dir(), cfg.exports_dir().join("projects"), backups_dir(cfg)] {
            if let Ok(entries) = fs::read_dir(&scan_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.is_file() {
                        file_targets.push(p);
                    }
                }
            }
        }
        for f in &file_targets {
            if let Ok(meta) = fs::metadata(f) {
                if (meta.permissions().mode() & 0o077) != 0 {
                    loose_files.push(f.clone());
                }
            }
        }

        if loose_dirs.is_empty() && loose_files.is_empty() {
            checks.push(DoctorCheck {
                name: "file_permissions".into(),
                severity: CheckSeverity::Ok,
                message: "All Mnemosyne directories (0700) and files (0600) are owner-only.".into(),
                auto_fixed: false,
                fix_detail: None,
            });
        } else if auto_fix {
            for d in &loose_dirs {
                enforce_dir_mode_0700(d);
            }
            for f in &loose_files {
                enforce_file_mode_0600(f);
            }
            checks.push(DoctorCheck {
                name: "file_permissions".into(),
                severity: CheckSeverity::Fixed,
                message: format!(
                    "Hardened {} directory(ies) to 0700 and {} file(s) to 0600.",
                    loose_dirs.len(),
                    loose_files.len()
                ),
                auto_fixed: true,
                fix_detail: Some("Applied owner-only Unix permissions".into()),
            });
        } else {
            checks.push(DoctorCheck {
                name: "file_permissions".into(),
                severity: CheckSeverity::Warn,
                message: format!(
                    "Overly permissive permissions on {} dir(s) and {} file(s) (run doctor --auto-fix).",
                    loose_dirs.len(),
                    loose_files.len()
                ),
                auto_fixed: false,
                fix_detail: None,
            });
        }
    }

    // 9. External project handoff path audit (surface broken paths instead of failing silently)
    {
        let handoff_warnings = audit_project_handoffs(cfg, db);
        if handoff_warnings.is_empty() {
            checks.push(DoctorCheck {
                name: "project_handoffs".into(),
                severity: CheckSeverity::Ok,
                message: "All configured external project handoff paths are valid .md files.".into(),
                auto_fixed: false,
                fix_detail: None,
            });
        } else {
            checks.push(DoctorCheck {
                name: "project_handoffs".into(),
                severity: CheckSeverity::Warn,
                message: format!(
                    "{} project handoff path(s) cannot be synced: {}",
                    handoff_warnings.len(),
                    handoff_warnings.join(" ; ")
                ),
                auto_fixed: false,
                fix_detail: None,
            });
        }
    }

    let any_fixed = checks.iter().any(|c| c.auto_fixed);
    let any_warn = checks.iter().any(|c| c.severity == CheckSeverity::Warn);
    let overall_status = if !unresolved.is_empty() {
        "critical".to_string()
    } else if any_fixed {
        "healed".to_string()
    } else if any_warn {
        "degraded".to_string()
    } else {
        "healthy".to_string()
    };

    // Notify the user immediately only when there are unresolved errors requiring action.
    // Healthy or auto-repaired recoveries after reboot/crash are logged without noisy popups.
    let mut notified_user = false;
    if notify && !unresolved.is_empty() {
        let summary = unresolved.join(" | ");
        notified_user = send_macos_notification(
            "MNEMOSYNE — Action Required!",
            "Unresolved memory system error",
            &summary,
        );
    }

    let report = DoctorReport {
        timestamp: now,
        trigger: trigger.to_string(),
        overall_status,
        checks,
        unresolved_errors: unresolved.clone(),
        notified_user,
    };

    // Persist report, alerts, and doctor log cleanly with owner-only permissions
    let sdir = state_dir(cfg);
    let ldir = logs_dir(cfg);
    let _ = fs::create_dir_all(&sdir);
    let _ = fs::create_dir_all(&ldir);
    enforce_dir_mode_0700(&sdir);
    enforce_dir_mode_0700(&ldir);
    let last_doc = last_doctor_path(cfg);
    let alerts_p = alerts_path(cfg);
    let _ = fs::write(
        &last_doc,
        serde_json::to_string_pretty(&report).unwrap_or_default(),
    );
    enforce_file_mode_0600(&last_doc);
    let _ = fs::write(
        &alerts_p,
        serde_json::to_string_pretty(&unresolved).unwrap_or_else(|_| "[]".into()),
    );
    enforce_file_mode_0600(&alerts_p);
    let log_line = format!(
        "[{}] trigger={} status={} unresolved={} notified={}\n",
        report.timestamp,
        report.trigger,
        report.overall_status,
        report.unresolved_errors.len(),
        report.notified_user
    );
    let dlog = ldir.join("doctor.log");
    let _ = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&dlog)
        .and_then(|mut f| std::io::Write::write_all(&mut f, log_line.as_bytes()));
    enforce_file_mode_0600(&dlog);

    Ok(report)
}

fn rebuild_fts_indexes(db: &Database) -> Result<(usize, usize)> {
    let mut conn = db.lock();
    let tx = conn.transaction()?;

    tx.execute("DELETE FROM memories_fts", [])?;
    let mem_rows: Vec<(String, String, String)> = {
        let mut stmt = tx.prepare(
            "SELECT id, category, content FROM memories WHERE status = 'active'",
        )?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .filter_map(|r| r.ok())
            .collect();
        rows
    };
    let mem_count = mem_rows.len();
    for (id, cat, content) in mem_rows {
        let folded = fold_tr_en(&content);
        tx.execute(
            "INSERT INTO memories_fts (memory_id, category, content, content_folded) VALUES (?1, ?2, ?3, ?4)",
            params![id, cat, content, folded],
        )?;
    }

    tx.execute("DELETE FROM archive_fts", [])?;
    let arch_rows: Vec<(String, String, String, String)> = {
        let mut stmt = tx.prepare(
            "SELECT cm.id, cm.conversation_id, c.title, cm.content
             FROM conversation_messages cm
             JOIN conversations c ON c.id = cm.conversation_id",
        )?;
        let rows: Vec<(String, String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
            .filter_map(|r| r.ok())
            .collect();
        rows
    };
    let arch_count = arch_rows.len();
    for (msg_id, conv_id, title, content) in arch_rows {
        let folded = fold_tr_en(&content);
        tx.execute(
            "INSERT INTO archive_fts (message_id, conversation_id, title, content, content_folded) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![msg_id, conv_id, title, content, folded],
        )?;
    }

    tx.commit()?;
    Ok((mem_count, arch_count))
}

/// Creates a WAL-consistent, atomic single-file SQLite backup via `VACUUM INTO`.
pub fn create_safe_db_backup(cfg: &Config, db: &Database) -> Result<PathBuf> {
    let db_path = cfg.db_path();
    let bdir = backups_dir(cfg);
    fs::create_dir_all(&bdir)?;
    enforce_dir_mode_0700(&bdir);
    let ts = Utc::now().format("%Y%m%d-%H%M%S");
    let dest = bdir.join(format!("mnemosyne-{ts}.db"));
    if dest.exists() {
        let _ = fs::remove_file(&dest);
    }

    if db_path.exists() {
        let conn = db.lock();
        conn.execute("VACUUM INTO ?1", params![dest.to_string_lossy().as_ref()])?;
        enforce_file_mode_0600(&dest);
        // Verify backup integrity immediately
        let verify_conn = rusqlite::Connection::open(&dest)?;
        let qc: String = verify_conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if !qc.eq_ignore_ascii_case("ok") {
            let _ = fs::remove_file(&dest);
            anyhow::bail!("Backup quick_check failed: {qc}");
        }
    }

    // Keep only the 5 most recent automatic `mnemosyne-YYYYMMDD-HHMMSS.db` backups
    // (never prune named manual safety backups like `mnemosyne-pre-*.db`).
    let mut files: Vec<PathBuf> = fs::read_dir(&bdir)?
        .filter_map(|e| e.ok().map(|x| x.path()))
        .filter(|p| {
            p.extension().and_then(|e| e.to_str()) == Some("db")
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("mnemosyne-20"))
                    .unwrap_or(false)
        })
        .collect();
    files.sort();
    while files.len() > 5 {
        if let Some(old) = files.first().cloned() {
            let _ = fs::remove_file(old);
            files.remove(0);
        }
    }
    Ok(dest)
}

/// Runs an automatic WAL-safe daily SQLite backup if no automatic backup (`mnemosyne-20*.db`)
/// exists within the last 24 hours. Returns `Ok(Some(path))` when a new backup is created.
pub fn maybe_run_daily_backup(cfg: &Config, db: &Database) -> Result<Option<PathBuf>> {
    if !cfg.db_path().exists() {
        return Ok(None);
    }
    let bdir = backups_dir(cfg);
    let max_age = Duration::from_secs(24 * 3600);
    let now_sys = std::time::SystemTime::now();

    let mut newest_age: Option<Duration> = None;
    if let Ok(entries) = fs::read_dir(&bdir) {
        for entry in entries.flatten() {
            let p = entry.path();
            let is_auto = p.extension().and_then(|e| e.to_str()) == Some("db")
                && p.file_name()
                    .and_then(|n| n.to_str())
                    .map(|n| n.starts_with("mnemosyne-20"))
                    .unwrap_or(false);
            if !is_auto {
                continue;
            }
            if let Ok(meta) = fs::metadata(&p) {
                if meta.len() == 0 {
                    continue;
                }
                if let Ok(modified) = meta.modified() {
                    if let Ok(age) = now_sys.duration_since(modified) {
                        if age < max_age {
                            // Verify candidate recent backup is a valid SQLite DB before skipping
                            let valid = rusqlite::Connection::open(&p)
                                .and_then(|c| c.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)))
                                .map(|qc| qc.eq_ignore_ascii_case("ok"))
                                .unwrap_or(false);
                            if !valid {
                                continue;
                            }
                        }
                        newest_age = Some(match newest_age {
                            Some(prev) => prev.min(age),
                            None => age,
                        });
                    }
                }
            }
        }
    }

    if newest_age.map(|age| age < max_age).unwrap_or(false) {
        return Ok(None);
    }

    let path = create_safe_db_backup(cfg, db)?;
    Ok(Some(path))
}

async fn probe_healthz(http: &reqwest::Client, health_url: &str) -> bool {
    match http.get(health_url).send().await {
        Ok(resp) if resp.status().is_success() => true,
        _ => false,
    }
}

async fn probe_healthz_with_retry(
    http: &reqwest::Client,
    health_url: &str,
    attempts: usize,
    delay: Duration,
) -> bool {
    for idx in 0..attempts {
        if probe_healthz(http, health_url).await {
            return true;
        }
        if idx + 1 < attempts {
            tokio::time::sleep(delay).await;
        }
    }
    false
}

/// Active watchdog tick: probes `GET /healthz`. If healthy, ensures a verified daily automatic
/// backup exists. If down/unhealthy, runs doctor, restarts LaunchAgent, re-checks, and notifies.
pub async fn run_watchdog_tick(cfg: &Config, db: &Database) -> Result<WatchdogState> {
    let now = Utc::now().to_rfc3339();
    let mut state = load_watchdog_state(cfg);
    state.last_check = Some(now.clone());

    let health_url = format!("http://{}:{}/healthz", cfg.host, cfg.port);
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()?;

    // Give a brief grace window on failure so a server mid-startup isn't needlessly killed.
    let probe_ok = probe_healthz_with_retry(&http, &health_url, 3, Duration::from_secs(3)).await;

    if probe_ok {
        state.consecutive_failures = 0;
        match maybe_run_daily_backup(cfg, db) {
            Ok(Some(_backup_path)) => {
                state.last_backup_at = Some(Utc::now().to_rfc3339());
                state.last_status = "healthy".to_string();
            }
            Ok(None) => {
                state.last_status = "healthy".to_string();
            }
            Err(e) => {
                state.last_status = "degraded".to_string();
                let err_msg = format!("Daily automatic backup failed: {e}");
                let mut alerts = load_active_alerts(cfg);
                if !alerts.contains(&err_msg) {
                    alerts.push(err_msg.clone());
                    let ap = alerts_path(cfg);
                    let _ = fs::create_dir_all(state_dir(cfg));
                    let _ = fs::write(
                        &ap,
                        serde_json::to_string_pretty(&alerts).unwrap_or_else(|_| "[]".into()),
                    );
                    enforce_file_mode_0600(&ap);
                }
                let _ = fs::create_dir_all(logs_dir(cfg));
                let dlog = logs_dir(cfg).join("doctor.log");
                let line = format!("[{}] trigger=watchdog_daily_backup status=error err={e}\n", Utc::now().to_rfc3339());
                let _ = fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&dlog)
                    .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()));
                enforce_file_mode_0600(&dlog);
                send_macos_notification(
                    "MNEMOSYNE — Backup Warning",
                    "Daily automatic backup failed",
                    &err_msg,
                );
            }
        }
        save_watchdog_state(cfg, &state);
        return Ok(state);
    }

    // Service is down or unhealthy!
    state.consecutive_failures += 1;
    state.last_status = "restarting".to_string();
    save_watchdog_state(cfg, &state);

    // 1. Run doctor with auto-fix before/during recovery
    let report = run_doctor(cfg, db, true, true, "watchdog_failure").await?;

    // 2. Restart LaunchAgent cleanly on macOS
    let restarted = restart_launchagent(cfg);
    state.total_restarts += 1;
    state.last_restart_at = Some(Utc::now().to_rfc3339());

    // 3. Poll /healthz across a 20s post-restart grace window (startup Doctor + mirror sync
    // can take ~7-10s under heavy post-boot load).
    tokio::time::sleep(Duration::from_secs(2)).await;
    let recovered = probe_healthz_with_retry(&http, &health_url, 10, Duration::from_secs(2)).await;

    if recovered && report.unresolved_errors.is_empty() {
        state.consecutive_failures = 0;
        state.last_status = "recovered".to_string();
    } else {
        state.last_status = "critical".to_string();
        let err_msg = if !recovered {
            format!(
                "Mnemosyne failed /healthz and did NOT recover after restart (launchctl ok: {restarted}). Memory writes are currently offline!"
            )
        } else {
            format!(
                "Mnemosyne restarted, but Doctor found unfixable issue(s): {}",
                report.unresolved_errors.join(" | ")
            )
        };
        let mut alerts = load_active_alerts(cfg);
        if !alerts.contains(&err_msg) {
            alerts.push(err_msg.clone());
            let ap = alerts_path(cfg);
            let _ = fs::create_dir_all(state_dir(cfg));
            let _ = fs::write(
                &ap,
                serde_json::to_string_pretty(&alerts).unwrap_or_else(|_| "[]".into()),
            );
            enforce_file_mode_0600(&ap);
        }
        send_macos_notification(
            "MNEMOSYNE DOWN — Action Required!",
            "Watchdog could not restore healthy state",
            &err_msg,
        );
    }

    save_watchdog_state(cfg, &state);
    Ok(state)
}

fn save_watchdog_state(cfg: &Config, state: &WatchdogState) {
    let sdir = state_dir(cfg);
    let _ = fs::create_dir_all(&sdir);
    enforce_dir_mode_0700(&sdir);
    let p = watchdog_state_path(cfg);
    let _ = fs::write(&p, serde_json::to_string_pretty(state).unwrap_or_default());
    enforce_file_mode_0600(&p);
}

#[cfg(target_os = "macos")]
fn restart_launchagent(cfg: &Config) -> bool {
    let label = cfg.service_label.trim();
    if label.is_empty() {
        return false;
    }
    let uid = Command::new("id")
        .arg("-u")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if uid.is_empty() {
        return false;
    }
    let target = format!("gui/{uid}/{label}");
    let kick = Command::new("launchctl")
        .args(["kickstart", "-k", &target])
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if kick {
        return true;
    }
    // If service wasn't bootstrapped yet, try bootstrapping plist
    if let Some(home) = dirs::home_dir() {
        let plist = home.join(format!("Library/LaunchAgents/{label}.plist"));
        if Path::new(&plist).exists() {
            return Command::new("launchctl")
                .args(["bootstrap", &format!("gui/{uid}"), plist.to_str().unwrap_or("")])
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
        }
    }
    false
}

#[cfg(not(target_os = "macos"))]
fn restart_launchagent(_cfg: &Config) -> bool {
    false
}

#[derive(Debug, Clone, Serialize)]
pub struct RestoreSummary {
    pub active_memories: i64,
    pub projects: i64,
    pub safety_backup_path: String,
}

/// Creates an on-demand WAL-safe SQLite snapshot via `VACUUM INTO`, validates it with
/// `PRAGMA quick_check`, compresses it as `.db.gz`, and returns `(filename, gz_bytes)`.
pub fn export_gzipped_backup(cfg: &Config, db: &Database) -> Result<(String, Vec<u8>)> {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    let bdir = backups_dir(cfg);
    fs::create_dir_all(&bdir)?;
    enforce_dir_mode_0700(&bdir);

    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    let filename = format!("mnemosyne-{stamp}.db.gz");
    let tmp_db = bdir.join(format!(".tmp-export-{}.db", uuid::Uuid::new_v4()));

    let res = (|| -> Result<Vec<u8>> {
        {
            let conn = db.lock();
            conn.execute("VACUUM INTO ?1", params![tmp_db.to_string_lossy().as_ref()])?;
        }
        enforce_file_mode_0600(&tmp_db);
        let qc: String = rusqlite::Connection::open_with_flags(
            &tmp_db,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?
        .query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if !qc.eq_ignore_ascii_case("ok") {
            anyhow::bail!("backup integrity check failed: {qc}");
        }
        let raw = fs::read(&tmp_db)?;
        let mut enc = GzEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&raw)?;
        Ok(enc.finish()?)
    })();

    let _ = fs::remove_file(&tmp_db);
    let gz_bytes = res?;
    Ok((filename, gz_bytes))
}

/// Validates an uploaded `.db` or `.db.gz` backup, takes a pre-restore safety snapshot,
/// and atomically restores into the live database using SQLite's Online Backup API.
pub fn restore_from_backup_bytes(
    cfg: &Config,
    db: &Database,
    raw_bytes: &[u8],
) -> Result<RestoreSummary> {
    use flate2::read::GzDecoder;
    use std::io::Read;

    const MAX_UPLOAD: usize = 100 * 1024 * 1024;
    const MAX_DECOMPRESSED: u64 = 250 * 1024 * 1024;

    if raw_bytes.is_empty() {
        anyhow::bail!("Uploaded backup file is empty.");
    }
    if raw_bytes.len() > MAX_UPLOAD {
        anyhow::bail!("Uploaded backup exceeds 100 MB limit.");
    }

    let bdir = backups_dir(cfg);
    fs::create_dir_all(&bdir)?;
    enforce_dir_mode_0700(&bdir);

    let tmp_db = bdir.join(format!(".tmp-restore-{}.db", uuid::Uuid::new_v4()));
    let res = (|| -> Result<RestoreSummary> {
        let is_gzip = raw_bytes.len() >= 2 && raw_bytes[0] == 0x1f && raw_bytes[1] == 0x8b;
        let db_bytes: Vec<u8> = if is_gzip {
            let mut dec = GzDecoder::new(raw_bytes).take(MAX_DECOMPRESSED + 1);
            let mut out = Vec::new();
            dec.read_to_end(&mut out)
                .map_err(|e| anyhow::anyhow!("Invalid gzip backup file: {e}"))?;
            if out.len() as u64 > MAX_DECOMPRESSED {
                anyhow::bail!("Decompressed backup exceeds 250 MB safety limit.");
            }
            out
        } else {
            raw_bytes.to_vec()
        };

        if db_bytes.len() < 16 || &db_bytes[..16] != b"SQLite format 3\0" {
            anyhow::bail!("Not a valid SQLite database (.db or .db.gz).");
        }

        fs::write(&tmp_db, &db_bytes)?;
        enforce_file_mode_0600(&tmp_db);

        // Validate candidate DB before touching live data
        let src_conn = rusqlite::Connection::open_with_flags(
            &tmp_db,
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        let qc: String = src_conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        if !qc.eq_ignore_ascii_case("ok") {
            anyhow::bail!("Backup file failed SQLite integrity check: {qc}");
        }
        for req_table in [
            "memories",
            "projects",
            "clients",
            "core_profile",
            "memories_fts",
            "system_state",
        ] {
            let exists: i64 = src_conn.query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                params![req_table],
                |r| r.get(0),
            )?;
            if exists == 0 {
                anyhow::bail!("Backup file is missing required Mnemosyne table '{req_table}'.");
            }
        }

        // Save an automatic pre-restore safety snapshot before overwriting live DB
        let safety_path = bdir.join(format!(
            "mnemosyne-pre-restore-{}.db",
            Utc::now().format("%Y%m%d-%H%M%S")
        ));
        {
            let mut dst_conn = db.lock();
            dst_conn.execute(
                "VACUUM INTO ?1",
                params![safety_path.to_string_lossy().as_ref()],
            )?;
            enforce_file_mode_0600(&safety_path);

            // Atomic WAL-safe online restore into the live connection
            {
                let backup = rusqlite::backup::Backup::new(&src_conn, &mut *dst_conn)?;
                backup.run_to_completion(200, Duration::from_millis(5), None)?;
            }

            // Ensure restored pre-v1.0.7 backups receive any new additive columns (e.g. hit_count)
            Database::ensure_migrations(&dst_conn)?;

            let post_qc: String = dst_conn.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
            if !post_qc.eq_ignore_ascii_case("ok") {
                anyhow::bail!("Post-restore integrity check failed: {post_qc}");
            }
            let active_memories: i64 = dst_conn.query_row(
                "SELECT COUNT(*) FROM memories WHERE status='active'",
                [],
                |r| r.get(0),
            )?;
            let projects: i64 =
                dst_conn.query_row("SELECT COUNT(*) FROM projects", [], |r| r.get(0))?;

            Ok(RestoreSummary {
                active_memories,
                projects,
                safety_backup_path: safety_path.to_string_lossy().to_string(),
            })
        }
    })();

    let _ = fs::remove_file(&tmp_db);
    res
}
