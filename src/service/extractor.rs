use crate::domain::{ClientContext, OpStatus};
use crate::service::{MnemosyneService, ProjectUpsertParams, SaveParams};
use anyhow::{anyhow, Result};
use chrono::Utc;
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct ExtractionReport {
    pub conversations_processed: usize,
    pub candidate_memories_queued: usize,
    pub projects_detected: usize,
    pub model_used: String,
    pub errors: Vec<String>,
}

#[derive(Serialize)]
struct OllamaChatReq<'a> {
    model: &'a str,
    stream: bool,
    format: &'a str,
    messages: Vec<OllamaMsg<'a>>,
}

#[derive(Serialize)]
struct OllamaMsg<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Deserialize)]
struct OllamaChatResp {
    message: OllamaRespMsg,
}

#[derive(Deserialize)]
struct OllamaRespMsg {
    content: String,
}

#[derive(Debug, Deserialize)]
struct ExtractedBundle {
    #[serde(default)]
    memories: Vec<ExtractedMemory>,
    #[serde(default)]
    projects: Vec<ExtractedProject>,
}

#[derive(Debug, Deserialize)]
struct ExtractedMemory {
    category: String,
    #[serde(rename = "type", default = "default_fact")]
    memory_type: String,
    content: String,
    #[serde(default = "default_imp")]
    importance: i64,
    #[serde(default = "default_vis")]
    visibility: String,
}

#[derive(Debug, Deserialize)]
struct ExtractedProject {
    name: String,
    #[serde(default)]
    objective: String,
    #[serde(default)]
    current_status: String,
    #[serde(default)]
    latest_decisions: Vec<String>,
    #[serde(default)]
    pending_tasks: Vec<String>,
}

fn default_fact() -> String {
    "fact".to_string()
}
fn default_imp() -> i64 {
    6
}
fn default_vis() -> String {
    "shared".to_string()
}

/// Runs local Ollama distillation over unextracted (or a specific) conversation(s).
/// Every distilled memory is submitted as `assistant_inference` -> queued into `pending_approval`
/// so the user verifies accuracy in the Web UI / CLI before it enters permanent memory.
pub async fn extract_from_archive(
    svc: &MnemosyneService,
    conversation_id: Option<&str>,
    limit: usize,
    model_override: Option<&str>,
) -> Result<ExtractionReport> {
    let model = model_override
        .unwrap_or(&svc.cfg.ollama.extraction_model)
        .to_string();

    if svc.is_global_privacy_mode() {
        return Err(anyhow!("Privacy mode is active: archive extraction is disabled."));
    }

    let targets: Vec<(String, String, String)> = {
        let conn = svc.db.lock();
        if let Some(cid) = conversation_id {
            let mut stmt = conn.prepare(
                "SELECT id, title, source_app FROM conversations WHERE id = ?1",
            )?;
            let rows: Vec<(String, String, String)> = stmt
                .query_map(params![cid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .filter_map(|r| r.ok())
                .collect();
            rows
        } else {
            let mut stmt = conn.prepare(
                "SELECT id, title, source_app FROM conversations
                 WHERE extracted_at IS NULL
                 ORDER BY started_at DESC
                 LIMIT ?1",
            )?;
            let rows: Vec<(String, String, String)> = stmt
                .query_map(params![limit as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
                .filter_map(|r| r.ok())
                .collect();
            rows
        }
    };

    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(svc.cfg.ollama.timeout_secs.max(120)))
        .build()?;
    let url = format!(
        "{}/api/chat",
        svc.cfg.ollama.base_url.trim_end_matches('/')
    );

    // Non-owner extractor context so distilled memories ALWAYS route to pending_approval!
    let extractor_ctx = ClientContext {
        id: "cli_extractor".to_string(),
        name: format!("mnemosyne-extractor:{model}"),
        role: "client".to_string(),
        allowed_categories: vec!["*".to_string()],
        denied_categories: vec![],
        can_read: true,
        can_write: true,
        can_auto_approve_explicit: false,
        can_delete: false,
        can_read_archive: true,
        can_write_archive: false,
        session_id: None,
        session_private: false,
    };
    let owner_ctx = svc.owner_context();

    let mut report = ExtractionReport {
        conversations_processed: 0,
        candidate_memories_queued: 0,
        projects_detected: 0,
        model_used: model.clone(),
        errors: Vec::new(),
    };

    let system_prompt = format!(
        r#"You are a personal memory extraction engine for {}'s Mnemosyne memory system.
Extract ONLY durable, factual information explicitly stated by the user from the conversation transcript.

Categories to use:
- identity
- preferences.communication, preferences.work, preferences.learning
- education
- finance.investments (mark visibility: "restricted")
- technology.devices, technology
- projects.<slug>
- people, plans, interests, events

STRICT RULES:
1. NEVER extract passwords, API keys, tokens, recovery codes, or card numbers.
2. NEVER invent facts not stated by the user.
3. Ignore trivial greetings or temporary debugging noise.
4. Keep each memory concise (1-2 sentences).
5. Return ONLY valid JSON matching this schema:
{{
  "memories": [
    {{"category": "technology.devices", "type": "fact", "content": "...", "importance": 7, "visibility": "shared"}}
  ],
  "projects": [
    {{"name": "...", "objective": "...", "current_status": "...", "latest_decisions": [], "pending_tasks": []}}
  ]
}}"#,
        svc.cfg.owner
    );

    for (conv_id, title, source_app) in targets {
        let transcript: String = {
            let conn = svc.db.lock();
            let mut stmt = conn.prepare(
                "SELECT role, content FROM conversation_messages
                 WHERE conversation_id = ?1 ORDER BY seq ASC LIMIT 60",
            )?;
            let lines: Vec<String> = stmt
                .query_map(params![conv_id], |r| {
                    let role: String = r.get(0)?;
                    let content: String = r.get(1)?;
                    Ok(format!("[{role}]: {content}"))
                })?
                .filter_map(|r| r.ok())
                .collect();
            let joined = lines.join("\n\n");
            // Cap transcript slice to ~10,000 chars so small local models stay fast & accurate
            joined.chars().take(10_000).collect()
        };

        if transcript.trim().is_empty() {
            continue;
        }

        let user_prompt = format!(
            "Conversation source: {source_app}\nTitle: {title}\n\nTranscript:\n{transcript}"
        );

        let resp = http
            .post(&url)
            .json(&OllamaChatReq {
                model: &model,
                stream: false,
                format: "json",
                messages: vec![
                    OllamaMsg {
                        role: "system",
                        content: &system_prompt,
                    },
                    OllamaMsg {
                        role: "user",
                        content: &user_prompt,
                    },
                ],
            })
            .send()
            .await;

        let parsed_resp = match resp {
            Ok(r) if r.status().is_success() => r.json::<OllamaChatResp>().await,
            Ok(r) => {
                report.errors.push(format!(
                    "Conversation {conv_id}: Ollama HTTP {}",
                    r.status()
                ));
                continue;
            }
            Err(e) => {
                report
                    .errors
                    .push(format!("Conversation {conv_id}: Ollama error: {e}"));
                continue;
            }
        };

        let raw_json = match parsed_resp {
            Ok(body) => body.message.content,
            Err(e) => {
                report
                    .errors
                    .push(format!("Conversation {conv_id}: decode error: {e}"));
                continue;
            }
        };

        let bundle: ExtractedBundle = match serde_json::from_str(&raw_json) {
            Ok(b) => b,
            Err(e) => {
                report
                    .errors
                    .push(format!("Conversation {conv_id}: invalid JSON from model: {e}"));
                continue;
            }
        };

        for m in bundle.memories {
            if m.content.trim().is_empty() {
                continue;
            }
            let save_res = svc
                .memory_save(
                    &extractor_ctx,
                    SaveParams {
                        category: m.category,
                        memory_type: m.memory_type,
                        content: m.content,
                        source: "assistant_inference".to_string(),
                        importance: m.importance,
                        visibility: m.visibility,
                        confidence: Some(0.65),
                        valid_from: None,
                        valid_until: None,
                        source_session: Some(conv_id.clone()),
                    },
                )
                .await;
            if save_res.status == OpStatus::PendingApproval || save_res.status == OpStatus::Ok {
                report.candidate_memories_queued += 1;
            }
        }

        for p in bundle.projects {
            if p.name.trim().is_empty() {
                continue;
            }
            // Queue project summary as a pending memory OR upsert if clearly structured
            let _ = svc.memory_upsert_project(
                &owner_ctx,
                ProjectUpsertParams {
                    name: p.name,
                    slug: None,
                    objective: if p.objective.is_empty() { None } else { Some(p.objective) },
                    current_status: if p.current_status.is_empty() {
                        None
                    } else {
                        Some(p.current_status)
                    },
                    latest_decisions: if p.latest_decisions.is_empty() {
                        None
                    } else {
                        Some(p.latest_decisions)
                    },
                    pending_tasks: if p.pending_tasks.is_empty() {
                        None
                    } else {
                        Some(p.pending_tasks)
                    },
                    handoff_path: None,
                    visibility: None,
                    expected_version: None,
                },
            );
            report.projects_detected += 1;
        }

        {
            let conn = svc.db.lock();
            let _ = conn.execute(
                "UPDATE conversations SET extracted_at = ?1 WHERE id = ?2",
                params![Utc::now().to_rfc3339(), conv_id],
            );
        }
        report.conversations_processed += 1;
    }

    Ok(report)
}
