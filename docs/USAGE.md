# Usage Guide

Once Mnemosyne is installed and running at `http://127.0.0.1:7749/`, use this guide to connect your AI tools, organize memories, import past chats, and keep your memory store clean.

---

## 1. The Four Memory Layers

Mnemosyne separates memory by lifespan and token budget so AI assistants stay fast and focused:

| Layer | Purpose | Loaded When |
| --- | --- | --- |
| **Core Profile** | Stable identity, communication style, key preferences, active project map (~800 tokens) | Every session start (`memory_get_core`) |
| **Working Memory** | Short-term objectives, current focus, open questions | When checking active context (`memory_get_working`) |
| **Durable Memories** | Long-term facts, preferences, decisions, hardware, commitments | On demand via hybrid search (`memory_search`) |
| **Projects & Archive** | Structured per-project summaries + raw historical chat transcripts | Project lookup (`memory_get_project`) or archive search (`memory_search_archive`) |

---

## 2. Connecting AI Clients

### Option A: MCP over `stdio` (Desktop & Coding Agents)

First, create a dedicated client entry (optional — or use `owner-default` for full access):

```bash
mnemosyne token create claude-code \
  --role client \
  --allow "*" \
  --deny "" \
  --auto-approve-explicit
```

Point your MCP client (Claude Desktop, Claude Code, Cursor, Codex, Antigravity / Agy CLI, etc.) to:

```json
{
  "mcpServers": {
    "mnemosyne": {
      "command": "/path/to/mnemosyne",
      "args": ["mcp", "--client", "claude-code"]
    }
  }
}
```

For **Hermes Agent** (`~/.hermes/config.yaml`):

```yaml
mcp_servers:
  mnemosyne:
    command: /path/to/mnemosyne
    args: ["mcp", "--client", "hermes"]
```

> Tip: Use `which mnemosyne` to get the exact absolute path (often `~/.cargo/bin/mnemosyne`).

For a private session where no memories should be written or archived, pass `--private`:

```json
"args": ["mcp", "--client", "claude-code", "--private"]
```

### Option B: Streamable HTTP MCP

For clients that connect over HTTP instead of stdio:

- **Endpoint:** `POST http://127.0.0.1:7749/mcp`
- **Header:** `Authorization: Bearer <token>`

### Option C: REST API (Custom Apps & Scripts)

Create a least-privilege token for any app or script:

```bash
mnemosyne token create my-app \
  --role client \
  --allow identity,preferences,projects \
  --deny finance,medical,people
```

Call any `/v1/*` endpoint with `Authorization: Bearer <token>`:

```bash
# Check status
curl -H "Authorization: Bearer $TOKEN" http://127.0.0.1:7749/v1/status

# Hybrid search
curl -X POST http://127.0.0.1:7749/v1/search \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"query": "preferred editor", "limit": 5}'

# Save a memory
curl -X POST http://127.0.0.1:7749/v1/memories \
  -H "Authorization: Bearer $TOKEN" \
  -H "Content-Type: application/json" \
  -d '{
    "category": "preferences.work",
    "type": "preference",
    "content": "Prefer concise explanations and working code examples.",
    "importance": 8,
    "source": "explicit_user_statement"
  }'
```

Inspect the full OpenAPI 3.1 schema at `http://127.0.0.1:7749/openapi.json`.

### Option D: Offline / File-Only Models

Mnemosyne automatically mirrors non-restricted data to `~/.mnemosyne/exports/`:

- `INSTRUCTIONS.md` — universal rules and connection guide
- `CORE_PROFILE.md` — compact profile + active project map
- `DIRECTORY.md` — category map and record counts
- `projects/<slug>.md` — per-project summaries

Records marked `restricted` or `private` are **never** written to these Markdown files.

---

## 3. Using the Web Dashboard

Open **`http://127.0.0.1:7749/`** to manage everything visually:

- **Activity:** Live SSE stream of every memory read/write/project/approval action. Click any row to inspect exact before/after diffs in the Spotlight card.
- **Approvals:** Review candidate memories from untrusted clients or Ollama extraction, plus pending forget requests.
- **Memories:** Hybrid search, filter by category/type/visibility/status/importance/**Bot Hits**, sort by Updated/Created/Importance/**Hits**/Category, and click any card to read or delete it. Use **+ Add Memory** to add entries manually.
- **Core & Working:** Edit your always-loaded Core Profile entries inline and update global Working Memory.
- **Projects:** Track active, stable, paused, and archived projects with objectives, decisions, pending tasks, and optional `HANDOFF.md` sync.
- **Archive:** Browse imported conversations and run local Ollama extraction (`Run Local Extraction`) to queue candidate facts into Approvals.
- **Clients:** Create scoped bearer tokens, inspect ACLs, and revoke access instantly.
- **Health:** Run `Doctor` diagnostics/auto-repair, view watchdog status, and rebuild the Markdown mirror.
- **Top Bar:** Toggle **Privacy Mode** (`Privacy: OFF/ON`) and open **Backup** to download or restore verified `.db.gz` snapshots.

---

## 4. Importing Existing Conversations & Notes

Seed your archive from previous tools:

```bash
# ChatGPT official export (.zip or conversations.json)
mnemosyne import chatgpt ~/Downloads/chatgpt-export.zip

# Claude official export (.zip or conversations.json)
mnemosyne import claude ~/Downloads/claude-export.zip

# Local JSONL agent transcripts (file or folder)
mnemosyne import jsonl /path/to/transcripts/

# Plain Markdown notes folder
mnemosyne import markdown ~/Notes/

# Mnemosyne JSON export
mnemosyne import json /path/to/memories.json
```

### Distill Memories with Local Ollama

After importing conversations, extract candidate facts locally (requires Ollama running):

```bash
mnemosyne extract --limit 10
```

All extracted candidates go into **Approvals** (`pending_approval`) — nothing becomes active until you review and approve it.

---

## 5. Observability, Audits & Backups

### Bot Hit Tracking & CLI Audit

Mnemosyne passively counts how often AI clients retrieve each active memory (`hit_count`, `last_hit_at`, `last_hit_by`). Hit counts **never** alter search rankings and are **never** exposed to bots — they exist solely so you can spot outdated records your agents rely on frequently.

Run a read-only audit anytime:

```bash
# Human-readable report (hot-and-stale, top-hit, cold low-importance, duplicates)
mnemosyne audit

# Custom thresholds or JSON output
mnemosyne audit --stale-days 30 --cold-days 60 --min-hot-hits 3 --json
```

### Privacy Mode

```bash
mnemosyne privacy on      # Pause all writes, updates, archiving, and extraction
mnemosyne privacy off     # Resume normal operation
mnemosyne privacy status
```

### Diagnostics & Self-Healing

```bash
mnemosyne doctor             # Read-only health check
mnemosyne doctor --auto-fix  # Repair FTS5 index drift, missing dirs, or mirror files
```

### Backup & Restore

Click **Backup** in the Web UI top bar to:
- **Take Backup:** Creates a WAL-safe SQLite `VACUUM INTO` snapshot, verifies integrity with `PRAGMA quick_check`, and downloads a `.db.gz` archive.
- **Restore Backup:** Validates the uploaded `.db.gz`, takes an automatic pre-restore safety backup first, restores cleanly, and runs additive schema migrations if restoring an older version.
