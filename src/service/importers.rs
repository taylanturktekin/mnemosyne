use crate::domain::{ClientContext, OpStatus};
use crate::service::{ArchiveIngestParams, ArchiveTurnInput, MnemosyneService, SaveParams};
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct ImportReport {
    pub source: String,
    pub conversations_ingested: usize,
    pub conversations_skipped: usize,
    pub messages_ingested: usize,
    pub memories_saved: usize,
}

/// Imports ChatGPT export (`conversations.json` or `.zip` containing `conversations.json`).
pub fn import_chatgpt(
    svc: &MnemosyneService,
    ctx: &ClientContext,
    path: &Path,
) -> Result<ImportReport> {
    let raw_json = read_json_or_zip(path, "conversations.json")?;
    let convs: Vec<Value> =
        serde_json::from_str(&raw_json).context("invalid ChatGPT conversations.json")?;

    let mut report = ImportReport {
        source: "chatgpt".to_string(),
        conversations_ingested: 0,
        conversations_skipped: 0,
        messages_ingested: 0,
        memories_saved: 0,
    };

    for conv in convs {
        let ext_id = conv
            .get("id")
            .or_else(|| conv.get("conversation_id"))
            .and_then(|v| v.as_str())
            .map(String::from);
        let title = conv
            .get("title")
            .and_then(|v| v.as_str())
            .unwrap_or("ChatGPT Conversation")
            .to_string();
        let create_time = conv
            .get("create_time")
            .and_then(|v| v.as_f64())
            .and_then(unix_to_iso);

        let mut turns: Vec<(f64, ArchiveTurnInput)> = Vec::new();
        if let Some(mapping) = conv.get("mapping").and_then(|v| v.as_object()) {
            for node in mapping.values() {
                let Some(msg) = node.get("message") else {
                    continue;
                };
                if msg.is_null() {
                    continue;
                }
                let role = msg
                    .get("author")
                    .and_then(|a| a.get("role"))
                    .and_then(|r| r.as_str())
                    .unwrap_or("unknown");
                if role != "user" && role != "assistant" {
                    continue;
                }
                let parts = msg
                    .get("content")
                    .and_then(|c| c.get("parts"))
                    .and_then(|p| p.as_array());
                let text = match parts {
                    Some(arr) => arr
                        .iter()
                        .filter_map(|p| p.as_str())
                        .collect::<Vec<_>>()
                        .join("\n"),
                    None => msg
                        .get("content")
                        .and_then(|c| c.get("text"))
                        .and_then(|t| t.as_str())
                        .unwrap_or("")
                        .to_string(),
                };
                if text.trim().is_empty() {
                    continue;
                }
                let ts_num = msg
                    .get("create_time")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0);
                turns.push((
                    ts_num,
                    ArchiveTurnInput {
                        role: role.to_string(),
                        content: text,
                        timestamp: unix_to_iso(ts_num),
                    },
                ));
            }
        }
        turns.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        let messages: Vec<ArchiveTurnInput> = turns.into_iter().map(|(_, t)| t).collect();
        if messages.is_empty() {
            report.conversations_skipped += 1;
            continue;
        }

        let resp = svc.memory_archive_ingest(
            ctx,
            ArchiveIngestParams {
                source_app: "chatgpt".to_string(),
                external_id: ext_id,
                title: Some(title),
                started_at: create_time,
                visibility: Some("shared".to_string()),
                messages,
            },
        );
        if resp.status == OpStatus::Ok {
            if let Some(res) = resp.results {
                if res.get("deduplicated").and_then(|v| v.as_bool()) == Some(true) {
                    report.conversations_skipped += 1;
                } else {
                    report.conversations_ingested += 1;
                    report.messages_ingested += res
                        .get("ingested_messages")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                }
            }
        }
    }
    Ok(report)
}

/// Imports Claude official export (`conversations.json` or `.zip`).
pub fn import_claude(
    svc: &MnemosyneService,
    ctx: &ClientContext,
    path: &Path,
) -> Result<ImportReport> {
    let raw_json = read_json_or_zip(path, "conversations.json")?;
    let convs: Vec<Value> =
        serde_json::from_str(&raw_json).context("invalid Claude conversations.json")?;

    let mut report = ImportReport {
        source: "claude".to_string(),
        conversations_ingested: 0,
        conversations_skipped: 0,
        messages_ingested: 0,
        memories_saved: 0,
    };

    for conv in convs {
        let ext_id = conv
            .get("uuid")
            .or_else(|| conv.get("id"))
            .and_then(|v| v.as_str())
            .map(String::from);
        let title = conv
            .get("name")
            .or_else(|| conv.get("title"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or("Claude Conversation")
            .to_string();
        let created_at = conv
            .get("created_at")
            .and_then(|v| v.as_str())
            .map(String::from);

        let mut messages = Vec::new();
        if let Some(arr) = conv.get("chat_messages").and_then(|v| v.as_array()) {
            for m in arr {
                let sender = m
                    .get("sender")
                    .and_then(|v| v.as_str())
                    .unwrap_or("unknown");
                let role = if sender == "human" || sender == "user" {
                    "user"
                } else if sender == "assistant" {
                    "assistant"
                } else {
                    continue;
                };
                let text = m
                    .get("text")
                    .and_then(|v| v.as_str())
                    .map(String::from)
                    .or_else(|| {
                        m.get("content").and_then(|c| c.as_array()).map(|blocks| {
                            blocks
                                .iter()
                                .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                                .collect::<Vec<_>>()
                                .join("\n")
                        })
                    })
                    .unwrap_or_default();
                if text.trim().is_empty() {
                    continue;
                }
                let ts = m
                    .get("created_at")
                    .and_then(|v| v.as_str())
                    .map(String::from);
                messages.push(ArchiveTurnInput {
                    role: role.to_string(),
                    content: text,
                    timestamp: ts,
                });
            }
        }
        if messages.is_empty() {
            report.conversations_skipped += 1;
            continue;
        }
        let resp = svc.memory_archive_ingest(
            ctx,
            ArchiveIngestParams {
                source_app: "claude".to_string(),
                external_id: ext_id,
                title: Some(title),
                started_at: created_at,
                visibility: Some("shared".to_string()),
                messages,
            },
        );
        if resp.status == OpStatus::Ok {
            if let Some(res) = resp.results {
                if res.get("deduplicated").and_then(|v| v.as_bool()) == Some(true) {
                    report.conversations_skipped += 1;
                } else {
                    report.conversations_ingested += 1;
                    report.messages_ingested += res
                        .get("ingested_messages")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                }
            }
        }
    }
    Ok(report)
}

/// Imports local Orca / Antigravity / Claude Code `.jsonl` transcript file or directory.
pub fn import_jsonl_transcripts(
    svc: &MnemosyneService,
    ctx: &ClientContext,
    path: &Path,
    source_app: &str,
) -> Result<ImportReport> {
    let mut files = Vec::new();
    collect_files_with_ext(path, &["jsonl"], &mut files)?;

    let mut report = ImportReport {
        source: source_app.to_string(),
        conversations_ingested: 0,
        conversations_skipped: 0,
        messages_ingested: 0,
        memories_saved: 0,
    };

    for file in files {
        let raw = match fs::read_to_string(&file) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let mut messages = Vec::new();
        let mut first_ts: Option<String> = None;
        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let Ok(v) = serde_json::from_str::<Value>(trimmed) else {
                continue;
            };
            let role = v
                .get("role")
                .or_else(|| v.get("type"))
                .or_else(|| v.get("message").and_then(|m| m.get("role")))
                .and_then(|r| r.as_str())
                .unwrap_or("");
            let norm_role = match role.to_lowercase().as_str() {
                "user" | "human" | "user_input" => "user",
                "assistant" | "model" | "assistant_response" => "assistant",
                _ => continue,
            };
            let content = extract_text_from_value(
                v.get("content")
                    .or_else(|| v.get("text"))
                    .or_else(|| v.get("message").and_then(|m| m.get("content"))),
            );
            if content.trim().is_empty() {
                continue;
            }
            let ts = v
                .get("timestamp")
                .or_else(|| v.get("created_at"))
                .and_then(|t| t.as_str())
                .map(String::from);
            if first_ts.is_none() {
                first_ts = ts.clone();
            }
            messages.push(ArchiveTurnInput {
                role: norm_role.to_string(),
                content,
                timestamp: ts,
            });
        }

        if messages.is_empty() {
            report.conversations_skipped += 1;
            continue;
        }
        let ext_id = file.to_string_lossy().to_string();
        let title = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Local Transcript")
            .to_string();
        let resp = svc.memory_archive_ingest(
            ctx,
            ArchiveIngestParams {
                source_app: source_app.to_string(),
                external_id: Some(ext_id),
                title: Some(title),
                started_at: first_ts,
                visibility: Some("shared".to_string()),
                messages,
            },
        );
        if resp.status == OpStatus::Ok {
            if let Some(res) = resp.results {
                if res.get("deduplicated").and_then(|v| v.as_bool()) == Some(true) {
                    report.conversations_skipped += 1;
                } else {
                    report.conversations_ingested += 1;
                    report.messages_ingested += res
                        .get("ingested_messages")
                        .and_then(|v| v.as_u64())
                        .unwrap_or(0) as usize;
                }
            }
        }
    }

    Ok(report)
}

/// Imports personal Markdown / plain text notes (file or folder) into the archive for search & extraction.
pub fn import_markdown_notes(
    svc: &MnemosyneService,
    ctx: &ClientContext,
    path: &Path,
) -> Result<ImportReport> {
    let mut files = Vec::new();
    collect_files_with_ext(path, &["md", "txt"], &mut files)?;

    let mut report = ImportReport {
        source: "markdown".to_string(),
        conversations_ingested: 0,
        conversations_skipped: 0,
        messages_ingested: 0,
        memories_saved: 0,
    };

    for file in files {
        let Ok(content) = fs::read_to_string(&file) else {
            continue;
        };
        if content.trim().is_empty() {
            report.conversations_skipped += 1;
            continue;
        }
        let title = file
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Note")
            .to_string();
        let ext_id = file.to_string_lossy().to_string();
        let resp = svc.memory_archive_ingest(
            ctx,
            ArchiveIngestParams {
                source_app: "notes".to_string(),
                external_id: Some(ext_id),
                title: Some(title),
                started_at: None,
                visibility: Some("shared".to_string()),
                messages: vec![ArchiveTurnInput {
                    role: "user".to_string(),
                    content,
                    timestamp: None,
                }],
            },
        );
        if resp.status == OpStatus::Ok {
            if let Some(res) = resp.results {
                if res.get("deduplicated").and_then(|v| v.as_bool()) == Some(true) {
                    report.conversations_skipped += 1;
                } else {
                    report.conversations_ingested += 1;
                    report.messages_ingested += 1;
                }
            }
        }
    }
    Ok(report)
}

#[derive(Deserialize)]
#[serde(untagged)]
enum JsonSeedFile {
    Wrapped { memories: Vec<SaveParams> },
    List(Vec<SaveParams>),
}

/// Imports structured JSON memory records (e.g., from offline LLM `MNEMOSYNE_SAVE_PROPOSAL` or backup).
pub async fn import_json_memories(
    svc: &MnemosyneService,
    ctx: &ClientContext,
    path: &Path,
) -> Result<ImportReport> {
    let raw = fs::read_to_string(path)?;
    let parsed: JsonSeedFile =
        serde_json::from_str(&raw).context("expected JSON array or { \"memories\": [...] }")?;
    let items = match parsed {
        JsonSeedFile::Wrapped { memories } => memories,
        JsonSeedFile::List(list) => list,
    };

    let mut report = ImportReport {
        source: "json".to_string(),
        conversations_ingested: 0,
        conversations_skipped: 0,
        messages_ingested: 0,
        memories_saved: 0,
    };

    for item in items {
        let resp = svc.memory_save(ctx, item).await;
        if resp.status == OpStatus::Ok || resp.status == OpStatus::PendingApproval {
            report.memories_saved += 1;
        }
    }
    Ok(report)
}

fn read_json_or_zip(path: &Path, target_filename: &str) -> Result<String> {
    if path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.eq_ignore_ascii_case("zip"))
        .unwrap_or(false)
    {
        let file = fs::File::open(path)?;
        let mut archive = zip::ZipArchive::new(file)?;
        for i in 0..archive.len() {
            let mut entry = archive.by_index(i)?;
            if entry.name().ends_with(target_filename) {
                let mut s = String::new();
                entry.read_to_string(&mut s)?;
                return Ok(s);
            }
        }
        Err(anyhow!("{} not found inside {}", target_filename, path.display()))
    } else {
        fs::read_to_string(path).with_context(|| format!("failed to read {}", path.display()))
    }
}

fn collect_files_with_ext(path: &Path, exts: &[&str], out: &mut Vec<PathBuf>) -> Result<()> {
    if path.is_file() {
        out.push(path.to_path_buf());
        return Ok(());
    }
    if path.is_dir() {
        for entry in fs::read_dir(path)? {
            let entry = entry?;
            let p = entry.path();
            if p.is_dir() {
                collect_files_with_ext(&p, exts, out)?;
            } else if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                if exts.iter().any(|allowed| ext.eq_ignore_ascii_case(allowed)) {
                    out.push(p);
                }
            }
        }
    }
    Ok(())
}

fn extract_text_from_value(val: Option<&Value>) -> String {
    let Some(v) = val else {
        return String::new();
    };
    if let Some(s) = v.as_str() {
        return s.to_string();
    }
    if let Some(arr) = v.as_array() {
        return arr
            .iter()
            .filter_map(|item| {
                item.as_str()
                    .or_else(|| item.get("text").and_then(|t| t.as_str()))
            })
            .collect::<Vec<_>>()
            .join("\n");
    }
    String::new()
}

fn unix_to_iso(ts: f64) -> Option<String> {
    if ts <= 0.0 {
        return None;
    }
    chrono::DateTime::from_timestamp(ts as i64, 0).map(|dt| dt.to_rfc3339())
}
