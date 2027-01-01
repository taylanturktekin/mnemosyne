use crate::config::Config;
use crate::domain::PROTOCOL_VERSION;
use serde_json::{json, Value};

pub fn build_openapi_spec(cfg: &Config) -> Value {
    let base_url = format!("http://{}:{}", cfg.host, cfg.port);
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "MNEMOSYNE — Universal Personal Memory Protocol API",
            "version": PROTOCOL_VERSION,
            "description": "Local-first personal memory server supporting MCP, REST, hybrid semantic + keyword search, per-client ACLs, Privacy Mode, and live Markdown mirrors."
        },
        "servers": [{ "url": base_url }],
        "components": {
            "securitySchemes": {
                "BearerAuth": {
                    "type": "http",
                    "scheme": "bearer"
                }
            }
        },
        "security": [{ "BearerAuth": [] }],
        "paths": {
            "/healthz": { "get": { "summary": "Live health check (SQLite read/write canary, FTS5, mirror, active alerts)" } },
            "/mcp": { "post": { "summary": "MCP JSON-RPC 2.0 Streamable HTTP endpoint" } },
            "/v1/status": { "get": { "summary": "memory_status — availability, permissions, privacy mode" } },
            "/v1/core": { "get": { "summary": "memory_get_core — minimal core profile & active projects map" } },
            "/v1/working": {
                "get": { "summary": "memory_get_working — server-managed working memory" },
                "put": { "summary": "memory_update_working — update active objectives & context" }
            },
            "/v1/categories": { "get": { "summary": "memory_list_categories — discover accessible categories" } },
            "/v1/search": { "post": { "summary": "memory_search — hybrid FTS5 + local multilingual vector search" } },
            "/v1/memories": { "post": { "summary": "memory_save — submit new memory record" } },
            "/v1/memories/{id}": {
                "get": { "summary": "memory_get — fetch authorized record by ID" },
                "put": { "summary": "memory_update — optimistic versioned update with history" }
            },
            "/v1/relations": { "post": { "summary": "memory_relate — link two memory records" } },
            "/v1/forget": { "post": { "summary": "memory_forget_request — request cascading deletion" } },
            "/v1/projects/{project}": { "get": { "summary": "memory_get_project — fetch project continuity summary" } },
            "/v1/projects": { "put": { "summary": "memory_upsert_project — update project summary & handoff sync" } },
            "/v1/archive/search": { "post": { "summary": "memory_search_archive — search historical transcripts" } },
            "/v1/archive/ingest": { "post": { "summary": "memory_archive_ingest — ingest conversation transcript" } }
        }
    })
}
