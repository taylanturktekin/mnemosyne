<p align="center">
  <img src="assets/logo.svg" alt="Mnemosyne logo" width="112" height="112" />
</p>

<h1 align="center">MNEMOSYNE</h1>

<p align="center">
  <strong>A local-first, model-agnostic personal memory server for AI agents and apps.</strong>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/Rust-single%20binary-DFBC72?style=flat-square&logo=rust&logoColor=white&labelColor=0F1117" alt="Rust" />
  <img src="https://img.shields.io/badge/Storage-SQLite%20WAL%20%2B%20FTS5-6C8CFF?style=flat-square&logo=sqlite&logoColor=white&labelColor=0F1117" alt="SQLite" />
  <img src="https://img.shields.io/badge/Protocols-MCP%20%7C%20REST%20%7C%20Markdown-3DDC97?style=flat-square&labelColor=0F1117" alt="Protocols" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-939DB4?style=flat-square&labelColor=0F1117" alt="MIT License" /></a>
</p>

---

Mnemosyne is a single Rust binary backed by SQLite that gives every AI tool you use — Claude Desktop, Claude Code, Cursor, Codex, local LLMs, and your own scripts — one shared, private, owner-controlled memory. No cloud lock-in, no subscriptions, and your data never leaves your machine.

<p align="center">
  <img src="assets/dashboard.png" alt="Mnemosyne local web dashboard" width="100%" />
</p>

---

## Why Mnemosyne?

Every AI tool builds its own isolated, proprietary memory silo. Switch tools or start a new chat, and you have to repeat your preferences, projects, hardware, and past decisions all over again.

Mnemosyne flips that around: **you own the memory server**, and AI tools connect to it as governed clients.

- **Single binary, zero external DB:** One Rust executable + one SQLite WAL database (`~/.mnemosyne/mnemosyne.db`).
- **Universal access:** MCP (`stdio` + Streamable HTTP `/mcp`), REST API (`/v1/*` + `/openapi.json`), CLI, embedded Web UI (`http://127.0.0.1:7749/`), and an auto-synced Markdown mirror (`~/.mnemosyne/exports/`) for file-only models.
- **Hybrid local search:** Instant SQLite FTS5 keyword search (with diacritic folding) out of the box, automatically upgraded to hybrid FTS5 + local vector RRF search when Ollama (`bge-m3`) is running.
- **Built-in governance & safety:**
  - **Per-client ACLs:** Scoped bearer tokens with category allowlists/denylists and capability flags.
  - **Approval queue:** Untrusted or extracted memories wait in `pending_approval` until you approve them.
  - **Secret guard:** Automatically blocks passwords, API keys, private keys, and card numbers.
  - **Privacy Mode:** One-click kill-switch (global or per-session) that pauses all memory writes and archiving.
  - **Versioned updates & cascading delete:** Optimistic locking with full history and true forget/scrub across all indexes.
- **Observability & maintenance:** Bot retrieval hit tracking (see what your agents actually read, without biasing search), read-only `mnemosyne audit`, self-healing `mnemosyne doctor`, and one-click verified SQLite `.db.gz` backup & restore.

---

## How It Works

Every write, update, and deletion passes through local governance gates before touching your database or Markdown exports:

```mermaid
flowchart TD
    AI["AI Client (MCP · REST · CLI · Web UI)"]

    AI -->|"1. Save"| S1["Privacy Mode & ACL Check"]
    S1 --> S2["Secret Guard & Deduplication"]
    S2 --> S3{"Trusted client &<br/>explicit fact?"}
    S3 -->|"No (inferred / untrusted)"| S_Q["Pending Approval Queue<br/>(hidden until you approve)"]
    S_Q -->|"You approve"| STORE
    S3 -->|"Yes"| STORE

    AI -->|"2. Update"| U1["Privacy Mode, ACL & Secret Guard"]
    U1 --> U2{"Version matches<br/>expected_version?"}
    U2 -->|"No"| U_ERR["Rejected: Version Conflict<br/>(prevents silent overwrites)"]
    U2 -->|"Yes"| U3["Bump version + save<br/>history in memory_versions"]
    U3 --> STORE

    AI -->|"3. Delete"| D1["Privacy Mode & ACL Check"]
    D1 --> D2{"Owner or<br/>can_delete?"}
    D2 -->|"No"| D_Q["Pending Forget Queue<br/>(waits for your approval)"]
    D_Q -->|"You approve"| SCRUB
    D2 -->|"Yes"| SCRUB["Cascading Scrub<br/>erase record, history, FTS5,<br/>vectors, relations & log text"]

    STORE[("Local Storage (~/.mnemosyne)<br/>SQLite WAL · FTS5 · Optional Ollama Vectors<br/>Auto-Synced Markdown Mirror")]
    SCRUB -->|"Remove & re-sync"| STORE
```

| Action | What happens under the hood |
| --- | --- |
| **Enter** (`memory_save`) | Checks Privacy Mode, client ACL, and the Secret Guard, and skips exact duplicates. Trusted explicit facts become active right away; AI inferences or untrusted clients wait in **Approvals** until you review them. |
| **Update** (`memory_update`) | Requires `expected_version` (optimistic locking) so two agents cannot silently overwrite each other. Snapshots the previous text into version history, then updates SQLite, FTS5, embeddings, and Markdown exports. |
| **Delete** (`memory_forget_request`) | Owner or `can_delete` clients trigger a **cascading scrub** across memories, version history, FTS5, vectors, relations, audit payloads, and Markdown exports. Other clients queue a forget request for your approval. |
| **Read** (`memory_search` / `memory_get`) | Enforces client ACL and visibility, runs hybrid FTS5 + optional Ollama `bge-m3` RRF search under a token budget, labels results as non-executable data, and records passive bot hit counts without biasing ranking. |

---

## 2-Minute Quickstart

```bash
# 1. Clone and install
git clone https://github.com/taylanturktekin/mnemosyne.git
cd mnemosyne
cargo install --path .

# 2. Initialize ~/.mnemosyne, database, owner token, and Markdown mirror
mnemosyne init --owner "Your Name"

# 3. Start the local server (Web UI + REST + HTTP MCP)
mnemosyne serve
```

Open **`http://127.0.0.1:7749/`** in your browser to view the dashboard.

### Optional: Enable Local Semantic Search (Ollama)

Mnemosyne works immediately with SQLite FTS5. To add local multilingual vector embeddings:

```bash
ollama pull bge-m3
mnemosyne reindex
```

---

## Connect Your First AI Client (MCP)

Add Mnemosyne as an MCP server in Claude Desktop, Claude Code, Cursor, Codex, or any MCP-compatible client:

```json
{
  "mcpServers": {
    "mnemosyne": {
      "command": "mnemosyne",
      "args": ["mcp", "--client", "owner-default"]
    }
  }
}
```

Or connect over Streamable HTTP at `POST http://127.0.0.1:7749/mcp` with `Authorization: Bearer <token>`.

---

## Documentation

| Guide | What it covers |
| --- | --- |
| [**Installation Guide**](docs/INSTALL.md) | Building from source, `mnemosyne init`, optional Ollama embeddings, macOS `launchd` & Linux `systemd` background services |
| [**Usage Guide**](docs/USAGE.md) | Connecting AI clients (MCP / REST / Offline), memory layers, Web UI tour, importing ChatGPT/Claude/JSONL/Markdown, `audit`, and backups |
| [**Architecture**](docs/ARCHITECTURE.md) | System design, database layers, hybrid retrieval, security model, and code layout |
| [**Protocol Spec**](docs/PROTOCOL.md) | Canonical MNEMOSYNE Protocol v0.1.0 operations, payloads, and agent behavior rules |

---

## License

[MIT](LICENSE)
