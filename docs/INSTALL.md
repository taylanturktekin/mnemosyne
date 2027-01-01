# Installation Guide

This guide walks you through installing Mnemosyne locally, enabling optional vector search, and running it as a background service on macOS or Linux.

---

## 1. Prerequisites

- **Rust toolchain** (1.78+): install via [rustup.rs](https://rustup.rs/) if you don't have `cargo`.
- **Optional — [Ollama](https://ollama.com/):** only needed if you want local semantic vector embeddings (`bge-m3`) or local LLM distillation (`mnemosyne extract`). Mnemosyne works out of the box without Ollama using SQLite FTS5.

---

## 2. Build & Install

### Option A: Install into `~/.cargo/bin` (Recommended)

```bash
git clone https://github.com/taylanturktekin/mnemosyne.git
cd mnemosyne
cargo install --path .
```

Verify installation:

```bash
mnemosyne --version
```

> Make sure `~/.cargo/bin` is in your `PATH` (e.g. `export PATH="$HOME/.cargo/bin:$PATH"` in `~/.zshrc` or `~/.bashrc`).

### Option B: Build a standalone binary

```bash
cargo build --release
# Binary is at ./target/release/mnemosyne
```

---

## 3. Initialize Your Memory Store

Run `init` once to create `~/.mnemosyne/`, initialize the SQLite database (`0600` owner-only permissions), create your initial owner token, and generate `~/.mnemosyne/exports/INSTRUCTIONS.md`:

```bash
mnemosyne init --owner "Your Name"
```

Save the printed **Owner Bearer Token** if you plan to call the HTTP MCP or REST API from scripts or apps. (You can always create or revoke additional scoped tokens later.)

### Custom Data Directory

By default, Mnemosyne stores everything in `~/.mnemosyne`. You can override this with `--data-dir /path/to/dir` or the `MNEMOSYNE_DATA_DIR` environment variable.

### Configuration (`~/.mnemosyne/config.toml`)

```toml
owner = "Your Name"
host = "127.0.0.1"
port = 7749
service_label = "com.mnemosyne.server"

[budgets]
core_default = 800
working_default = 800
ordinary_retrieval = 1000
complex_retrieval = 1200
historical_max = 3000
combined_target = 3000

[ollama]
enabled = true
base_url = "http://127.0.0.1:11434"
embedding_model = "bge-m3"
extraction_model = "qwen3:1.7b"
timeout_secs = 60

[mirror]
auto_sync = true
sync_project_handoffs = true
```

---

## 4. Optional: Enable Local Semantic Embeddings

If you have Ollama installed, pull `bge-m3` (or another embedding model configured in `config.toml`):

```bash
ollama pull bge-m3
mnemosyne reindex
```

Mnemosyne automatically combines SQLite FTS5 keyword matches with vector cosine similarity using Reciprocal Rank Fusion (RRF). If Ollama is stopped, Mnemosyne seamlessly falls back to FTS5 without failing requests.

---

## 5. Run the Server

### Foreground (Quick Test)

```bash
mnemosyne serve
```

- **Web UI:** `http://127.0.0.1:7749/`
- **Health Check:** `http://127.0.0.1:7749/healthz`
- **OpenAPI 3.1 Spec:** `http://127.0.0.1:7749/openapi.json`
- **Streamable HTTP MCP:** `http://127.0.0.1:7749/mcp`

---

## 6. Run in the Background

### macOS (`launchd`)

1. Create `~/Library/LaunchAgents/com.mnemosyne.server.plist` (replace `/Users/YOU` with your actual home path):

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key>
  <string>com.mnemosyne.server</string>
  <key>ProgramArguments</key>
  <array>
    <string>/Users/YOU/.cargo/bin/mnemosyne</string>
    <string>serve</string>
  </array>
  <key>RunAtLoad</key>
  <true/>
  <key>KeepAlive</key>
  <true/>
  <key>StandardOutPath</key>
  <string>/Users/YOU/.mnemosyne/mnemosyne.out.log</string>
  <key>StandardErrorPath</key>
  <string>/Users/YOU/.mnemosyne/mnemosyne.err.log</string>
</dict>
</plist>
```

2. Load and verify:

```bash
launchctl bootstrap "gui/$(id -u)" ~/Library/LaunchAgents/com.mnemosyne.server.plist
curl -s http://127.0.0.1:7749/healthz
```

*(Optional)* You can also run `mnemosyne watchdog` every 60 seconds via a second LaunchAgent to verify `/healthz`, auto-repair drift with `doctor`, and create verified daily SQLite backups under `~/.mnemosyne/backups/`.

### Linux (`systemd --user`)

1. Create `~/.config/systemd/user/mnemosyne.service`:

```ini
[Unit]
Description=Mnemosyne Personal Memory Server
After=network.target

[Service]
ExecStart=%h/.cargo/bin/mnemosyne serve
Restart=on-failure
RestartSec=3

[Install]
WantedBy=default.target
```

2. Enable and start:

```bash
systemctl --user daemon-reload
systemctl --user enable --now mnemosyne.service
curl -s http://127.0.0.1:7749/healthz
```

---

## 7. Updating & Uninstalling

### Update

```bash
git pull
cargo install --path . --force
```

Then restart your background service (`launchctl kickstart -k gui/$(id -u)/com.mnemosyne.server` on macOS, or `systemctl --user restart mnemosyne.service` on Linux). Additive SQLite migrations run automatically on startup.

### Uninstall

1. Stop and remove your `launchd` plist or `systemd` unit.
2. Remove the binary: `cargo uninstall mnemosyne`.
3. *(Optional)* Delete your data directory (`rm -rf ~/.mnemosyne`) after exporting a backup if you want to remove all stored memories.
