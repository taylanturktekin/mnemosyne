PRAGMA foreign_keys = ON;
PRAGMA journal_mode = WAL;

CREATE TABLE IF NOT EXISTS system_state (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS clients (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE,
    token_hash TEXT NOT NULL UNIQUE,
    role TEXT NOT NULL DEFAULT 'client',
    allowed_categories TEXT NOT NULL DEFAULT '["*"]',
    denied_categories TEXT NOT NULL DEFAULT '[]',
    can_read INTEGER NOT NULL DEFAULT 1,
    can_write INTEGER NOT NULL DEFAULT 1,
    can_auto_approve_explicit INTEGER NOT NULL DEFAULT 0,
    can_delete INTEGER NOT NULL DEFAULT 0,
    can_read_archive INTEGER NOT NULL DEFAULT 1,
    can_write_archive INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    revoked_at TEXT
);

CREATE TABLE IF NOT EXISTS categories (
    name TEXT PRIMARY KEY,
    parent TEXT,
    description TEXT NOT NULL DEFAULT '',
    sensitivity TEXT NOT NULL DEFAULT 'shared',
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS core_profile (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'identity',
    visibility TEXT NOT NULL DEFAULT 'shared',
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS working_memory (
    scope TEXT PRIMARY KEY,
    active_objectives TEXT NOT NULL DEFAULT '[]',
    recent_context TEXT NOT NULL DEFAULT '',
    unresolved_questions TEXT NOT NULL DEFAULT '[]',
    source_app TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS memories (
    id TEXT PRIMARY KEY,
    category TEXT NOT NULL,
    memory_type TEXT NOT NULL DEFAULT 'fact',
    content TEXT NOT NULL,
    content_folded TEXT NOT NULL,
    confidence REAL NOT NULL DEFAULT 1.0,
    source_type TEXT NOT NULL DEFAULT 'explicit_user_statement',
    source_app TEXT NOT NULL DEFAULT 'unknown',
    source_session TEXT,
    importance INTEGER NOT NULL DEFAULT 5,
    visibility TEXT NOT NULL DEFAULT 'shared',
    status TEXT NOT NULL DEFAULT 'active',
    version INTEGER NOT NULL DEFAULT 1,
    valid_from TEXT NOT NULL,
    valid_until TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    hit_count INTEGER NOT NULL DEFAULT 0,
    last_hit_at TEXT,
    last_hit_by TEXT
);

CREATE INDEX IF NOT EXISTS idx_memories_category ON memories(category);
CREATE INDEX IF NOT EXISTS idx_memories_status ON memories(status);
CREATE INDEX IF NOT EXISTS idx_memories_valid_until ON memories(valid_until);
CREATE INDEX IF NOT EXISTS idx_memories_updated_at ON memories(updated_at);

CREATE TABLE IF NOT EXISTS memory_versions (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    memory_id TEXT NOT NULL REFERENCES memories(id) ON DELETE CASCADE,
    version INTEGER NOT NULL,
    content TEXT NOT NULL,
    reason TEXT NOT NULL DEFAULT '',
    source_app TEXT NOT NULL DEFAULT 'unknown',
    valid_from TEXT NOT NULL,
    valid_until TEXT,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_memory_versions_memory_id ON memory_versions(memory_id);

CREATE VIRTUAL TABLE IF NOT EXISTS memories_fts USING fts5(
    memory_id UNINDEXED,
    category,
    content,
    content_folded,
    tokenize='unicode61'
);

CREATE TABLE IF NOT EXISTS memory_embeddings (
    memory_id TEXT PRIMARY KEY REFERENCES memories(id) ON DELETE CASCADE,
    model TEXT NOT NULL,
    dims INTEGER NOT NULL,
    vector BLOB NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS memory_relations (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    source_id TEXT NOT NULL REFERENCES memories(id) ON DELETE CASCADE,
    target_id TEXT NOT NULL REFERENCES memories(id) ON DELETE CASCADE,
    relationship TEXT NOT NULL,
    created_by TEXT NOT NULL DEFAULT 'unknown',
    created_at TEXT NOT NULL,
    UNIQUE(source_id, target_id, relationship)
);

CREATE TABLE IF NOT EXISTS projects (
    slug TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'projects',
    objective TEXT NOT NULL DEFAULT '',
    current_status TEXT NOT NULL DEFAULT '',
    latest_decisions TEXT NOT NULL DEFAULT '[]',
    pending_tasks TEXT NOT NULL DEFAULT '[]',
    handoff_path TEXT,
    visibility TEXT NOT NULL DEFAULT 'shared',
    version INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS conversations (
    id TEXT PRIMARY KEY,
    source_app TEXT NOT NULL,
    external_id TEXT,
    title TEXT NOT NULL DEFAULT '',
    started_at TEXT NOT NULL,
    ended_at TEXT,
    summary TEXT,
    extracted_at TEXT,
    visibility TEXT NOT NULL DEFAULT 'shared',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_conversations_source_ext ON conversations(source_app, external_id);
CREATE INDEX IF NOT EXISTS idx_conversations_started_at ON conversations(started_at);

CREATE TABLE IF NOT EXISTS conversation_messages (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    seq INTEGER NOT NULL,
    role TEXT NOT NULL,
    content TEXT NOT NULL,
    content_folded TEXT NOT NULL,
    timestamp TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_conv_messages_conv_id ON conversation_messages(conversation_id, seq);

CREATE VIRTUAL TABLE IF NOT EXISTS archive_fts USING fts5(
    message_id UNINDEXED,
    conversation_id UNINDEXED,
    title,
    content,
    content_folded,
    tokenize='unicode61'
);

CREATE TABLE IF NOT EXISTS forget_requests (
    id TEXT PRIMARY KEY,
    memory_id TEXT NOT NULL,
    reason TEXT NOT NULL,
    requested_by TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending',
    created_at TEXT NOT NULL,
    resolved_at TEXT
);

CREATE TABLE IF NOT EXISTS audit_log (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp TEXT NOT NULL,
    client_name TEXT NOT NULL,
    operation TEXT NOT NULL,
    status TEXT NOT NULL,
    detail TEXT NOT NULL DEFAULT ''
);

CREATE TABLE IF NOT EXISTS action_events (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    timestamp TEXT NOT NULL,
    action_type TEXT NOT NULL,
    summary TEXT NOT NULL,
    target_layer TEXT NOT NULL,
    target_path TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT '',
    record_id TEXT,
    client_name TEXT NOT NULL,
    source_type TEXT NOT NULL DEFAULT '',
    visibility TEXT NOT NULL DEFAULT 'shared',
    status TEXT NOT NULL DEFAULT 'ok',
    reason TEXT,
    before_json TEXT,
    after_json TEXT
);

CREATE INDEX IF NOT EXISTS idx_action_events_id ON action_events(id DESC);
