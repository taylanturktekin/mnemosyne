mod api;
mod config;
mod db;
mod domain;
mod service;

// Shared by MCP initialization and the generated offline protocol. Database
// contents remain data and cannot inject instructions into the protocol.
const CONTEXT_HANDOFF: &str = "Check context silently each turn. At ~60% usage (if hidden, ~20 substantial exchanges or several large outputs), or after a task/build step when history is no longer needed, use the next safe pause to refresh a brief, secret-free project HANDOFF.md (goal, decisions, verified state, next step, blockers). Preserve other notes. Suggest a fresh chat with a paste-ready prompt. If files are unavailable, give an inline handoff. Avoid repeated reminders.";

use anyhow::{anyhow, Result};
use clap::{Parser, Subcommand};
use config::Config;
use db::Database;
use service::doctor::{
    clear_running_lock, detect_unclean_shutdown, run_doctor, run_watchdog_tick, write_running_lock,
};
use service::extractor::extract_from_archive;
use service::importers;
use service::{CreateClientRequest, MnemosyneService, SearchParams};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "mnemosyne",
    version = env!("CARGO_PKG_VERSION"),
    about = "MNEMOSYNE — Universal Local-First Personal Memory Server (MCP + REST + Web UI + CLI)"
)]
struct Cli {
    /// Override live data directory (default: ~/.mnemosyne)
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Initialize ~/.mnemosyne, database, default owner token, and universal INSTRUCTIONS.md
    Init {
        /// Display name for the memory owner (written to config.toml and core profile)
        #[arg(long)]
        owner: Option<String>,
    },

    /// Start the local HTTP server (REST /v1/*, OpenAPI /openapi.json, MCP /mcp, Web UI /)
    Serve {
        #[arg(long)]
        host: Option<String>,
        #[arg(long)]
        port: Option<u16>,
    },

    /// Start MCP JSON-RPC 2.0 server over stdio (for Claude Desktop, Claude Code, Cursor, Codex, etc.)
    Mcp {
        /// Bearer token (or set MNEMOSYNE_TOKEN env var)
        #[arg(long)]
        token: Option<String>,
        /// Registered client name for trusted local stdio invocation
        #[arg(long)]
        client: Option<String>,
        /// Start session in Privacy Mode (no persistent writes or archiving)
        #[arg(long, default_value_t = false)]
        private: bool,
    },

    /// Show Mnemosyne service status, counts, and privacy state
    Status,

    /// Control global Privacy Mode kill-switch (on | off | status)
    Privacy {
        #[arg(default_value = "status")]
        mode: String,
    },

    /// Manage per-client access tokens & category ACLs
    Token {
        #[command(subcommand)]
        action: TokenAction,
    },

    /// Review pending memory approvals from the CLI
    Approve {
        #[command(subcommand)]
        action: ApproveAction,
    },

    /// Import historical conversations or personal notes (chatgpt | claude | jsonl | markdown | json)
    Import {
        /// Source type: chatgpt, claude, jsonl, markdown, json
        source: String,
        /// Path to export file (.json, .zip, .jsonl, .md) or folder
        path: PathBuf,
    },

    /// Run local Ollama distillation over unextracted archived conversations -> pending_approval
    Extract {
        #[arg(long)]
        conversation: Option<String>,
        #[arg(long, default_value_t = 5)]
        limit: usize,
        #[arg(long)]
        model: Option<String>,
    },

    /// Quick hybrid keyword + semantic search from the CLI
    Search {
        query: String,
        #[arg(long, default_value_t = 5)]
        limit: usize,
    },

    /// Regenerate ~/.mnemosyne/exports/ (INSTRUCTIONS.md, CORE_PROFILE.md, DIRECTORY.md, projects/*.md)
    SyncMirror,

    /// Backfill local Ollama vector embeddings for active memories (hybrid semantic search)
    Reindex {
        /// Re-embed all active memories even if an embedding already exists for the current model
        #[arg(long, default_value_t = false)]
        force: bool,
    },

    /// Run self-diagnostics and safe auto-repair; notify user on unfixable issues
    Doctor {
        /// Safely auto-repair fixable issues (missing dirs, FTS5 index drift, mirror files)
        #[arg(long, default_value_t = false)]
        auto_fix: bool,
        /// Send immediate macOS notification if unresolved errors or recovery occur
        #[arg(long, default_value_t = false)]
        notify: bool,
    },

    /// Active health probe: checks /healthz, runs doctor & restarts LaunchAgent if unhealthy
    Watchdog,

    /// Read-only memory audit: lists hot-and-stale, top-hit, cold prune candidates, and duplicates
    Audit {
        /// Minimum age in days since updated_at to flag a heavily-hit record as stale
        #[arg(long, default_value_t = 30)]
        stale_days: i64,
        /// Minimum age in days since updated_at to flag a 0-hit low-importance record as cold
        #[arg(long, default_value_t = 60)]
        cold_days: i64,
        /// Minimum bot hits to treat a record as hot for staleness review
        #[arg(long, default_value_t = 3)]
        min_hot_hits: i64,
        /// Emit raw JSON instead of human-readable summary
        #[arg(long, default_value_t = false)]
        json: bool,
    },
}

#[derive(Subcommand)]
enum TokenAction {
    Create {
        name: String,
        #[arg(long, default_value = "client")]
        role: String,
        #[arg(
            long,
            default_value = "identity,preferences,education,technology,projects,plans,interests"
        )]
        allow: String,
        #[arg(long, default_value = "finance,medical,people")]
        deny: String,
        #[arg(long, default_value_t = true)]
        auto_approve_explicit: bool,
    },
    List,
    Revoke {
        id_or_name: String,
    },
}

#[derive(Subcommand)]
enum ApproveAction {
    List,
    Accept { id: String },
    Reject { id: String },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let cfg = Config::load_or_default(cli.data_dir.as_deref())?;

    match cli.command {
        Commands::Init { owner } => {
            let mut init_cfg = cfg;
            if let Some(ref owner_name) = owner {
                let trimmed = owner_name.trim();
                if !trimmed.is_empty() {
                    init_cfg.owner = trimmed.to_string();
                }
            }
            init_cfg.save()?;
            let db = Database::open(&init_cfg.db_path())?;
            if let Some(ref owner_name) = owner {
                db.set_owner_name(owner_name)?;
            }
            let svc = MnemosyneService::new(init_cfg.clone(), db);

            let clients = svc.list_clients()?;
            if clients.is_empty() {
                let (owner_client, token) = svc.create_client(CreateClientRequest {
                    name: "owner-default".to_string(),
                    role: "owner".to_string(),
                    allowed_categories: vec!["*".to_string()],
                    denied_categories: vec![],
                    can_read: true,
                    can_write: true,
                    can_auto_approve_explicit: true,
                    can_delete: true,
                    can_read_archive: true,
                    can_write_archive: true,
                })?;
                println!("Initialized Mnemosyne at {}", init_cfg.data_dir.display());
                println!("Owner: {}", init_cfg.owner);
                println!("Database: {}", init_cfg.db_path().display());
                println!("Created owner client '{}' ({})", owner_client.name, owner_client.id);
                println!("Owner Bearer Token (save safely, shown once):\n  {token}");
            } else {
                println!(
                    "Mnemosyne already initialized at {} ({} client(s) configured).",
                    init_cfg.data_dir.display(),
                    clients.len()
                );
            }

            svc.sync_mirror()?;
            println!(
                "Universal AI Instructions synced to: {}",
                init_cfg.exports_dir().join("INSTRUCTIONS.md").display()
            );
        }

        Commands::Serve { host, port } => {
            tracing_subscriber::fmt()
                .with_env_filter(
                    tracing_subscriber::EnvFilter::try_from_default_env()
                        .unwrap_or_else(|_| "mnemosyne=info,axum=info".into()),
                )
                .init();

            let mut serve_cfg = cfg;
            if let Some(h) = host {
                serve_cfg.host = h;
            }
            if let Some(p) = port {
                serve_cfg.port = p;
            }
            serve_cfg.save()?;
            let db = Database::open(&serve_cfg.db_path())?;

            // Detect crash / unclean restart -> automatically run Doctor before serving
            if detect_unclean_shutdown(&serve_cfg) {
                eprintln!("[mnemosyne] Detected unclean previous shutdown — running Doctor auto-repair...");
                match run_doctor(&serve_cfg, &db, true, true, "startup_after_crash").await {
                    Ok(rep) => {
                        eprintln!(
                            "[mnemosyne] Startup Doctor completed: status={} unresolved={}",
                            rep.overall_status,
                            rep.unresolved_errors.len()
                        );
                    }
                    Err(e) => {
                        eprintln!("[mnemosyne] Startup Doctor failed: {e}");
                    }
                }
            } else {
                let _ = run_doctor(&serve_cfg, &db, true, false, "startup_normal").await;
            }

            write_running_lock(&serve_cfg);
            let svc = MnemosyneService::new(serve_cfg.clone(), db);
            let _ = svc.sync_mirror();

            let addr = format!("{}:{}", serve_cfg.host, serve_cfg.port);
            let listener = tokio::net::TcpListener::bind(&addr).await?;
            println!(
                "MNEMOSYNE v{} listening on http://{addr}",
                crate::domain::PROTOCOL_VERSION
            );
            println!("  Web UI:      http://{addr}/");
            println!("  Health:      http://{addr}/healthz");
            println!("  REST API:    http://{addr}/v1/*");
            println!("  OpenAPI:     http://{addr}/openapi.json");
            println!("  MCP (HTTP):  http://{addr}/mcp");
            println!(
                "  Mirror:      {}",
                serve_cfg.exports_dir().join("INSTRUCTIONS.md").display()
            );

            let shutdown_cfg = serve_cfg.clone();
            axum::serve(listener, api::build_router(svc))
                .with_graceful_shutdown(async move {
                    let ctrl_c = async {
                        let _ = tokio::signal::ctrl_c().await;
                    };
                    #[cfg(unix)]
                    let terminate = async {
                        if let Ok(mut sig) = tokio::signal::unix::signal(
                            tokio::signal::unix::SignalKind::terminate(),
                        ) {
                            sig.recv().await;
                        }
                    };
                    #[cfg(not(unix))]
                    let terminate = std::future::pending::<()>();
                    tokio::select! {
                        _ = ctrl_c => {},
                        _ = terminate => {},
                    }
                    clear_running_lock(&shutdown_cfg);
                })
                .await?;
            clear_running_lock(&serve_cfg);
        }

        Commands::Mcp {
            token,
            client,
            private,
        } => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);

            let tok = token.or_else(|| std::env::var("MNEMOSYNE_TOKEN").ok());
            let ctx = if let Some(t) = tok {
                svc.authenticate_token(&t, None, private)?
                    .ok_or_else(|| anyhow!("Invalid or revoked MNEMOSYNE_TOKEN"))?
            } else if let Some(ref cname) = client {
                svc.lookup_client_by_name(cname, private)?
                    .ok_or_else(|| anyhow!("Unknown or revoked client '{cname}'"))?
            } else {
                let mut owner = svc.owner_context();
                owner.session_private = private;
                owner
            };

            api::mcp::run_stdio_mcp(svc, ctx).await?;
        }

        Commands::Status => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);
            let ctx = svc.owner_context();
            let resp = svc.memory_status(&ctx);
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }

        Commands::Privacy { mode } => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);
            match mode.to_lowercase().as_str() {
                "on" | "true" | "1" => {
                    svc.set_global_privacy_mode(true)?;
                    println!("Global Privacy Mode: ON (all persistent writes & archiving paused)");
                }
                "off" | "false" | "0" => {
                    svc.set_global_privacy_mode(false)?;
                    println!("Global Privacy Mode: OFF");
                }
                _ => {
                    println!(
                        "Global Privacy Mode: {}",
                        if svc.is_global_privacy_mode() { "ON" } else { "OFF" }
                    );
                }
            }
        }

        Commands::Token { action } => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);
            match action {
                TokenAction::Create {
                    name,
                    role,
                    allow,
                    deny,
                    auto_approve_explicit,
                } => {
                    let allowed_categories = allow
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let denied_categories = deny
                        .split(',')
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .collect();
                    let is_owner = role == "owner";
                    let (summary, token) = svc.create_client(CreateClientRequest {
                        name,
                        role,
                        allowed_categories,
                        denied_categories,
                        can_read: true,
                        can_write: true,
                        can_auto_approve_explicit: auto_approve_explicit,
                        can_delete: is_owner,
                        can_read_archive: true,
                        can_write_archive: true,
                    })?;
                    println!("{}", serde_json::to_string_pretty(&summary)?);
                    println!("\nBearer Token (shown once):\n  {token}");
                }
                TokenAction::List => {
                    println!("{}", serde_json::to_string_pretty(&svc.list_clients()?)?);
                }
                TokenAction::Revoke { id_or_name } => {
                    if svc.revoke_client(&id_or_name)? {
                        println!("Revoked client '{id_or_name}'.");
                    } else {
                        println!("Client '{id_or_name}' not found or already revoked.");
                    }
                }
            }
        }

        Commands::Approve { action } => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);
            match action {
                ApproveAction::List => {
                    let pending = svc.list_memories_by_status(Some("pending_approval"), 50)?;
                    println!("{}", serde_json::to_string_pretty(&pending)?);
                }
                ApproveAction::Accept { id } => {
                    let rec = svc.approve_memory(&id).await?;
                    println!("Approved {}: {}", rec.id, rec.content);
                }
                ApproveAction::Reject { id } => {
                    if svc.reject_memory(&id)? {
                        println!("Rejected {id}");
                    } else {
                        println!("Memory {id} not found.");
                    }
                }
            }
        }

        Commands::Import { source, path } => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);
            let ctx = svc.owner_context();
            let report = match source.to_lowercase().as_str() {
                "chatgpt" => importers::import_chatgpt(&svc, &ctx, &path)?,
                "claude" => importers::import_claude(&svc, &ctx, &path)?,
                "orca" | "antigravity" | "jsonl" => {
                    importers::import_jsonl_transcripts(&svc, &ctx, &path, &source)?
                }
                "markdown" | "notes" | "md" => importers::import_markdown_notes(&svc, &ctx, &path)?,
                "json" => importers::import_json_memories(&svc, &ctx, &path).await?,
                other => {
                    return Err(anyhow!(
                        "Unsupported source '{other}'. Use: chatgpt, claude, jsonl, markdown, json"
                    ));
                }
            };
            println!("{}", serde_json::to_string_pretty(&report)?);
        }

        Commands::Extract {
            conversation,
            limit,
            model,
        } => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);
            let report =
                extract_from_archive(&svc, conversation.as_deref(), limit, model.as_deref())
                    .await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }

        Commands::Search { query, limit } => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);
            let ctx = svc.owner_context();
            let resp = svc
                .memory_search_opts(
                    &ctx,
                    SearchParams {
                        query,
                        categories: vec![],
                        limit,
                        max_tokens: Some(1200),
                        include_historical: false,
                        date_from: None,
                        date_to: None,
                    },
                    false,
                )
                .await;
            println!("{}", serde_json::to_string_pretty(&resp)?);
        }

        Commands::SyncMirror => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg.clone(), db);
            svc.sync_mirror()?;
            println!("Synced Markdown mirror in {}", cfg.exports_dir().display());
        }

        Commands::Doctor { auto_fix, notify } => {
            let db = Database::open(&cfg.db_path())?;
            let report = run_doctor(&cfg, &db, auto_fix, notify, "cli_manual").await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
            if !report.unresolved_errors.is_empty() {
                std::process::exit(1);
            }
        }

        Commands::Watchdog => {
            let db = Database::open(&cfg.db_path())?;
            let state = run_watchdog_tick(&cfg, &db).await?;
            println!("{}", serde_json::to_string_pretty(&state)?);
        }

        Commands::Audit {
            stale_days,
            cold_days,
            min_hot_hits,
            json,
        } => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);
            let report = svc.audit_memories(stale_days, cold_days, min_hot_hits)?;
            if json {
                println!("{}", serde_json::to_string_pretty(&report)?);
            } else {
                let s = &report["summary"];
                println!(
                    "Mnemosyne Read-Only Audit — {} active ({} with hits, {} never hit, {} total bot hits, {} pending)",
                    s["active_memories"],
                    s["memories_with_hits"],
                    s["memories_never_hit"],
                    s["total_bot_hits"],
                    s["pending_approval"]
                );

                let hot_stale = report["hot_and_stale"].as_array().cloned().unwrap_or_default();
                println!(
                    "\n[1] Hot & Stale (hits >= {}, updated > {}d ago — verify freshness): {}",
                    min_hot_hits,
                    stale_days,
                    hot_stale.len()
                );
                for item in &hot_stale {
                    println!(
                        "  - {} | {} hits | upd {} | imp {} | [{}] {}",
                        item["id"].as_str().unwrap_or(""),
                        item["hit_count"],
                        item["updated_at"].as_str().unwrap_or("").get(..10).unwrap_or(""),
                        item["importance"],
                        item["category"].as_str().unwrap_or(""),
                        item["preview"].as_str().unwrap_or("")
                    );
                }

                let top_hit = report["top_hit"].as_array().cloned().unwrap_or_default();
                println!("\n[2] Top Bot-Hit Memories: {}", top_hit.len());
                for item in &top_hit {
                    println!(
                        "  - {} | {} hits (last: {}) | upd {} | [{}] {}",
                        item["id"].as_str().unwrap_or(""),
                        item["hit_count"],
                        item["last_hit_by"].as_str().unwrap_or("-"),
                        item["updated_at"].as_str().unwrap_or("").get(..10).unwrap_or(""),
                        item["category"].as_str().unwrap_or(""),
                        item["preview"].as_str().unwrap_or("")
                    );
                }

                let cold = report["cold_prune_candidates"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                println!(
                    "\n[3] Cold Prune Candidates (0 hits, > {}d old, imp <= 6; imp >= 7 protected): {}",
                    cold_days,
                    cold.len()
                );
                for item in &cold {
                    println!(
                        "  - {} | imp {} | upd {} | [{}] {}",
                        item["id"].as_str().unwrap_or(""),
                        item["importance"],
                        item["updated_at"].as_str().unwrap_or("").get(..10).unwrap_or(""),
                        item["category"].as_str().unwrap_or(""),
                        item["preview"].as_str().unwrap_or("")
                    );
                }

                let dups = report["potential_duplicates"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                println!(
                    "\n[4] Potential Duplicates (embedding cosine >= 0.85): {}",
                    dups.len()
                );
                for pair in &dups {
                    println!(
                        "  - sim={} | {} <-> {}",
                        pair["similarity"],
                        pair["a"]["id"].as_str().unwrap_or(""),
                        pair["b"]["id"].as_str().unwrap_or("")
                    );
                }
                println!("\n{}", report["note"].as_str().unwrap_or(""));
            }
        }

        Commands::Reindex { force } => {
            let db = Database::open(&cfg.db_path())?;
            let svc = MnemosyneService::new(cfg, db);
            let report = svc.reindex_embeddings(force).await?;
            println!("{}", serde_json::to_string_pretty(&report)?);
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::OpStatus;
    use crate::service::{
        ArchiveIngestParams, ArchiveSearchParams, ArchiveTurnInput, ForgetParams, ProjectQuery,
        ProjectUpsertParams, SaveParams, UpdateParams,
    };
    use serde_json::json;

    fn test_service() -> (tempfile::TempDir, MnemosyneService) {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::default();
        cfg.data_dir = dir.path().to_path_buf();
        cfg.ollama.enabled = false; // Deterministic offline unit tests
        cfg.save().unwrap();
        let db = Database::open(&cfg.db_path()).unwrap();
        (dir, MnemosyneService::new(cfg, db))
    }

    #[tokio::test]
    async fn full_protocol_lifecycle_and_guardrails() {
        let (_dir, svc) = test_service();
        let owner = svc.owner_context();

        // 1. Save bilingual memories + verify secret blocking
        let secret_attempt = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "technology".into(),
                    memory_type: "fact".into(),
                    content: "OpenAI key is sk-proj-1234567890abcdefghijklmnop".into(),
                    source: "explicit_user_statement".into(),
                    importance: 8,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(secret_attempt.status, OpStatus::PermissionDenied);

        let saved = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "technology.devices".into(),
                    memory_type: "fact".into(),
                    content: "Alex şu an Linux iş istasyonu ve 8 GB tablet bilgisayar kullanıyor.".into(),
                    source: "explicit_user_statement".into(),
                    importance: 8,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(saved.status, OpStatus::Ok);
        let mem = saved.results.unwrap();

        // 2. Turkish diacritic-insensitive search ("bilgisayar" / "su an" / "tablet")
        let found = svc
            .memory_search(
                &owner,
                SearchParams {
                    query: "tablet bilgisayar".into(),
                    categories: vec!["technology".into()],
                    limit: 3,
                    max_tokens: Some(300),
                    include_historical: false,
                    date_from: None,
                    date_to: None,
                },
            )
            .await;
        assert_eq!(found.status, OpStatus::Ok);
        assert_eq!(found.results.unwrap().len(), 1);

        // 3. Optimistic locking conflict & versioned update
        let conflict = svc
            .memory_update(
                &owner,
                UpdateParams {
                    id: mem.id.clone(),
                    expected_version: 99,
                    content: "Wrong version".into(),
                    reason: "test".into(),
                    preserve_history: true,
                    valid_from: None,
                },
            )
            .await;
        assert_eq!(conflict.status, OpStatus::Conflict);

        let updated = svc
            .memory_update(
                &owner,
                UpdateParams {
                    id: mem.id.clone(),
                    expected_version: 1,
                    content: "Alex Linux iş istasyonu ve 8 GB RAM'li tablet bilgisayar kullanıyor.".into(),
                    reason: "Added RAM detail".into(),
                    preserve_history: true,
                    valid_from: None,
                },
            )
            .await;
        assert_eq!(updated.status, OpStatus::Ok);
        assert_eq!(updated.results.unwrap().version, 2);

        // 4. Scoped client ACLs (finance.investments blocked for standard client)
        let _inv = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "finance.investments".into(),
                    memory_type: "fact".into(),
                    content: "Alex invests in index ETFs and bonds.".into(),
                    source: "explicit_user_statement".into(),
                    importance: 8,
                    visibility: "restricted".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;

        let (_client_info, token) = svc
            .create_client(CreateClientRequest {
                name: "coding-assistant".into(),
                role: "client".into(),
                allowed_categories: vec!["technology".into(), "projects".into()],
                denied_categories: vec!["finance".into()],
                can_read: true,
                can_write: true,
                can_auto_approve_explicit: false,
                can_delete: false,
                can_read_archive: true,
                can_write_archive: true,
            })
            .unwrap();
        let scoped_ctx = svc.authenticate_token(&token, None, false).unwrap().unwrap();
        let blocked_search = svc
            .memory_search(
                &scoped_ctx,
                SearchParams {
                    query: "index ETFs".into(),
                    categories: vec![],
                    limit: 5,
                    max_tokens: Some(400),
                    include_historical: false,
                    date_from: None,
                    date_to: None,
                },
            )
            .await;
        assert_eq!(blocked_search.status, OpStatus::Empty);

        // Unapproved write from non-auto-approve client goes to pending_approval
        let pending_write = svc
            .memory_save(
                &scoped_ctx,
                SaveParams {
                    category: "technology".into(),
                    memory_type: "preference".into(),
                    content: "Alex likes Rust for fast local daemons.".into(),
                    source: "assistant_inference".into(),
                    importance: 7,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(pending_write.status, OpStatus::PendingApproval);

        // 5. Privacy mode blocks writes completely
        svc.set_global_privacy_mode(true).unwrap();
        let priv_save = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "technology".into(),
                    memory_type: "fact".into(),
                    content: "Should not be stored".into(),
                    source: "explicit_user_statement".into(),
                    importance: 5,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(priv_save.status, OpStatus::PermissionDenied);
        svc.set_global_privacy_mode(false).unwrap();

        // 6. Project upsert + fuzzy lookup + Markdown mirror check
        let proj = svc.memory_upsert_project(
            &owner,
            ProjectUpsertParams {
                name: "Project-Atlas".into(),
                slug: None,
                objective: Some("Voice-enabled local assistant app".into()),
                current_status: Some("Audio stream timeout fixed; migrating memory to Mnemosyne.".into()),
                latest_decisions: Some(vec!["Use Mnemosyne REST API".into()]),
                pending_tasks: Some(vec!["Connect Bearer token".into()]),
                handoff_path: None,
                visibility: Some("shared".into()),
                expected_version: None,
            },
        );
        assert_eq!(proj.status, OpStatus::Ok);

        let fuzzy_proj = svc.memory_get_project(
            &owner,
            ProjectQuery {
                project: "voice assistant atlas".into(),
                include: vec!["objective".into(), "current_status".into()],
                max_tokens: Some(700),
            },
        );
        assert_eq!(fuzzy_proj.status, OpStatus::Ok);
        assert!(svc.cfg.exports_dir().join("INSTRUCTIONS.md").exists());
        assert!(svc.cfg.exports_dir().join("projects/project-atlas.md").exists());

        // 7. Archive ingest + secret redaction + search
        let ing = svc.memory_archive_ingest(
            &owner,
            ArchiveIngestParams {
                source_app: "jsonl-import".into(),
                external_id: Some("sess-1".into()),
                title: Some("Voice debugging".into()),
                started_at: Some("2026-12-15T10:00:00Z".into()),
                visibility: Some("shared".into()),
                messages: vec![
                    ArchiveTurnInput {
                        role: "user".into(),
                        content: "Audio stream connection timeout happened again.".into(),
                        timestamp: Some("2026-12-15T10:01:00Z".into()),
                    },
                    ArchiveTurnInput {
                        role: "user".into(),
                        content: "password: VerySecretPassword123".into(),
                        timestamp: Some("2026-12-15T10:02:00Z".into()),
                    },
                ],
            },
        );
        assert_eq!(ing.status, OpStatus::Ok);
        assert_eq!(ing.results.unwrap()["redacted_secret_messages"], 1);

        let arch_hits = svc.memory_search_archive(
            &owner,
            ArchiveSearchParams {
                query: "Audio stream timeout".into(),
                date_from: Some("2026-12-01".into()),
                date_to: Some("2026-12-20".into()),
                source_app: None,
                limit: 3,
                max_tokens: Some(600),
            },
        );
        assert_eq!(arch_hits.status, OpStatus::Ok);
        assert_eq!(arch_hits.results.unwrap().len(), 1);

        // 8. Cascading forget
        let fgt = svc.memory_forget_request(
            &owner,
            ForgetParams {
                id: mem.id.clone(),
                reason: "Explicit user request".into(),
            },
        );
        assert_eq!(fgt.status, OpStatus::Ok);
        assert_eq!(svc.memory_get(&owner, &mem.id).status, OpStatus::Empty);

        // 9. MCP JSON-RPC initialize + tools/list + tools/call
        let init_resp = api::mcp::handle_mcp_request(
            &svc,
            &owner,
            json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        )
        .await
        .unwrap();
        assert_eq!(init_resp["result"]["serverInfo"]["name"], "mnemosyne");

        let tools_resp = api::mcp::handle_mcp_request(
            &svc,
            &owner,
            json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
        )
        .await
        .unwrap();
        assert_eq!(tools_resp["result"]["tools"].as_array().unwrap().len(), 16);

        let list_proj_resp = api::mcp::handle_mcp_request(
            &svc,
            &owner,
            json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"memory_list_projects","arguments":{"status_filter":"all"}}}),
        )
        .await
        .unwrap();
        let list_text = list_proj_resp["result"]["content"][0]["text"].as_str().unwrap();
        assert!(list_text.contains("\"status\": \"ok\""));
    }

    #[tokio::test]
    async fn doctor_detects_and_repairs_fts_and_mirror() {
        let (_dir, svc) = test_service();
        let owner = svc.owner_context();

        // Save a memory and then deliberately corrupt FTS5 & delete INSTRUCTIONS.md
        let saved = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "technology".into(),
                    memory_type: "fact".into(),
                    content: "Alex tests self-healing FTS5 index repair.".into(),
                    source: "explicit_user_statement".into(),
                    importance: 7,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(saved.status, OpStatus::Ok);

        {
            let conn = svc.db.lock();
            conn.execute("DELETE FROM memories_fts", []).unwrap();
        }
        let _ = std::fs::remove_file(svc.cfg.exports_dir().join("INSTRUCTIONS.md"));

        // Run Doctor with auto-fix (notify=false in unit test)
        let rep = run_doctor(&svc.cfg, &svc.db, true, false, "test_repair")
            .await
            .unwrap();
        assert_eq!(rep.overall_status, "healed");
        assert!(rep.unresolved_errors.is_empty());
        assert!(svc.cfg.exports_dir().join("INSTRUCTIONS.md").exists());

        // Verify search works again immediately after FTS5 auto-rebuild
        let found = svc
            .memory_search(
                &owner,
                SearchParams {
                    query: "self-healing FTS5".into(),
                    categories: vec![],
                    limit: 3,
                    max_tokens: Some(300),
                    include_historical: false,
                    date_from: None,
                    date_to: None,
                },
            )
            .await;
        assert_eq!(found.status, OpStatus::Ok);
        assert_eq!(found.results.unwrap().len(), 1);

        // Quick healthz check passes cleanly
        let (healthy, _payload) = service::doctor::quick_health_check(&svc.cfg, &svc.db);
        assert!(healthy);

        // Verify action_events captured the saved memory
        let actions = svc.list_action_events(20, None).unwrap();
        assert!(!actions.is_empty());
        assert_eq!(actions[0].action_type, "memory_added");
        assert!(actions[0].summary.contains("added new memory entry"));
        assert!(actions[0].after_json.is_some());
    }

    #[tokio::test]
    async fn hardening_p0_p1_p2_guarantees() {
        use axum::body::Body;
        use axum::http::{Request, StatusCode};
        use tower::ServiceExt;

        let (_dir, svc) = test_service();
        let owner = svc.owner_context();

        // Create a standard trusted client (`allow=["*"]`, `can_auto_approve_explicit=true`)
        let (_c, tok) = svc
            .create_client(CreateClientRequest {
                name: "codex-test".into(),
                role: "client".into(),
                allowed_categories: vec!["*".into()],
                denied_categories: vec![],
                can_read: true,
                can_write: true,
                can_auto_approve_explicit: true,
                can_delete: false,
                can_read_archive: true,
                can_write_archive: true,
            })
            .unwrap();
        let client_ctx = svc.authenticate_token(&tok, None, false).unwrap().unwrap();

        // 1. P0-04: Restricted project visibility is preserved when omitted, and non-owner cannot downgrade
        let p1 = svc.memory_upsert_project(
            &owner,
            ProjectUpsertParams {
                name: "Secret-Alpha".into(),
                slug: None,
                objective: Some("Confidential alpha project".into()),
                current_status: Some("[ACTIVE] Running privately".into()),
                latest_decisions: Some(vec!["Keep off exports".into()]),
                pending_tasks: Some(vec!["Step 1".into()]),
                handoff_path: None,
                visibility: Some("restricted".into()),
                expected_version: None,
            },
        );
        assert_eq!(p1.status, OpStatus::Ok);
        assert_eq!(p1.results.as_ref().unwrap().visibility, "restricted");

        // Update status WITHOUT specifying visibility -> must stay restricted!
        let p2 = svc.memory_upsert_project(
            &client_ctx,
            ProjectUpsertParams {
                name: "Secret-Alpha".into(),
                slug: Some("secret-alpha".into()),
                objective: None,
                current_status: Some("[ACTIVE] Updated status".into()),
                latest_decisions: None,
                pending_tasks: None,
                handoff_path: None,
                visibility: None,
                expected_version: Some(1),
            },
        );
        assert_eq!(p2.status, OpStatus::Ok);
        assert_eq!(p2.results.as_ref().unwrap().visibility, "restricted");
        assert_eq!(p2.results.as_ref().unwrap().version, 2);

        // Stale expected_version must return Conflict (P1-06)
        let p_conflict = svc.memory_upsert_project(
            &client_ctx,
            ProjectUpsertParams {
                name: "Secret-Alpha".into(),
                slug: Some("secret-alpha".into()),
                objective: None,
                current_status: Some("Stale write".into()),
                latest_decisions: None,
                pending_tasks: None,
                handoff_path: None,
                visibility: None,
                expected_version: Some(1),
            },
        );
        assert_eq!(p_conflict.status, OpStatus::Conflict);

        // Omitting expected_version on an existing project from non-owner client must also return Conflict (P1-06)
        let p_missing_ver = svc.memory_upsert_project(
            &client_ctx,
            ProjectUpsertParams {
                name: "Secret-Alpha".into(),
                slug: Some("secret-alpha".into()),
                objective: None,
                current_status: Some("Unversioned overwrite".into()),
                latest_decisions: None,
                pending_tasks: None,
                handoff_path: None,
                visibility: None,
                expected_version: None,
            },
        );
        assert_eq!(p_missing_ver.status, OpStatus::Conflict);

        // Non-owner attempting to downgrade restricted -> shared must fail
        let p_downgrade = svc.memory_upsert_project(
            &client_ctx,
            ProjectUpsertParams {
                name: "Secret-Alpha".into(),
                slug: Some("secret-alpha".into()),
                objective: None,
                current_status: None,
                latest_decisions: None,
                pending_tasks: None,
                handoff_path: None,
                visibility: Some("shared".into()),
                expected_version: Some(2),
            },
        );
        assert_eq!(p_downgrade.status, OpStatus::PermissionDenied);

        // Restricted project must NOT appear in exports/projects/ or DIRECTORY.md (P2)
        svc.sync_mirror().unwrap();
        assert!(!svc.cfg.exports_dir().join("projects/secret-alpha.md").exists());
        let dir_md = std::fs::read_to_string(svc.cfg.exports_dir().join("DIRECTORY.md")).unwrap();
        assert!(!dir_md.contains("secret-alpha"));

        // memory_get_project returns `visibility` and trims to tight token budget
        let got_p = svc.memory_get_project(
            &owner,
            ProjectQuery {
                project: "secret-alpha".into(),
                include: vec![],
                max_tokens: Some(45),
            },
        );
        assert_eq!(got_p.status, OpStatus::Ok);
        assert_eq!(got_p.results.as_ref().unwrap()["visibility"], "restricted");
        assert!(got_p.has_more);

        // 2. P0-03: Cascading delete scrubs action_events completely
        let sensitive_text = "ULTRA_SENSITIVE_FORGET_TOKEN_9981";
        let s = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "identity".into(),
                    memory_type: "fact".into(),
                    content: sensitive_text.into(),
                    source: "explicit_user_statement".into(),
                    importance: 8,
                    visibility: "restricted".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        let del_id = s.results.unwrap().id;
        // Update once with a reason, then verify forget scrubs BOTH content AND reason!
        let _ = svc
            .memory_update(
                &owner,
                UpdateParams {
                    id: del_id.clone(),
                    expected_version: 1,
                    content: sensitive_text.into(),
                    reason: "REASON_MUST_BE_SCRUBBED_7741".into(),
                    preserve_history: true,
                    valid_from: None,
                },
            )
            .await;
        let fgt = svc.memory_forget_request(
            &owner,
            ForgetParams {
                id: del_id.clone(),
                reason: "FORGET_REASON_ECHO_8821".into(),
            },
        );
        assert_eq!(fgt.status, OpStatus::Ok);
        assert_eq!(fgt.results.unwrap().reason, "forgotten_by_owner");
        let events = svc.list_action_events(50, None).unwrap();
        for ev in &events {
            if ev.record_id.as_deref() == Some(del_id.as_str()) {
                assert!(!ev.summary.contains(sensitive_text));
                assert!(ev.before_json.is_none());
                assert!(ev.after_json.is_none());
                if ev.action_type != "memory_deleted" {
                    assert!(ev.reason.is_none());
                } else {
                    assert_eq!(ev.reason.as_deref(), Some("forgotten_by_owner"));
                }
            }
        }
        // Verify multiple forget requests (rejected + pending + approved) for the SAME memory all get scrubbed (P1-4.2)
        let multi_id = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "identity".into(),
                    memory_type: "fact".into(),
                    content: "MultiForgetTarget_7731".into(),
                    source: "explicit_user_statement".into(),
                    importance: 6,
                    visibility: "restricted".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await
            .results
            .unwrap()
            .id;
        let fr1 = svc
            .memory_forget_request(
                &client_ctx,
                ForgetParams {
                    id: multi_id.clone(),
                    reason: "REJECTED_REASON_ECHO_111".into(),
                },
            )
            .results
            .unwrap();
        svc.resolve_forget_request(&fr1.id, false).unwrap();
        let fr2 = svc
            .memory_forget_request(
                &client_ctx,
                ForgetParams {
                    id: multi_id.clone(),
                    reason: "APPROVED_REASON_ECHO_222".into(),
                },
            )
            .results
            .unwrap();
        let _fr3 = svc
            .memory_forget_request(
                &client_ctx,
                ForgetParams {
                    id: multi_id.clone(),
                    reason: "PENDING_REASON_ECHO_333".into(),
                },
            )
            .results
            .unwrap();
        svc.resolve_forget_request(&fr2.id, true).unwrap();
        for fr in svc.list_forget_requests().unwrap() {
            if fr.memory_id == multi_id {
                assert_eq!(fr.reason, "forgotten_by_owner");
                assert_ne!(fr.status, "pending");
            }
        }

        // Verify forget_requests table also scrubbed the free-text forget reason
        for fr in svc.list_forget_requests().unwrap() {
            if fr.memory_id == del_id {
                assert_eq!(fr.reason, "forgotten_by_owner");
            }
        }

        // 3. P1-07: Default `source` on SaveParams is `assistant_inference` -> pending_approval
        let default_save_params: SaveParams = serde_json::from_value(json!({
            "category": "preferences.work",
            "content": "Inferred preference without explicit source"
        }))
        .unwrap();
        assert_eq!(default_save_params.source, "assistant_inference");
        let pending_res = svc.memory_save(&client_ctx, default_save_params).await;
        assert_eq!(pending_res.status, OpStatus::PendingApproval);

        // 4. P1-09: Secret detection across project & working memory fields
        let proj_secret = svc.memory_upsert_project(
            &owner,
            ProjectUpsertParams {
                name: "Clean-Proj".into(),
                slug: None,
                objective: Some("Normal objective".into()),
                current_status: Some("[PARKED] Parked test project".into()),
                latest_decisions: Some(vec!["Use key sk-1234567890abcdefghijklmnopqrstuv".into()]),
                pending_tasks: None,
                handoff_path: None,
                visibility: Some("shared".into()),
                expected_version: None,
            },
        );
        assert_eq!(proj_secret.status, OpStatus::PermissionDenied);

        let work_secret = svc.memory_update_working(
            &owner,
            crate::service::WorkingUpdateParams {
                scope: "global".into(),
                active_objectives: Some(vec!["password: MyTopSecretPassword999".into()]),
                recent_context: Some("Safe context".into()),
                unresolved_questions: None,
            },
        );
        assert_eq!(work_secret.status, OpStatus::PermissionDenied);

        // Secret detection on archive title & update/forget reason (P1-09)
        let title_secret = svc.memory_archive_ingest(
            &owner,
            ArchiveIngestParams {
                source_app: "codex".into(),
                external_id: Some("secret-title-test".into()),
                title: Some("password: SecretTitlePass999".into()),
                started_at: None,
                visibility: Some("shared".into()),
                messages: vec![ArchiveTurnInput {
                    role: "user".into(),
                    content: "Hello".into(),
                    timestamp: None,
                }],
            },
        );
        assert_eq!(title_secret.status, OpStatus::PermissionDenied);

        // 5. P2: CORE_PROFILE.md AND INSTRUCTIONS.md exclude [PARKED] projects
        let parked_ok = svc.memory_upsert_project(
            &owner,
            ProjectUpsertParams {
                name: "Old-Parked-Proj".into(),
                slug: None,
                objective: Some("Parked experiment".into()),
                current_status: Some("[PARKED] Stopped".into()),
                latest_decisions: None,
                pending_tasks: None,
                handoff_path: None,
                visibility: Some("shared".into()),
                expected_version: None,
            },
        );
        assert_eq!(parked_ok.status, OpStatus::Ok);
        svc.sync_mirror().unwrap();
        let core_md = std::fs::read_to_string(svc.cfg.exports_dir().join("CORE_PROFILE.md")).unwrap();
        assert!(!core_md.contains("Old-Parked-Proj"));
        let instr_md = std::fs::read_to_string(svc.cfg.exports_dir().join("INSTRUCTIONS.md")).unwrap();
        assert!(!instr_md.contains("Old-Parked-Proj"));

        // 6. P2: include_historical searches prior memory_versions
        let v1_mem = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "technology.devices".into(),
                    memory_type: "fact".into(),
                    content: "Alex's old laptop was LegacyBook-100.".into(),
                    source: "explicit_user_statement".into(),
                    importance: 7,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await
            .results
            .unwrap();
        let v2_mem = svc
            .memory_update(
                &owner,
                UpdateParams {
                    id: v1_mem.id.clone(),
                    expected_version: 1,
                    content: "Alex's current laptop is DevBook Pro.".into(),
                    reason: "Upgraded laptop".into(),
                    preserve_history: true,
                    valid_from: None,
                },
            )
            .await;
        assert_eq!(v2_mem.status, OpStatus::Ok);
        let hist_hits = svc
            .memory_search(
                &owner,
                SearchParams {
                    query: "LegacyBook-100".into(),
                    categories: vec![],
                    limit: 5,
                    max_tokens: Some(800),
                    include_historical: true,
                    date_from: None,
                    date_to: None,
                },
            )
            .await;
        assert_eq!(hist_hits.status, OpStatus::Ok);
        assert!(hist_hits
            .results
            .unwrap()
            .iter()
            .any(|r| r.content.contains("LegacyBook-100")));

        // Secret detection on update reason & forget reason (P1-09)
        let bad_reason = svc
            .memory_update(
                &owner,
                UpdateParams {
                    id: v1_mem.id.clone(),
                    expected_version: 2,
                    content: "Normal update content".into(),
                    reason: "password: SecretReasonPass123".into(),
                    preserve_history: true,
                    valid_from: None,
                },
            )
            .await;
        assert_eq!(bad_reason.status, OpStatus::PermissionDenied);

        // P2: Single oversized search result is trimmed to tight max_tokens budget
        let long_mem = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "technology".into(),
                    memory_type: "fact".into(),
                    content: format!("OversizedBudgetSentinel {}", "detail ".repeat(140)),
                    source: "explicit_user_statement".into(),
                    importance: 6,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(long_mem.status, OpStatus::Ok);
        let tight_search = svc
            .memory_search(
                &owner,
                SearchParams {
                    query: "OversizedBudgetSentinel".into(),
                    categories: vec![],
                    limit: 3,
                    max_tokens: Some(60),
                    include_historical: false,
                    date_from: None,
                    date_to: None,
                },
            )
            .await;
        assert_eq!(tight_search.status, OpStatus::Ok);
        assert!(tight_search.has_more);
        assert!(tight_search.estimated_tokens <= 60);

        // Very low budgets (30 / 15 tokens) must still obey limit or return BudgetExceeded (P2-5.1)
        let tiny_search_30 = svc
            .memory_search(
                &owner,
                SearchParams {
                    query: "OversizedBudgetSentinel".into(),
                    categories: vec![],
                    limit: 3,
                    max_tokens: Some(30),
                    include_historical: false,
                    date_from: None,
                    date_to: None,
                },
            )
            .await;
        assert!(tiny_search_30.estimated_tokens <= 30);
        assert!(tiny_search_30.has_more);

        let tiny_search_15 = svc
            .memory_search(
                &owner,
                SearchParams {
                    query: "OversizedBudgetSentinel".into(),
                    categories: vec![],
                    limit: 3,
                    max_tokens: Some(15),
                    include_historical: false,
                    date_from: None,
                    date_to: None,
                },
            )
            .await;
        assert_eq!(tiny_search_15.status, OpStatus::BudgetExceeded);
        assert_eq!(tiny_search_15.estimated_tokens, 0);

        // Archive search first-hit token budget enforcement (P2-5.2)
        let long_arch = svc.memory_archive_ingest(
            &owner,
            ArchiveIngestParams {
                source_app: "codex".into(),
                external_id: Some("long-arch-budget-test".into()),
                title: Some("Long Archive Budget".into()),
                started_at: Some("2026-12-23T12:00:00Z".into()),
                visibility: Some("shared".into()),
                messages: vec![ArchiveTurnInput {
                    role: "user".into(),
                    content: format!("ArchiveBudgetSentinel {}", "passage ".repeat(160)),
                    timestamp: Some("2026-12-23T12:00:00Z".into()),
                }],
            },
        );
        assert_eq!(long_arch.status, OpStatus::Ok);
        let tight_arch = svc.memory_search_archive(
            &owner,
            ArchiveSearchParams {
                query: "ArchiveBudgetSentinel".into(),
                date_from: None,
                date_to: None,
                source_app: None,
                limit: 3,
                max_tokens: Some(60),
            },
        );
        assert_eq!(tight_arch.status, OpStatus::Ok);
        assert!(tight_arch.has_more);
        assert!(tight_arch.estimated_tokens <= 60);

        // 7. P1-08: Privacy mode blocks core profile update, approval, rejection, reindex, & forget
        let pending_id = pending_res.results.unwrap().id;
        svc.set_global_privacy_mode(true).unwrap();
        assert!(svc
            .upsert_core_profile("test_key", "val", "identity", "shared")
            .is_err());
        assert!(svc.approve_memory(&pending_id).await.is_err());
        assert!(svc.reject_memory(&pending_id).is_err());
        assert!(svc.reindex_embeddings(false).await.is_err());
        let priv_fgt = svc.memory_forget_request(
            &owner,
            ForgetParams {
                id: v1_mem.id.clone(),
                reason: "Blocked during privacy".into(),
            },
        );
        assert_eq!(priv_fgt.status, OpStatus::PermissionDenied);
        svc.set_global_privacy_mode(false).unwrap();

        // 8. P1-11 + P1-4.3: Corrupt/0-byte backup file must NOT block a real daily backup
        let corrupt_bk = service::doctor::backups_dir(&svc.cfg).join("mnemosyne-20991231-235959.db");
        std::fs::create_dir_all(corrupt_bk.parent().unwrap()).unwrap();
        std::fs::write(&corrupt_bk, b"").unwrap();
        let daily_first = service::doctor::maybe_run_daily_backup(&svc.cfg, &svc.db).unwrap();
        assert!(daily_first.is_some());
        let backup_path = daily_first.unwrap();
        assert!(backup_path.exists());
        assert_ne!(backup_path, corrupt_bk);
        let _ = std::fs::remove_file(&corrupt_bk);
        // Calling again immediately must NOT create a duplicate within 24h
        let daily_second = service::doctor::maybe_run_daily_backup(&svc.cfg, &svc.db).unwrap();
        assert!(daily_second.is_none());
        let restore_dir = tempfile::TempDir::new().unwrap();
        let restored_db_path = restore_dir.path().join("mnemosyne.db");
        std::fs::copy(&backup_path, &restored_db_path).unwrap();
        let mut restored_cfg = Config::default();
        restored_cfg.data_dir = restore_dir.path().to_path_buf();
        restored_cfg.ollama.enabled = false;
        let restored_db = Database::open(&restored_db_path).unwrap();
        let restored_svc = MnemosyneService::new(restored_cfg, restored_db);
        let restored_owner = restored_svc.owner_context();
        let restored_rec = restored_svc.memory_get(&restored_owner, &v1_mem.id);
        assert_eq!(restored_rec.status, OpStatus::Ok);
        assert!(restored_rec
            .results
            .unwrap()
            .content
            .contains("DevBook Pro"));

        // 9. P0-01: Admin API rejects unauthenticated & cross-origin requests, accepts injected per-boot token
        let app = api::build_router(svc.clone());
        let port = svc.cfg.port;
        let host_hdr = format!("127.0.0.1:{port}");

        // Unauthenticated /admin/status -> 401
        let resp_unauth = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/status")
                    .header("host", &host_hdr)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_unauth.status(), StatusCode::UNAUTHORIZED);

        // Cross-origin /admin/status even with token -> 403
        let resp_cors = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/status")
                    .header("host", &host_hdr)
                    .header("origin", "https://evil.example")
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_cors.status(), StatusCode::FORBIDDEN);

        // Valid loopback + per-boot admin token -> 200
        let resp_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/admin/status")
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp_ok.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn on_demand_backup_download_and_restore_roundtrip() {
        use axum::body::{to_bytes, Body};
        use axum::http::{Method, Request, StatusCode};
        use tower::ServiceExt;

        let (_dir, svc) = test_service();
        let owner = svc.owner_context();

        // Save baseline memory before backup
        let m1 = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "preferences.work".into(),
                    memory_type: "fact".into(),
                    content: "Baseline memory before on-demand backup".into(),
                    source: "explicit_user_statement".into(),
                    importance: 7,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(m1.status, OpStatus::Ok);
        let m1_id = m1.results.unwrap().id;

        let app = api::build_router(svc.clone());
        let host_hdr = format!("127.0.0.1:{}", svc.cfg.port);

        // 1. Download on-demand gzipped backup via admin endpoint
        let dl_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/admin/backup/download")
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(dl_resp.status(), StatusCode::OK);
        let gz_bytes = to_bytes(dl_resp.into_body(), usize::MAX).await.unwrap();
        assert!(gz_bytes.len() > 100);
        assert_eq!(&gz_bytes[..2], &[0x1f, 0x8b]);

        // 2. Add a second memory AFTER backup
        let m2 = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "preferences.work".into(),
                    memory_type: "fact".into(),
                    content: "Post-backup memory that should disappear after restore".into(),
                    source: "explicit_user_statement".into(),
                    importance: 7,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(m2.status, OpStatus::Ok);
        let m2_id = m2.results.unwrap().id;

        // 3. Corrupt upload must fail with 400 and leave live DB untouched
        let bad_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/admin/backup/restore")
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::from("not-a-sqlite-file"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(bad_resp.status(), StatusCode::BAD_REQUEST);
        assert_eq!(svc.memory_get(&owner, &m2_id).status, OpStatus::Ok);

        // 4. Restore valid gzipped backup -> m1 present, m2 gone, safety backup created
        let rest_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/admin/backup/restore")
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::from(gz_bytes))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rest_resp.status(), StatusCode::OK);
        let rest_body = to_bytes(rest_resp.into_body(), usize::MAX).await.unwrap();
        let rest_json: serde_json::Value = serde_json::from_slice(&rest_body).unwrap();
        assert_eq!(rest_json["status"], "ok");
        assert_eq!(rest_json["active_memories"], 1);
        let safety_path = rest_json["safety_backup_path"].as_str().unwrap();
        assert!(std::path::Path::new(safety_path).exists());

        assert_eq!(svc.memory_get(&owner, &m1_id).status, OpStatus::Ok);
        assert_eq!(svc.memory_get(&owner, &m2_id).status, OpStatus::Empty);

        // 5. Admin categories endpoint returns all available categories including preferences.work
        let cat_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/admin/categories")
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(cat_resp.status(), StatusCode::OK);
        let cat_body = to_bytes(cat_resp.into_body(), usize::MAX).await.unwrap();
        let cats: Vec<serde_json::Value> = serde_json::from_slice(&cat_body).unwrap();
        assert!(cats.iter().any(|c| c["name"] == "preferences.work"));

        // 6. Admin core endpoint includes structured entries with category & visibility, and UI shows current version
        svc.upsert_core_profile("work_style", "Direct", "preferences.work", "shared")
            .unwrap();
        let core_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/admin/core")
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(core_resp.status(), StatusCode::OK);
        let core_body = to_bytes(core_resp.into_body(), usize::MAX).await.unwrap();
        let core_json: serde_json::Value = serde_json::from_slice(&core_body).unwrap();
        let entries = core_json["entries"].as_array().unwrap();
        assert!(entries
            .iter()
            .any(|e| e["key"] == "work_style" && e["category"] == "preferences.work"));

        let ui_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::GET)
                    .uri("/")
                    .header("host", &host_hdr)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ui_resp.status(), StatusCode::OK);
        let ui_body = to_bytes(ui_resp.into_body(), usize::MAX).await.unwrap();
        let ui_html = String::from_utf8(ui_body.to_vec()).unwrap();
        assert!(ui_html.contains(&format!("v{}", domain::PROTOCOL_VERSION)));
        assert!(!ui_html.contains("__MNEMOSYNE_VERSION__"));
    }

    #[tokio::test]
    async fn pending_reject_and_approve_emit_actions_and_prevent_duplicates() {
        use axum::body::{to_bytes, Body};
        use axum::http::{Method, Request, StatusCode};
        use tower::ServiceExt;

        let (_dir, svc) = test_service();
        let owner = svc.owner_context();
        let (_cli_summary, cli_token) = svc
            .create_client(CreateClientRequest {
                name: "claude-code-test".into(),
                role: "client".into(),
                allowed_categories: vec!["*".into()],
                denied_categories: vec![],
                can_read: true,
                can_write: true,
                can_auto_approve_explicit: true,
                can_delete: false,
                can_read_archive: true,
                can_write_archive: true,
            })
            .unwrap();
        let client_ctx = svc
            .authenticate_token(&cli_token, None, false)
            .unwrap()
            .unwrap();
        let app = api::build_router(svc.clone());
        let host_hdr = format!("127.0.0.1:{}", svc.cfg.port);

        // Queue two pending memories (unverified_observation forces pending_approval for clients)
        let pending_a = svc
            .memory_save(
                &client_ctx,
                SaveParams {
                    category: "finance.investments".into(),
                    memory_type: "fact".into(),
                    content: "Temporary delayed quote note to reject".into(),
                    source: "unverified_observation".into(),
                    importance: 5,
                    visibility: "restricted".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(pending_a.status, OpStatus::PendingApproval);
        let id_a = pending_a.results.unwrap().id;

        let pending_b = svc
            .memory_save(
                &client_ctx,
                SaveParams {
                    category: "technology.tools".into(),
                    memory_type: "fact".into(),
                    content: "Observation to approve once".into(),
                    source: "unverified_observation".into(),
                    importance: 6,
                    visibility: "shared".into(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await;
        assert_eq!(pending_b.status, OpStatus::PendingApproval);
        let id_b = pending_b.results.unwrap().id;

        // Subscribe to SSE/broadcast channel to verify instant broadcast on reject
        let mut rx = svc.subscribe_actions();

        // 1. Reject via Admin API -> 200 OK + broadcasts memory_rejected action event
        let rej_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/admin/pending/{id_a}/reject"))
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rej_resp.status(), StatusCode::OK);

        let ev = rx.try_recv().expect("memory_rejected should broadcast immediately");
        assert_eq!(ev.action_type, "memory_rejected");
        assert_eq!(ev.record_id.as_deref(), Some(id_a.as_str()));
        assert_eq!(ev.status, "rejected");

        let events = svc.list_action_events(10, None).unwrap();
        assert_eq!(events[0].action_type, "memory_rejected");
        assert_eq!(events[0].record_id.as_deref(), Some(id_a.as_str()));

        // 2. Second reject on the same ID returns 409 CONFLICT and does not emit a duplicate event
        let rej_again = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/admin/pending/{id_a}/reject"))
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rej_again.status(), StatusCode::CONFLICT);
        assert!(rx.try_recv().is_err());

        // 3. Approving an already-rejected memory returns 400 BAD_REQUEST
        let approve_rejected = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/admin/pending/{id_a}/approve"))
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(approve_rejected.status(), StatusCode::BAD_REQUEST);

        // 4. Approve pending_b once succeeds; second approve fails (no duplicate memory_approved)
        let app_ok = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/admin/pending/{id_b}/approve"))
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(app_ok.status(), StatusCode::OK);
        let app_ev = rx.try_recv().expect("memory_approved should broadcast");
        assert_eq!(app_ev.action_type, "memory_approved");

        let app_dup = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/admin/pending/{id_b}/approve"))
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(app_dup.status(), StatusCode::BAD_REQUEST);
        assert!(rx.try_recv().is_err());

        // 5. Attempting to reject an active memory returns 409 CONFLICT and leaves it active
        let rej_active = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri(format!("/admin/pending/{id_b}/reject"))
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(rej_active.status(), StatusCode::CONFLICT);
        let body_bytes = to_bytes(rej_active.into_body(), usize::MAX).await.unwrap();
        let body_json: serde_json::Value = serde_json::from_slice(&body_bytes).unwrap();
        assert_eq!(body_json["status"], "empty");
        assert_eq!(svc.memory_get(&owner, &id_b).status, OpStatus::Ok);
    }

    #[tokio::test]
    async fn hit_tracking_audit_and_pre_v107_backup_migration() {
        use axum::body::{to_bytes, Body};
        use axum::http::{Method, Request, StatusCode};
        use service::SaveParams;
        use tower::ServiceExt;

        let dir = tempfile::tempdir().unwrap();
        let mut cfg = Config::load_or_default(Some(dir.path())).unwrap();
        cfg.ollama.enabled = false;
        let db = Database::open(&cfg.db_path()).unwrap();
        let svc = MnemosyneService::new(cfg.clone(), db);
        let owner = svc.owner_context();

        let (_, bot_tok) = svc
            .create_client(CreateClientRequest {
                name: "codex-test".to_string(),
                role: "client".to_string(),
                allowed_categories: vec!["*".to_string()],
                denied_categories: vec![],
                can_read: true,
                can_write: true,
                can_auto_approve_explicit: true,
                can_delete: false,
                can_read_archive: true,
                can_write_archive: true,
            })
            .unwrap();
        let bot = svc.authenticate_token(&bot_tok, None, false).unwrap().unwrap();

        let saved = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "technology.tools".to_string(),
                    memory_type: "fact".to_string(),
                    content: "Alex uses LocalCode Editor as the main daily workspace.".to_string(),
                    source: "explicit_user_statement".to_string(),
                    importance: 8,
                    visibility: "shared".to_string(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await
            .results
            .unwrap();
        let orig_updated_at = saved.updated_at.clone();

        // 1. Bot memory_search increments hit_count by 1 and preserves updated_at
        let search_resp = svc
            .memory_search(
                &bot,
                SearchParams {
                    query: "LocalCode Editor".to_string(),
                    categories: vec![],
                    limit: 5,
                    max_tokens: Some(1000),
                    include_historical: false,
                    date_from: None,
                    date_to: None,
                },
            )
            .await;
        assert_eq!(search_resp.status, OpStatus::Ok);
        // Bot payload must NOT leak hit_count
        let bot_json = serde_json::to_value(&search_resp.results.unwrap()[0]).unwrap();
        assert!(bot_json.get("hit_count").is_none());

        // 2. Bot memory_get increments hit_count again (total = 2)
        let get_resp = svc.memory_get(&bot, &saved.id);
        assert_eq!(get_resp.status, OpStatus::Ok);

        // 3. Admin Web UI search (record_hits = false) must NOT increment hit_count
        let app = api::build_router(svc.clone());
        let host_hdr = format!("{}:{}", cfg.host, cfg.port);
        let admin_res = app
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/admin/search")
                    .header("host", &host_hdr)
                    .header("x-mnemosyne-admin", &svc.admin_token)
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"query":"LocalCode Editor","limit":10}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(admin_res.status(), StatusCode::OK);
        let admin_bytes = to_bytes(admin_res.into_body(), usize::MAX).await.unwrap();
        let admin_json: serde_json::Value = serde_json::from_slice(&admin_bytes).unwrap();
        assert_eq!(admin_json["results"][0]["hit_count"], 2);
        assert_eq!(admin_json["results"][0]["last_hit_by"], "codex-test");
        assert_eq!(admin_json["results"][0]["updated_at"], orig_updated_at);

        // 4. Privacy mode must suppress hit increments
        svc.set_global_privacy_mode(true).unwrap();
        let _ = svc.memory_get(&bot, &saved.id);
        svc.set_global_privacy_mode(false).unwrap();
        let listed = svc.list_admin_memories_by_status(Some("active"), 50).unwrap();
        let row = listed.iter().find(|r| r.record.id == saved.id).unwrap();
        assert_eq!(row.hit_count, 2);

        // 5. Audit separates hot/stale and protects high-importance cold records
        let cold_low = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "interests".to_string(),
                    memory_type: "note".to_string(),
                    content: "Old casual note with zero hits.".to_string(),
                    source: "explicit_user_statement".to_string(),
                    importance: 4,
                    visibility: "shared".to_string(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await
            .results
            .unwrap();
        let cold_high = svc
            .memory_save(
                &owner,
                SaveParams {
                    category: "technology.devices".to_string(),
                    memory_type: "fact".to_string(),
                    content: "Critical rare backup recovery rule.".to_string(),
                    source: "explicit_user_statement".to_string(),
                    importance: 9,
                    visibility: "shared".to_string(),
                    confidence: None,
                    valid_from: None,
                    valid_until: None,
                    source_session: None,
                },
            )
            .await
            .results
            .unwrap();
        {
            let conn = svc.db.lock();
            conn.execute(
                "UPDATE memories SET updated_at = '2026-01-01T00:00:00+00:00' WHERE id IN (?1, ?2, ?3)",
                rusqlite::params![saved.id, cold_low.id, cold_high.id],
            )
            .unwrap();
        }
        let audit = svc.audit_memories(30, 60, 2).unwrap();
        assert_eq!(audit["hot_and_stale"].as_array().unwrap().len(), 1);
        assert_eq!(audit["hot_and_stale"][0]["id"], saved.id);
        let cold_ids: Vec<&str> = audit["cold_prune_candidates"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|v| v["id"].as_str())
            .collect();
        assert!(cold_ids.contains(&cold_low.id.as_str()));
        assert!(!cold_ids.contains(&cold_high.id.as_str()));

        // 6. Restoring a legacy pre-v1.0.7 backup (without hit_count columns) auto-migrates cleanly
        let legacy_path = dir.path().join("legacy-v106.db");
        {
            let lconn = rusqlite::Connection::open(&legacy_path).unwrap();
            lconn
                .execute_batch(
                    "CREATE TABLE system_state (key TEXT PRIMARY KEY, value TEXT NOT NULL, updated_at TEXT NOT NULL);
                     CREATE TABLE clients (id TEXT PRIMARY KEY, name TEXT NOT NULL UNIQUE, token_hash TEXT NOT NULL UNIQUE, role TEXT NOT NULL DEFAULT 'client', allowed_categories TEXT NOT NULL DEFAULT '[\"*\"]', denied_categories TEXT NOT NULL DEFAULT '[]', can_read INTEGER NOT NULL DEFAULT 1, can_write INTEGER NOT NULL DEFAULT 1, can_auto_approve_explicit INTEGER NOT NULL DEFAULT 0, can_delete INTEGER NOT NULL DEFAULT 0, can_read_archive INTEGER NOT NULL DEFAULT 1, can_write_archive INTEGER NOT NULL DEFAULT 1, created_at TEXT NOT NULL, revoked_at TEXT);
                     CREATE TABLE categories (name TEXT PRIMARY KEY, parent TEXT, description TEXT NOT NULL DEFAULT '', sensitivity TEXT NOT NULL DEFAULT 'shared', created_at TEXT NOT NULL);
                     CREATE TABLE core_profile (key TEXT PRIMARY KEY, value TEXT NOT NULL, category TEXT NOT NULL DEFAULT 'identity', visibility TEXT NOT NULL DEFAULT 'shared', updated_at TEXT NOT NULL);
                     CREATE TABLE working_memory (scope TEXT PRIMARY KEY, active_objectives TEXT NOT NULL DEFAULT '[]', recent_context TEXT NOT NULL DEFAULT '', unresolved_questions TEXT NOT NULL DEFAULT '[]', source_app TEXT, updated_at TEXT NOT NULL);
                     CREATE TABLE memories (id TEXT PRIMARY KEY, category TEXT NOT NULL, memory_type TEXT NOT NULL DEFAULT 'fact', content TEXT NOT NULL, content_folded TEXT NOT NULL, confidence REAL NOT NULL DEFAULT 1.0, source_type TEXT NOT NULL DEFAULT 'explicit_user_statement', source_app TEXT NOT NULL DEFAULT 'unknown', source_session TEXT, importance INTEGER NOT NULL DEFAULT 5, visibility TEXT NOT NULL DEFAULT 'shared', status TEXT NOT NULL DEFAULT 'active', version INTEGER NOT NULL DEFAULT 1, valid_from TEXT NOT NULL, valid_until TEXT, created_at TEXT NOT NULL, updated_at TEXT NOT NULL);
                     CREATE VIRTUAL TABLE memories_fts USING fts5(memory_id UNINDEXED, category, content, content_folded, tokenize='unicode61');
                     CREATE TABLE projects (slug TEXT PRIMARY KEY, name TEXT NOT NULL, category TEXT NOT NULL DEFAULT 'projects', objective TEXT NOT NULL DEFAULT '', current_status TEXT NOT NULL DEFAULT '', latest_decisions TEXT NOT NULL DEFAULT '[]', pending_tasks TEXT NOT NULL DEFAULT '[]', handoff_path TEXT, visibility TEXT NOT NULL DEFAULT 'shared', version INTEGER NOT NULL DEFAULT 1, updated_at TEXT NOT NULL);
                     INSERT INTO memories VALUES ('mem_legacy01','identity','fact','Legacy row','legacy row',1.0,'user_confirmed','test',NULL,7,'shared','active',1,'2026-01-01',NULL,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z');",
                )
                .unwrap();
        }
        let legacy_bytes = std::fs::read(&legacy_path).unwrap();
        let restored = service::doctor::restore_from_backup_bytes(&cfg, &svc.db, &legacy_bytes).unwrap();
        assert_eq!(restored.active_memories, 1);
        let after_restore = svc.list_admin_memories_by_status(Some("active"), 50).unwrap();
        assert_eq!(after_restore.len(), 1);
        assert_eq!(after_restore[0].record.id, "mem_legacy01");
        assert_eq!(after_restore[0].hit_count, 0);
        assert!(after_restore[0].last_hit_at.is_none());
    }
}
