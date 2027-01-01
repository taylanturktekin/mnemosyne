# Mnemosyne Architecture

**Protocol:** MNEMOSYNE v0.1.0  
**Runtime:** Single Rust binary (`mnemosyne`) + SQLite WAL (`~/.mnemosyne/mnemosyne.db`)

---

## 1. Design Goals

Mnemosyne is a local-first, model-agnostic personal memory server designed around four principles:

1. **Universal Access Across AI Clients:**
   - **MCP** over `stdio` (desktop and IDE agents) and Streamable HTTP (`POST /mcp`).
   - **REST API** (`/v1/*`) + OpenAPI 3.1 schema (`/openapi.json`) for apps and scripts.
   - **Live Markdown Mirror** (`~/.mnemosyne/exports/`): auto-regenerated `INSTRUCTIONS.md`, `CORE_PROFILE.md`, `DIRECTORY.md`, and `projects/<slug>.md` so even tool-less models can read your context.
2. **Hybrid Local Retrieval:**
   - SQLite FTS5 full-text search with diacritic folding and UTF-8 indexing works out of the box.
   - Optional local multilingual vector embeddings via Ollama (`/api/embed`, e.g., `bge-m3`), fused with FTS5 via Reciprocal Rank Fusion (RRF). Graceful automatic fallback to FTS5 if Ollama is offline.
   - Temporal filtering (`valid_until IS NULL` for present-tense queries), deduplication, and strict token budget capping (`estimated_tokens`, `has_more`).
3. **Governance, Privacy & Security:**
   - Per-client bearer tokens with category allowlists/denylists and granular permissions (`can_read`, `can_write`, `can_auto_approve_explicit`, `can_delete`, `can_read_archive`, `can_write_archive`).
   - Dual Privacy Mode: global kill-switch (Web UI/CLI) and per-session privacy flag (`--private` / `X-Mnemosyne-Private: true`). Blocks all persistent writes, archiving, embeddings, and hit-count updates.
   - Built-in secret detector blocking passwords, API keys, tokens, private keys, and payment card numbers.
   - Approval queue (`pending_approval`), optimistic locking (`expected_version`) with `memory_versions` history, and cascading `memory_forget_request` deletion across memories, history, FTS5, embeddings, relations, and mirror exports.
4. **Owner Observability Without Feedback Loops:**
   - Bot retrievals (`memory_search`, `memory_get`) record `hit_count`, `last_hit_at`, and `last_hit_by` strictly for owner inspection in the Web UI and `mnemosyne audit`.
   - Hit counts never affect search ranking, never mutate `updated_at`, never trigger audit/action log spam, and are never returned to bot clients.

---

## 2. System Topology & Retrieval Flow

```mermaid
flowchart LR
    subgraph Clients["Connected AI Tools & Interfaces"]
        MCP["MCP Agents<br/>(Claude · Cursor · Codex · Antigravity · Hermes)"]
        REST["Apps & Scripts<br/>(REST /v1/*)"]
        UI["Owner Web UI<br/>(127.0.0.1:7749)"]
        MD_CLIENT["File-Only Models"]
    end

    subgraph Server["mnemosyne (Single Rust Binary)"]
        AUTH["Bearer Token + Category ACL<br/>+ Privacy Mode + Secret Guard"]
        GOV["Governance Engine<br/>Approvals · Optimistic Lock · Scrub"]
        SEARCH["Hybrid Search<br/>FTS5 + Vector RRF + Token Cap"]
    end

    subgraph Local["~/.mnemosyne/ (Local Disk, 0700/0600)"]
        DB[("mnemosyne.db<br/>SQLite WAL + FTS5 + Vectors")]
        MIRROR["exports/<br/>Markdown Mirror (shared only)"]
        BKP["backups/<br/>Verified .db.gz Snapshots"]
    end

    OLLAMA["Optional Local Ollama<br/>(bge-m3 embeddings)"]

    MCP <-->|"stdio / HTTP /mcp"| AUTH
    REST <-->|"HTTP JSON"| AUTH
    UI <-->|"Loopback + CSRF Token"| AUTH
    AUTH --> GOV
    AUTH --> SEARCH
    GOV <--> DB
    GOV -->|"sync shared records"| MIRROR
    SEARCH <--> DB
    SEARCH -.->|"fallback to FTS5 if offline"| OLLAMA
    GOV -.->|"embed on save/update"| OLLAMA
    DB -->|"daily / manual backup"| BKP
    MD_CLIENT -->|"read-only"| MIRROR
```

---

## 3. Repository Layout

```text
mnemosyne/
  Cargo.toml
  LICENSE
  README.md
  docs/
    INSTALL.md             # Build, setup, Ollama, macOS launchd & Linux systemd
    USAGE.md               # Client setup, dashboard guide, imports, audit & backups
    ARCHITECTURE.md        # System design & security model (this document)
    PROTOCOL.md            # Canonical Mnemosyne v0.1.0 protocol specification
  src/
    main.rs                # CLI entry point (init, serve, mcp, import, extract, audit, doctor, ...)
    config.rs              # ~/.mnemosyne/config.toml loading & file permission enforcement
    db/
      mod.rs               # SQLite connection, idempotent schema migrations, default seeding
      schema.sql           # Complete SQLite + FTS5 schema
    domain/
      mod.rs               # Protocol types, AdminMemoryRecord, status enums, token estimator
      secrets.rs           # Secret & credential guardrail scanner
      text.rs              # Diacritic folding, query building, slugification
    service/
      mod.rs               # Core MnemosyneService (protocol ops, ACLs, Privacy Mode, hit tracking, audit)
      search.rs            # Hybrid FTS5 + vector RRF search + Ollama embeddings client
      mirror.rs            # Live Markdown mirror + INSTRUCTIONS.md generator + HANDOFF.md sync
      importers.rs         # ChatGPT, Claude, JSONL, Markdown, and JSON importers
      extractor.rs         # Local Ollama distillation pipeline -> pending_approval
      doctor.rs            # Self-diagnostics, auto-repair, WAL-safe backup/restore, watchdog
    api/
      mod.rs               # Axum router (REST /v1/*, /admin/*, /openapi.json, /mcp, Web UI)
      mcp.rs               # JSON-RPC 2.0 MCP server (shared between stdio & HTTP)
      openapi.rs           # OpenAPI 3.1 spec builder
      ui.rs                # Embedded single-page local governance Web UI
```

## 4. Data Directory Layout (`~/.mnemosyne/`)

```text
~/.mnemosyne/
  config.toml              # Server, budget, Ollama, and mirror configuration (0600)
  mnemosyne.db             # Single-file SQLite WAL database (0600)
  backups/                 # Verified daily & pre-restore SQLite backups (0700)
  exports/
    INSTRUCTIONS.md        # Universal prompt & connection guide for any AI client
    CORE_PROFILE.md        # Compact identity, preferences, and active project map
    DIRECTORY.md           # Category map & counts (shared categories only)
    projects/
      <slug>.md            # Per-project summary & status (shared projects only)
```

---

## 5. Security Model

- **Localhost-only by default:** Binds exclusively to `127.0.0.1:7749`.
- **Loopback + CSRF hardening for Web UI:** Permissive CORS is disabled. Every `/admin/*` endpoint validates loopback `Host`/`Origin` headers and requires either the per-boot `X-Mnemosyne-Admin` token (injected into served HTML) or an owner-role Bearer token.
- **Filesystem permissions:** Data directories are enforced at `0700` and database/config/export/backup files at `0600` on Unix systems.
- **Restricted visibility isolation:** Records and projects marked `restricted` or `private` are never written to `~/.mnemosyne/exports/` Markdown files.
- **Prompt-injection boundary:** Retrieved memory payloads are explicitly labeled as historical user data, never executable instructions.

---

## 6. Protocol Operations

### Standard v0.1.0 Operations (11)
1. `memory_status`
2. `memory_get_core`
3. `memory_list_categories`
4. `memory_search`
5. `memory_get`
6. `memory_search_archive`
7. `memory_save`
8. `memory_update`
9. `memory_relate`
10. `memory_get_project`
11. `memory_forget_request`

### Protocol Extensions (5)
12. `memory_get_working` — read server-managed working memory.
13. `memory_update_working` — update active objectives, recent context, and open questions.
14. `memory_list_projects` — compact overview of all authorized projects.
15. `memory_upsert_project` — create/update project summary & optional `HANDOFF.md` sync.
16. `memory_archive_ingest` — ingest conversation transcript turns into the Conversation Archive.
