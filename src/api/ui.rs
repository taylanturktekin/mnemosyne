pub const DASHBOARD_HTML: &str = r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8" />
<meta name="viewport" content="width=device-width, initial-scale=1" />
<link rel="icon" type="image/svg+xml" href="data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 512 512'%3E%3Crect width='512' height='512' rx='96' fill='%230F1117'/%3E%3Cg fill='none' stroke='%23DFBC72' stroke-width='20' stroke-linecap='butt' stroke-linejoin='miter'%3E%3Cpath d='M128 400h42v-32h-34v-40h52v-40h-52v-58a120 120 0 0 1 240 0v58h-52v40h52v40h-34v32h42'/%3E%3Cpath d='M170 264v-34a86 86 0 0 1 172 0v34'/%3E%3C/g%3E%3Cpath fill='%23DFBC72' d='M256 214q5 37 42 42-37 5-42 42-5-37-42-42 37-5 42-42z'/%3E%3C/svg%3E" />
<title>MNEMOSYNE — Personal Memory Server</title>
<style>
  :root {
    --bg: #0b0d13; --surface: #13161f; --surface2: #1b202d; --border: #262c3d;
    --text: #e8ecf6; --muted: #8f9ab2; --accent: #6c8cff; --green: #3ddc97;
    --amber: #f5b942; --red: #ff5c72; --radius: 10px;
  }
  * { box-sizing: border-box; }
  body { margin: 0; font-family: -apple-system, BlinkMacSystemFont, "SF Pro Text", Inter, system-ui, sans-serif; background: var(--bg); color: var(--text); line-height: 1.5; -webkit-font-smoothing: antialiased; }
  header { display: flex; flex-wrap: wrap; align-items: center; justify-content: space-between; gap: 12px; padding: 14px 24px; background: rgba(19,22,31,.92); backdrop-filter: blur(10px); border-bottom: 1px solid var(--border); position: sticky; top: 0; z-index: 10; }
  .brand { display: flex; align-items: center; gap: 10px; }
  .brand-logo { width: 26px; height: 26px; display: block; flex-shrink: 0; }
  .brand h1 { margin: 0; font-size: 16px; font-weight: 700; letter-spacing: 0.1em; }
  .badge { font-size: 11px; padding: 3px 8px; border-radius: 999px; background: var(--surface2); color: var(--muted); border: 1px solid var(--border); font-weight: 500; }
  .badge.ok { color: var(--green); border-color: rgba(61,220,151,.35); background: rgba(61,220,151,.08); }
  .badge.warn { color: var(--amber); border-color: rgba(245,185,66,.35); background: rgba(245,185,66,.08); }
  .badge.danger { color: #fff; background: var(--red); border-color: var(--red); }
  .badge-btn { cursor: pointer; transition: .15s; }
  .badge-btn:hover { filter: brightness(1.15); }
  .controls { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  button { cursor: pointer; border: 1px solid var(--border); background: var(--surface2); color: var(--text); padding: 7px 12px; border-radius: 8px; font-size: 13px; font-weight: 500; transition: .15s; }
  button:hover { border-color: var(--accent); background: #222838; }
  button.primary { background: var(--accent); border-color: var(--accent); color: #0a0d14; font-weight: 600; }
  button.primary:hover { filter: brightness(1.08); background: var(--accent); }
  button.danger { background: rgba(255,92,114,.14); border-color: rgba(255,92,114,.5); color: var(--red); }
  button.danger:hover { border-color: var(--red); background: rgba(255,92,114,.22); }
  button.success { background: rgba(61,220,151,.14); border-color: rgba(61,220,151,.5); color: var(--green); }
  button.success:hover { border-color: var(--green); background: rgba(61,220,151,.22); }
  button.privacy-on { background: rgba(255,92,114,.18); border-color: var(--red); color: #ffd7de; font-weight: 600; }
  .privacy-banner { display: none; background: #5a1120; color: #ffd7de; text-align: center; padding: 10px 16px; font-size: 13px; font-weight: 600; border-bottom: 1px solid var(--red); }
  .privacy-banner.active { display: block; }
  main { width: 100%; max-width: 1120px; margin: 0 auto; padding: 20px 24px 64px; }
  .stats { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px; margin-bottom: 18px; }
  @media (max-width: 720px) { .stats { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  .stat { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 14px 16px; cursor: pointer; transition: border-color .15s, transform .1s; }
  .stat:hover { border-color: var(--accent); transform: translateY(-1px); }
  .stat .label { font-size: 12px; color: var(--muted); font-weight: 500; }
  .stat .val { font-size: 24px; font-weight: 700; margin-top: 2px; font-variant-numeric: tabular-nums; }
  .stat.has-pending { border-color: rgba(245,185,66,.45); }
  .stat.has-pending .val { color: var(--amber); }
  nav.tabs { display: flex; gap: 4px; border-bottom: 1px solid var(--border); margin-bottom: 18px; overflow-x: auto; }
  nav.tabs button { border: none; border-bottom: 2px solid transparent; border-radius: 0; background: transparent; padding: 10px 14px; color: var(--muted); white-space: nowrap; }
  nav.tabs button:hover { color: var(--text); background: transparent; }
  nav.tabs button.active { color: var(--text); border-bottom-color: var(--accent); font-weight: 600; }
  section.panel { display: none; }
  section.panel.active { display: block; }
  .card { background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius); padding: 16px 18px; margin-bottom: 14px; }
  .card h3 { margin: 0 0 10px; font-size: 15px; font-weight: 650; }
  .card-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; margin-bottom: 12px; }
  .card-head h3 { margin: 0; }
  .card-sub { font-size: 12.5px; color: var(--muted); margin-top: 2px; }
  .drawer { display: none; border: 1px solid rgba(108,140,255,.35); background: rgba(19,22,31,.98); }
  .drawer.open { display: block; }
  .row { display: flex; gap: 10px; flex-wrap: wrap; align-items: center; }
  input, select, textarea { background: var(--surface2); border: 1px solid var(--border); color: var(--text); padding: 8px 10px; border-radius: 8px; font-size: 13px; font-family: inherit; }
  input[type="text"], textarea, select { width: 100%; }
  .grid2 { display: grid; grid-template-columns: repeat(auto-fit, minmax(260px, 1fr)); gap: 10px; }
  .grid3 { display: grid; grid-template-columns: repeat(auto-fit, minmax(210px, 1fr)); gap: 10px; }
  .grid4 { display: grid; grid-template-columns: repeat(auto-fit, minmax(190px, 1fr)); gap: 10px; }
  .field { display: flex; flex-direction: column; gap: 4px; min-width: 0; }
  .field-label { font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: .04em; font-weight: 600; }
  .filter-bar { display: grid; grid-template-columns: repeat(auto-fit, minmax(122px, 1fr)); gap: 8px; margin-bottom: 10px; align-items: end; }
  .sort-bar { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; justify-content: space-between; margin-bottom: 12px; padding-top: 8px; border-top: 1px solid var(--border); }
  .sort-group { display: flex; flex-wrap: wrap; gap: 6px; align-items: center; }
  .sort-btn { padding: 5px 10px; font-size: 12px; border-radius: 999px; background: var(--surface2); color: var(--muted); border: 1px solid var(--border); }
  .sort-btn:hover { color: var(--text); border-color: var(--accent); }
  .sort-btn.active { background: rgba(108,140,255,.16); color: var(--accent); border-color: var(--accent); font-weight: 600; }
  .tag-picker { display: flex; flex-wrap: wrap; gap: 6px; padding: 7px 9px; background: var(--surface2); border: 1px solid var(--border); border-radius: 8px; min-height: 38px; align-items: center; }
  .tag-pill { padding: 4px 10px; font-size: 11.5px; border-radius: 999px; background: var(--surface); color: var(--muted); border: 1px solid var(--border); cursor: pointer; font-weight: 500; transition: .15s; }
  .tag-pill:hover { color: var(--text); border-color: var(--accent); }
  .tag-pill.selected { background: rgba(108,140,255,.18); color: var(--accent); border-color: var(--accent); font-weight: 650; }
  .tag-pill.selected.ok { background: rgba(61,220,151,.16); color: var(--green); border-color: rgba(61,220,151,.55); }
  .tag-pill.selected.info { background: rgba(108,140,255,.18); color: var(--accent); border-color: rgba(108,140,255,.6); }
  .tag-pill.selected.warn { background: rgba(245,185,66,.16); color: var(--amber); border-color: rgba(245,185,66,.55); }
  .tag-pill.selected.danger { background: rgba(255,92,114,.16); color: var(--red); border-color: rgba(255,92,114,.55); }
  .list-summary { font-size: 12px; color: var(--muted); }
  .item { border: 1px solid var(--border); background: var(--surface2); border-radius: 8px; padding: 12px; margin-bottom: 10px; }
  .item-clickable { cursor: pointer; transition: border-color .15s, background .15s, transform .1s; }
  .item-clickable:hover { border-color: var(--accent); background: #242a39; transform: translateY(-1px); }
  .item-editing { border-color: var(--accent); background: #1c2231; box-shadow: 0 0 0 1px rgba(108,140,255,.25); }
  .inline-edit-hint { margin-left: auto; font-size: 11px; color: var(--muted); }
  .item-read-hint { margin-left: auto; font-size: 11.5px; color: var(--accent); opacity: .85; }
  .item-meta { display: flex; gap: 8px; flex-wrap: wrap; align-items: center; font-size: 12px; color: var(--muted); margin-bottom: 6px; }
  .item-content { font-size: 14px; white-space: pre-wrap; margin-bottom: 8px; }
  .item-preview { display: -webkit-box; -webkit-line-clamp: 4; -webkit-box-orient: vertical; overflow: hidden; }
  .mono { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; }
  .toast { position: fixed; right: 20px; bottom: 20px; background: var(--surface2); border: 1px solid var(--accent); padding: 10px 16px; border-radius: 8px; display: none; z-index: 99; max-width: 420px; font-size: 13px; }
  .token-box { background: #0c1611; border: 1px solid var(--green); padding: 12px; border-radius: 8px; margin-top: 10px; display: none; }
  .live-dot { display: inline-block; width: 8px; height: 8px; border-radius: 50%; background: var(--green); margin-right: 6px; box-shadow: 0 0 8px var(--green); animation: pulse 2s infinite; }
  @keyframes pulse { 0%,100% { opacity: 1; } 50% { opacity: .35; } }
  .action-row { display: flex; align-items: center; gap: 10px; padding: 11px 13px; border: 1px solid var(--border); background: var(--surface2); border-radius: 8px; margin-bottom: 8px; cursor: pointer; transition: border-color .15s, transform .1s, background .15s; }
  .action-row:hover { border-color: var(--accent); background: #242a39; transform: translateY(-1px); }
  .action-row.fresh { animation: flashNew 1.4s ease-out; }
  @keyframes flashNew { 0% { border-color: var(--green); background: rgba(61,220,151,.18); } 100% { border-color: var(--border); background: var(--surface2); } }
  .action-summary { flex: 1; font-size: 13.5px; color: var(--text); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .action-time { font-size: 11.5px; color: var(--muted); white-space: nowrap; }
  .badge.info { color: var(--accent); border-color: rgba(108,140,255,.4); }
  .badge.proj { color: #c792ea; border-color: rgba(199,146,234,.4); }
  /* Spotcard Modal */
  .spot-overlay { position: fixed; inset: 0; background: rgba(6,8,14,.78); backdrop-filter: blur(6px); display: none; align-items: center; justify-content: center; padding: 20px; z-index: 120; }
  .spot-overlay.open { display: flex; }
  .spot-shell { width: 100%; max-width: 780px; display: flex; flex-direction: column; gap: 12px; max-height: 90vh; }
  .spot-nav { display: none; align-items: center; justify-content: space-between; gap: 10px; }
  .spot-nav.open { display: flex; }
  .spot-nav-left { display: flex; align-items: center; gap: 8px; }
  .spot-nav button { background: rgba(23,26,35,.92); border-color: var(--border); padding: 7px 14px; border-radius: 10px; font-size: 13px; }
  .spot-nav button:disabled { opacity: .4; cursor: not-allowed; }
  .spot-counter { padding: 6px 12px; border-radius: 999px; background: rgba(23,26,35,.92); border: 1px solid var(--border); font-size: 12.5px; color: var(--text); font-weight: 600; font-variant-numeric: tabular-nums; }
  .spot-close-btn { border-color: var(--accent) !important; color: var(--text); font-weight: 600; }
  .spotcard { width: 100%; max-height: 82vh; overflow-y: auto; background: var(--surface); border: 1px solid rgba(108,140,255,.45); border-radius: 16px; box-shadow: 0 24px 64px rgba(0,0,0,.65); padding: 22px 24px; }
  .spot-head { display: flex; justify-content: space-between; align-items: flex-start; gap: 12px; border-bottom: 1px solid var(--border); padding-bottom: 12px; margin-bottom: 14px; }
  .spot-path { background: var(--surface2); border: 1px solid var(--border); border-radius: 8px; padding: 10px 12px; margin-bottom: 14px; font-size: 13px; overflow-wrap: anywhere; word-break: break-word; }
  .spot-grid { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: 8px; margin-bottom: 14px; }
  .spot-kv { background: var(--surface2); border: 1px solid var(--border); border-radius: 8px; padding: 8px 10px; font-size: 12px; min-width: 0; overflow-wrap: anywhere; word-break: break-word; }
  .spot-kv .k { color: var(--muted); font-size: 11px; margin-bottom: 2px; }
  .diff-box { border-radius: 12px; padding: 16px 18px; margin-bottom: 14px; border: 1px solid var(--border); background: #121620; }
  .diff-added { background: rgba(61,220,151,.05); border-color: rgba(61,220,151,.35); }
  .diff-removed { background: rgba(255,92,114,.05); border-color: rgba(255,92,114,.35); }
  .diff-label { font-size: 11px; font-weight: 700; letter-spacing: .06em; text-transform: uppercase; margin-bottom: 10px; padding-bottom: 8px; border-bottom: 1px solid rgba(42,48,64,.75); }
  pre.raw-json { background: #0c0e14; border: 1px solid var(--border); border-radius: 8px; padding: 10px; overflow-x: auto; font-size: 11.5px; color: #b7c2da; white-space: pre-wrap; word-break: break-word; }
  /* Memory Human Reader Spotcard */
  .reader-top { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; margin-bottom: 12px; }
  .reader-badges { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .reader-time { font-size: 12.5px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .reader-title { font-size: 19px; font-weight: 700; line-height: 1.35; margin: 0 0 14px; color: #f3f6ff; letter-spacing: -.01em; }
  .reader-box { background: #121620; border: 1px solid var(--border); border-radius: 12px; padding: 18px 20px; margin-bottom: 16px; }
  .reader-p { margin: 0 0 12px; font-size: 14.5px; line-height: 1.72; color: #dbe2f1; overflow-wrap: anywhere; }
  .reader-p:last-child { margin-bottom: 0; }
  .reader-p strong, .reader-li strong { color: #f4f7ff; font-weight: 650; }
  .reader-sec { margin: 14px 0 0; padding-top: 12px; border-top: 1px solid rgba(42,48,64,.85); }
  .reader-sec:first-child { margin-top: 0; padding-top: 0; border-top: none; }
  .reader-sec-title { font-size: 13.5px; font-weight: 700; color: #f3f6ff; margin: 0 0 8px; }
  .reader-ul { margin: 0 0 10px; padding: 0; list-style: none; display: flex; flex-direction: column; gap: 7px; }
  .reader-ul:last-child { margin-bottom: 0; }
  .reader-li { position: relative; padding-left: 16px; font-size: 14px; line-height: 1.65; color: #dbe2f1; overflow-wrap: anywhere; }
  .reader-li::before { content: "•"; position: absolute; left: 2px; top: 0; color: var(--accent); font-weight: 700; }
  .reader-code { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; background: rgba(108,140,255,.11); border: 1px solid rgba(108,140,255,.22); color: #cdd9ff; padding: 1px 6px; border-radius: 5px; overflow-wrap: anywhere; word-break: break-word; }
  .reader-link { display: inline-flex; align-items: center; gap: 3px; font-size: 12.5px; color: #8da8ff; background: rgba(108,140,255,.12); border: 1px solid rgba(108,140,255,.32); padding: 1px 8px; border-radius: 999px; text-decoration: none; vertical-align: baseline; }
  .reader-link:hover { background: rgba(108,140,255,.24); color: #fff; }
  .reader-mem-ref { display: inline; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; font-size: 12px; color: #c792ea; background: rgba(199,146,234,.12); border: 1px solid rgba(199,146,234,.32); padding: 1px 6px; border-radius: 5px; cursor: pointer; }
  .reader-mem-ref:hover { background: rgba(199,146,234,.25); color: #fff; }
  .num-pos { color: var(--green); font-weight: 600; }
  .num-neg { color: var(--red); font-weight: 600; }
  .reader-note { display: flex; align-items: center; gap: 8px; padding: 9px 12px; border-radius: 8px; background: rgba(147,157,180,.07); border: 1px solid rgba(42,48,64,.8); font-size: 12px; color: var(--muted); margin-top: 12px; }
  .reader-footer { display: flex; justify-content: space-between; align-items: center; gap: 10px; flex-wrap: wrap; padding-top: 12px; border-top: 1px solid var(--border); }
  .reader-footer-pills { display: flex; gap: 6px; flex-wrap: wrap; align-items: center; }
  .reader-footer-actions { display: flex; gap: 8px; align-items: center; flex-wrap: wrap; }
</style>
</head>
<body>
<header>
  <div class="brand">
    <svg class="brand-logo" xmlns="http://www.w3.org/2000/svg" viewBox="96 80 320 352" aria-hidden="true">
      <g fill="none" stroke="#DFBC72" stroke-width="19" stroke-linecap="butt" stroke-linejoin="miter">
        <path d="M 128 400 L 170 400 L 170 368 L 136 368 L 136 328 L 188 328 L 188 288 L 136 288 L 136 230 A 120 120 0 0 1 376 230 L 376 288 L 324 288 L 324 328 L 376 328 L 376 368 L 342 368 L 342 400 L 384 400"/>
        <path d="M 170 264 L 170 230 A 86 86 0 0 1 342 230 L 342 264"/>
      </g>
      <path fill="#DFBC72" d="M 256 214 Q 261 251 298 256 Q 261 261 256 298 Q 251 261 214 256 Q 251 251 256 214 Z"/>
    </svg>
    <h1>MNEMOSYNE</h1>
    <span class="badge">v__MNEMOSYNE_VERSION__</span>
    <span id="healthBadge" class="badge ok badge-btn" title="Open Health & Diagnostics" onclick="jumpToTab('health')">Health: Checking...</span>
  </div>
  <div class="controls">
    <button id="privacyBtn" onclick="togglePrivacy()">Privacy: OFF</button>
    <button onclick="openBackupSpotcard()">Backup</button>
    <button onclick="refreshAll()" title="Refresh all views">&#8635;</button>
  </div>
</header>
<div id="alertBanner" class="privacy-banner" style="background:#5c2800;border-bottom-color:var(--amber);color:#ffe8c2"></div>
<div id="privacyBanner" class="privacy-banner">
  PRIVACY MODE ACTIVE — Persistent memory saves, updates, archiving, and extraction are paused.
</div>
<main>
  <div class="stats">
    <div class="stat" onclick="jumpToTab('memories')"><div class="label">Active Memories</div><div id="stActive" class="val">-</div></div>
    <div class="stat" id="statPendingCard" onclick="jumpToTab('approvals')"><div class="label">Pending Approvals</div><div id="stPending" class="val">-</div></div>
    <div class="stat" onclick="jumpToTab('projects')"><div class="label">Projects</div><div id="stProjects" class="val">-</div></div>
    <div class="stat" onclick="jumpToTab('archive')"><div class="label">Archived Conversations</div><div id="stArchive" class="val">-</div></div>
  </div>

  <nav class="tabs">
    <button data-tab="actions" class="active" onclick="showTab('actions', this)"><span class="live-dot"></span>Activity <span id="actionsUnread" class="badge ok" style="display:none;margin-left:4px">0</span></button>
    <button data-tab="approvals" onclick="showTab('approvals', this)">Approvals <span id="approvalsBadge" class="badge warn" style="display:none;margin-left:4px">0</span></button>
    <button data-tab="memories" onclick="showTab('memories', this)">Memories</button>
    <button data-tab="core" onclick="showTab('core', this)">Core &amp; Working</button>
    <button data-tab="projects" onclick="showTab('projects', this)">Projects</button>
    <button data-tab="archive" onclick="showTab('archive', this)">Archive</button>
    <button data-tab="clients" onclick="showTab('clients', this)">Clients</button>
    <button data-tab="health" onclick="showTab('health', this)">Health</button>
  </nav>

  <!-- ACTIONS (LIVE FEED + SPOTCARD) -->
  <section id="tab-actions" class="panel active">
    <div class="card">
      <div class="row" style="justify-content:space-between;margin-bottom:12px">
        <div>
          <h3 style="margin:0">Live Memory Actions</h3>
          <div id="streamStatus" style="font-size:12px;color:var(--muted);margin-top:2px">
            <span class="live-dot"></span>Connecting live stream...
          </div>
        </div>
        <div class="row">
          <input id="actionSearch" type="text" style="width:230px" placeholder="Filter actions..." oninput="renderActions()" />
          <select id="actionFilter" style="width:155px" onchange="renderActions()">
            <option value="all">All actions</option>
            <option value="memory_added">Added</option>
            <option value="memory_updated">Updated</option>
            <option value="memory_pending">Pending</option>
            <option value="memory_approved">Approved</option>
            <option value="memory_rejected">Rejected</option>
            <option value="memory_deleted">Deleted</option>
            <option value="project_updated">Projects</option>
            <option value="core_updated">Core Profile</option>
            <option value="working_updated">Working Memory</option>
            <option value="archive_ingested">Archive</option>
          </select>
        </div>
      </div>
      <div id="actionsList">Loading live actions...</div>
    </div>
  </section>

  <!-- APPROVALS -->
  <section id="tab-approvals" class="panel">
    <div class="card">
      <h3>Pending Memory Submissions</h3>
      <div id="pendingList">Loading...</div>
    </div>
    <div class="card">
      <h3>Pending Forget Requests</h3>
      <div id="forgetList">Loading...</div>
    </div>
  </section>

  <!-- MEMORIES -->
  <section id="tab-memories" class="panel">
    <div id="addMemoryDrawer" class="card drawer">
      <div class="card-head">
        <h3>Add Memory</h3>
        <button onclick="toggleDrawer('addMemoryDrawer', false)">Cancel</button>
      </div>
      <div class="grid4">
        <div class="field">
          <label class="field-label" for="newCat">Category</label>
          <select id="newCat" onchange="onNewCatChange()">
            <option value="preferences.communication">preferences.communication</option>
            <option value="__custom__">+ New custom category...</option>
          </select>
          <input id="newCatCustom" type="text" placeholder="Enter new category (e.g. technology.audio)" style="display:none;margin-top:4px" />
        </div>
        <div class="field">
          <label class="field-label" for="newType">Type</label>
          <select id="newType">
            <option value="fact">fact</option>
            <option value="preference">preference</option>
            <option value="decision">decision</option>
            <option value="event">event</option>
            <option value="commitment">commitment</option>
            <option value="goal">goal</option>
            <option value="note">note</option>
          </select>
        </div>
        <div class="field">
          <label class="field-label" for="newVis">Visibility</label>
          <select id="newVis">
            <option value="shared">shared</option>
            <option value="restricted">restricted</option>
            <option value="private">private</option>
          </select>
        </div>
        <div class="field">
          <label class="field-label" for="newImp">Importance (1–10)</label>
          <select id="newImp">
            <option value="10">10 — Critical</option>
            <option value="9">9 — Very High</option>
            <option value="8">8 — High</option>
            <option value="7" selected>7 — Default</option>
            <option value="6">6 — Standard</option>
            <option value="5">5 — Medium</option>
            <option value="4">4 — Low-Medium</option>
            <option value="3">3 — Low</option>
            <option value="2">2 — Very Low</option>
            <option value="1">1 — Minimal</option>
          </select>
        </div>
      </div>
      <div style="margin-top:10px">
        <textarea id="newContent" rows="2" placeholder="Store a durable fact, preference, or decision..."></textarea>
      </div>
      <div class="row" style="margin-top:10px">
        <button class="primary" onclick="addMemory()">Save Memory</button>
      </div>
    </div>

    <div class="card">
      <div class="card-head">
        <div>
          <h3>Memories</h3>
          <div class="card-sub">Hybrid keyword + local vector search across durable memory records.</div>
        </div>
        <button class="primary" onclick="toggleDrawer('addMemoryDrawer')">+ Add Memory</button>
      </div>
      <div class="row" style="margin-bottom:10px">
        <input id="searchQuery" type="text" style="flex:1" placeholder="Search memories (hybrid keyword + semantic)..." onkeydown="if(event.key==='Enter') searchMemories()" />
        <button class="primary" onclick="searchMemories()">Search</button>
        <button onclick="showAllMemories()">Show All</button>
      </div>
      <div class="filter-bar">
        <div class="field">
          <label class="field-label" for="memFilterCat">Category</label>
          <select id="memFilterCat" onchange="onMemoryFilterChange()">
            <option value="">All categories</option>
          </select>
        </div>
        <div class="field">
          <label class="field-label" for="memFilterType">Type</label>
          <select id="memFilterType" onchange="applyMemoryView()">
            <option value="">All types</option>
            <option value="fact">fact</option>
            <option value="preference">preference</option>
            <option value="decision">decision</option>
            <option value="event">event</option>
            <option value="commitment">commitment</option>
            <option value="goal">goal</option>
            <option value="note">note</option>
            <option value="project_update">project_update</option>
          </select>
        </div>
        <div class="field">
          <label class="field-label" for="memFilterVis">Visibility</label>
          <select id="memFilterVis" onchange="applyMemoryView()">
            <option value="">All visibility</option>
            <option value="shared">shared</option>
            <option value="restricted">restricted</option>
            <option value="private">private</option>
          </select>
        </div>
        <div class="field">
          <label class="field-label" for="memFilterStatus">Status</label>
          <select id="memFilterStatus" onchange="onMemoryFilterChange()">
            <option value="active" selected>Active only</option>
            <option value="all">All statuses</option>
            <option value="pending_approval">Pending</option>
            <option value="superseded">Superseded</option>
            <option value="rejected">Rejected</option>
          </select>
        </div>
        <div class="field">
          <label class="field-label" for="memFilterImp">Importance</label>
          <select id="memFilterImp" onchange="applyMemoryView()">
            <option value="">Any importance</option>
            <option value="high">High (8–10)</option>
            <option value="med">Medium (5–7)</option>
            <option value="low">Low (1–4)</option>
          </select>
        </div>
        <div class="field">
          <label class="field-label" for="memFilterHits">Bot Hits</label>
          <select id="memFilterHits" onchange="applyMemoryView()">
            <option value="">Any hits</option>
            <option value="hit">Has hits (&gt;0)</option>
            <option value="never">Never hit (0)</option>
          </select>
        </div>
        <div class="field" style="flex:0 0 auto">
          <span class="field-label">&nbsp;</span>
          <button onclick="resetMemoryFilters()" style="width:100%">Reset Filters</button>
        </div>
      </div>
      <div class="sort-bar">
        <div class="sort-group">
          <span style="font-size:12px;color:var(--muted);margin-right:2px">Sort:</span>
          <button id="sortBtn-relevance" class="sort-btn" style="display:none" onclick="setMemorySort('relevance')">Relevance</button>
          <button id="sortBtn-updated" class="sort-btn active" onclick="setMemorySort('updated')">Updated ↓</button>
          <button id="sortBtn-created" class="sort-btn" onclick="setMemorySort('created')">Created</button>
          <button id="sortBtn-importance" class="sort-btn" onclick="setMemorySort('importance')">Importance</button>
          <button id="sortBtn-hits" class="sort-btn" onclick="setMemorySort('hits')">Hits</button>
          <button id="sortBtn-category" class="sort-btn" onclick="setMemorySort('category')">Category</button>
        </div>
        <span id="memoryCountInfo" class="list-summary"></span>
      </div>
      <div id="memoryList">Loading...</div>
    </div>
  </section>

  <!-- CORE & WORKING -->
  <section id="tab-core" class="panel">
    <div id="addCoreDrawer" class="card drawer">
      <div class="card-head">
        <h3>Add / Update Core Entry</h3>
        <button onclick="toggleDrawer('addCoreDrawer', false)">Cancel</button>
      </div>
      <div class="grid2" style="margin-bottom:10px">
        <div class="field">
          <label class="field-label" for="coreKey">Key</label>
          <select id="coreKey" onchange="onCoreKeyChange()">
            <option value="">Select a key...</option>
            <option value="__custom__">+ New custom key...</option>
          </select>
          <input id="coreKeyCustom" type="text" placeholder="Enter new key (e.g. work_style, languages)" style="display:none;margin-top:4px" />
        </div>
        <div class="field">
          <label class="field-label" for="coreCat">Category</label>
          <select id="coreCat" onchange="onCoreCatChange()">
            <option value="preferences.work">preferences.work</option>
            <option value="__custom__">+ New custom category...</option>
          </select>
          <input id="coreCatCustom" type="text" placeholder="Enter new category (e.g. preferences.work)" style="display:none;margin-top:4px" />
        </div>
      </div>
      <textarea id="coreVal" rows="2" placeholder="Compact value loaded at the start of every session..."></textarea>
      <div style="margin-top:10px"><button class="primary" onclick="saveCoreEntry()">Save Core Entry</button></div>
    </div>

    <div class="card">
      <div class="card-head">
        <div>
          <h3>Core Profile</h3>
          <div class="card-sub">Compact identity and preferences loaded at session start. Click any entry to edit.</div>
        </div>
        <button class="primary" onclick="toggleDrawer('addCoreDrawer')">+ Add Core Entry</button>
      </div>
      <div id="coreList"></div>
    </div>
    <div class="card">
      <div class="card-head">
        <div>
          <h3>Working Memory</h3>
          <div class="card-sub">Short-term focus, active objectives, and open questions across sessions.</div>
        </div>
      </div>
      <div id="workingCard">Loading...</div>
    </div>
  </section>

  <!-- PROJECTS -->
  <section id="tab-projects" class="panel">
    <div id="addProjectDrawer" class="card drawer">
      <div class="card-head">
        <h3>New / Update Project</h3>
        <button onclick="toggleDrawer('addProjectDrawer', false)">Cancel</button>
      </div>
      <div class="grid2">
        <div class="field">
          <label class="field-label" for="projSelect">Project</label>
          <select id="projSelect" onchange="onProjSelectChange()">
            <option value="__new__">+ New project...</option>
          </select>
          <input id="projNameCustom" type="text" placeholder="Project name (e.g. my-app)" style="margin-top:4px" />
        </div>
        <div class="field">
          <label class="field-label" for="projVis">Visibility</label>
          <select id="projVis">
            <option value="shared">shared</option>
            <option value="restricted">restricted</option>
            <option value="private">private</option>
          </select>
        </div>
      </div>
      <div class="field" style="margin-top:10px">
        <span class="field-label">Lifecycle Status</span>
        <div id="projLifePicker" class="tag-picker"></div>
      </div>
      <div class="grid2" style="margin-top:10px">
        <div class="field">
          <label class="field-label" for="projObj">Objective</label>
          <input id="projObj" type="text" placeholder="Short project objective..." />
        </div>
        <div class="field">
          <label class="field-label" for="projHandoff">Handoff Markdown Path (Optional)</label>
          <input id="projHandoff" type="text" placeholder="/path/to/repo/HANDOFF.md" />
        </div>
      </div>
      <div class="field" style="margin-top:10px">
        <label class="field-label" for="projStatus">Current Status</label>
        <textarea id="projStatus" rows="2" placeholder="Current status..."></textarea>
      </div>
      <div class="grid2" style="margin-top:10px">
        <div class="field">
          <label class="field-label" for="projDec">Latest Decisions (one per line)</label>
          <textarea id="projDec" rows="3" placeholder="One decision per line..."></textarea>
        </div>
        <div class="field">
          <label class="field-label" for="projTasks">Pending Tasks (one per line)</label>
          <textarea id="projTasks" rows="3" placeholder="One pending task per line..."></textarea>
        </div>
      </div>
      <div class="row" style="margin-top:10px">
        <button class="primary" onclick="saveProject()">Save Project</button>
        <button onclick="resetProjectForm()">Clear Form</button>
      </div>
    </div>

    <div class="card">
      <div class="card-head">
        <div>
          <h3>Tracked Projects</h3>
          <div class="card-sub">Cross-session project summaries synced to Markdown exports and optional HANDOFF.md files.</div>
        </div>
        <button class="primary" onclick="toggleDrawer('addProjectDrawer')">+ New Project</button>
      </div>
      <div class="row" style="margin-bottom:10px">
        <input id="projSearch" type="text" style="flex:1" placeholder="Filter projects by name, objective, status, decisions, or tasks..." oninput="applyProjectView()" />
      </div>
      <div class="filter-bar">
        <div class="field">
          <label class="field-label" for="projFilterLife">Lifecycle</label>
          <select id="projFilterLife" onchange="applyProjectView()">
            <option value="">All statuses</option>
            <option value="active">Active</option>
            <option value="stable">Stable</option>
            <option value="paused">Paused</option>
            <option value="archived">Archived</option>
          </select>
        </div>
        <div class="field">
          <label class="field-label" for="projFilterVis">Visibility</label>
          <select id="projFilterVis" onchange="applyProjectView()">
            <option value="">All visibility</option>
            <option value="shared">shared</option>
            <option value="restricted">restricted</option>
            <option value="private">private</option>
          </select>
        </div>
        <div class="field">
          <label class="field-label" for="projFilterTasks">Pending Tasks</label>
          <select id="projFilterTasks" onchange="applyProjectView()">
            <option value="">Any</option>
            <option value="has">Has pending tasks</option>
            <option value="none">No pending tasks</option>
          </select>
        </div>
        <div class="field" style="flex:0 0 auto">
          <span class="field-label">&nbsp;</span>
          <button onclick="resetProjectFilters()" style="width:100%">Reset Filters</button>
        </div>
      </div>
      <div class="sort-bar">
        <div class="sort-group">
          <span style="font-size:12px;color:var(--muted);margin-right:2px">Sort:</span>
          <button id="projSortBtn-updated" class="sort-btn active" onclick="setProjectSort('updated')">Updated ↓</button>
          <button id="projSortBtn-lifecycle" class="sort-btn" onclick="setProjectSort('lifecycle')">Lifecycle</button>
          <button id="projSortBtn-name" class="sort-btn" onclick="setProjectSort('name')">Name</button>
          <button id="projSortBtn-version" class="sort-btn" onclick="setProjectSort('version')">Version</button>
        </div>
        <span id="projectCountInfo" class="list-summary"></span>
      </div>
      <div id="projectList">Loading...</div>
    </div>
  </section>

  <!-- ARCHIVE & EXTRACTION -->
  <section id="tab-archive" class="panel">
    <div class="card">
      <h3>Local Ollama Distillation Pipeline</h3>
      <p style="font-size:13px;color:var(--muted);margin-top:0">
        Analyzes unextracted conversations in the archive using your local Ollama model and queues candidate memories into <strong>Approvals</strong>.
      </p>
      <div class="row">
        <input id="extractModel" type="text" style="max-width:220px" placeholder="Model override (optional)" />
        <input id="extractLimit" type="number" style="max-width:100px" value="5" min="1" max="50" />
        <button class="primary" onclick="runExtraction()">Run Local Extraction</button>
      </div>
    </div>
    <div class="card">
      <h3>Archived Conversations</h3>
      <div id="archiveList">Loading...</div>
    </div>
  </section>

  <!-- CLIENTS & ACLS -->
  <section id="tab-clients" class="panel">
    <div id="addClientDrawer" class="card drawer">
      <div class="card-head">
        <h3>Create Client Token &amp; Category Permissions</h3>
        <button onclick="toggleDrawer('addClientDrawer', false)">Cancel</button>
      </div>
      <div class="grid2">
        <input id="cliName" type="text" placeholder="Client name (e.g. claude-desktop, cursor, my-app)" />
        <select id="cliRole">
          <option value="client">client (scoped)</option>
          <option value="owner">owner (full access)</option>
        </select>
        <input id="cliAllow" type="text" value="identity,preferences,education,technology,projects,plans,interests" placeholder="Allowed categories (comma separated or *)" />
        <input id="cliDeny" type="text" value="finance,medical,people" placeholder="Denied categories (comma separated)" />
      </div>
      <div class="row" style="margin-top:10px">
        <label><input id="cliAuto" type="checkbox" checked /> Auto-approve explicit user statements</label>
        <button class="primary" onclick="createClient()">Create Token</button>
      </div>
      <div id="newTokenBox" class="token-box mono"></div>
    </div>
    <div class="card">
      <div class="card-head">
        <div>
          <h3>Registered Clients</h3>
          <div class="card-sub">Per-client bearer tokens and category allow/deny ACLs.</div>
        </div>
        <button class="primary" onclick="toggleDrawer('addClientDrawer')">+ New Client Token</button>
      </div>
      <div id="clientList">Loading...</div>
    </div>
  </section>

  <!-- HEALTH & DOCTOR -->
  <section id="tab-health" class="panel">
    <div class="card">
      <h3>System Health &amp; Maintenance</h3>
      <div id="watchdogSummary" style="font-size:13px;color:var(--muted);margin-bottom:12px">Loading...</div>
      <div class="row">
        <button class="primary" onclick="runDoctor(true)">Run Doctor (Auto-Fix)</button>
        <button onclick="runDoctor(false)">Diagnose Only</button>
        <button onclick="syncMirror()">Rebuild Markdown Mirror</button>
      </div>
    </div>
    <div class="card">
      <h3>Latest Doctor Diagnostics</h3>
      <div id="doctorChecks">No doctor run recorded yet. Click "Run Doctor" above.</div>
    </div>
  </section>
</main>
<div id="spotOverlay" class="spot-overlay" onclick="if(event.target===this) closeSpotcard()">
  <div class="spot-shell">
    <div id="spotNav" class="spot-nav">
      <div class="spot-nav-left">
        <button id="spotPrevBtn" onclick="stepSpotcard(-1)">&larr; Previous</button>
        <span id="spotCounter" class="spot-counter">1 / 1</span>
        <button id="spotNextBtn" onclick="stepSpotcard(1)">Next &rarr;</button>
      </div>
      <button class="spot-close-btn" onclick="closeSpotcard()">&times; Close</button>
    </div>
    <div class="spotcard" id="spotcardBody"></div>
  </div>
</div>
<div id="toast" class="toast"></div>

<script>
let privacyMode = false;
let actionEvents = [];
let activeTabName = 'actions';
let unreadActions = 0;

function toast(msg) {
  const el = document.getElementById('toast');
  el.textContent = msg;
  el.style.display = 'block';
  setTimeout(() => el.style.display = 'none', 3600);
}

const ADMIN_TOKEN = "__MNEMOSYNE_ADMIN_TOKEN__";

async function api(path, opts = {}) {
  const res = await fetch(path, {
    headers: {
      'Content-Type': 'application/json',
      'X-Mnemosyne-Admin': ADMIN_TOKEN,
      ...(opts.headers || {})
    },
    ...opts
  });
  if (!res.ok) {
    let msg = 'HTTP ' + res.status;
    try {
      const err = await res.json();
      if (err && err.message) msg = err.message;
    } catch (_) {}
    toast('Error: ' + msg);
    throw new Error(msg);
  }
  return res.json();
}

function toggleDrawer(id, forceState) {
  const el = document.getElementById(id);
  if (!el) return;
  const open = typeof forceState === 'boolean' ? forceState : !el.classList.contains('open');
  el.classList.toggle('open', open);
}

function jumpToTab(name) {
  const btn = document.querySelector(`nav.tabs button[data-tab="${name}"]`);
  showTab(name, btn);
}

function showTab(name, btn) {
  activeTabName = name;
  document.querySelectorAll('section.panel').forEach(p => p.classList.remove('active'));
  document.querySelectorAll('nav.tabs button').forEach(b => b.classList.remove('active'));
  document.getElementById('tab-' + name).classList.add('active');
  if (btn) btn.classList.add('active');
  if (name === 'actions') {
    unreadActions = 0;
    const b = document.getElementById('actionsUnread');
    b.style.display = 'none';
    b.textContent = '0';
  }
}

function actionBadgeMeta(t) {
  switch (t) {
    case 'memory_added': return ['ADDED', 'ok'];
    case 'memory_approved': return ['APPROVED', 'ok'];
    case 'memory_rejected': return ['REJECTED', 'danger'];
    case 'memory_pending': return ['PENDING', 'warn'];
    case 'memory_updated': return ['UPDATED', 'info'];
    case 'memory_deleted': return ['DELETED', 'danger'];
    case 'project_updated': return ['PROJECT', 'proj'];
    case 'core_updated': return ['CORE', 'info'];
    case 'working_updated': return ['WORKING', 'info'];
    case 'archive_ingested': return ['ARCHIVE', ''];
    default: return [t.toUpperCase(), ''];
  }
}

function pendingResolutionFor(ev) {
  if (!ev || ev.action_type !== 'memory_pending' || !ev.record_id) return null;
  for (const other of actionEvents) {
    if (other.record_id !== ev.record_id || other.id <= ev.id) continue;
    if (other.action_type === 'memory_rejected') return ['REJECTED', 'danger'];
    if (other.action_type === 'memory_approved') return ['APPROVED', 'ok'];
    if (other.action_type === 'memory_deleted') return ['DELETED', 'danger'];
  }
  const mem = loadedMemories.find(m => m.id === ev.record_id);
  if (mem) {
    if (mem.status === 'rejected') return ['REJECTED', 'danger'];
    if (mem.status === 'active' || mem.status === 'superseded') return ['APPROVED', 'ok'];
  }
  return null;
}

function formatShortTime(iso) {
  if (!iso) return '';
  const d = new Date(iso);
  if (isNaN(d.getTime())) return iso;
  return d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit', second: '2-digit' });
}

async function loadActions() {
  const list = await api('/admin/actions?limit=150');
  actionEvents = Array.isArray(list) ? list : [];
  renderActions();
}

let currentFilteredActions = [];
let activeActionIndex = -1;

function renderActions(freshId = null) {
  const el = document.getElementById('actionsList');
  const q = (document.getElementById('actionSearch')?.value || '').trim().toLowerCase();
  const kind = document.getElementById('actionFilter')?.value || 'all';
  const filtered = actionEvents.filter(e => {
    if (kind !== 'all' && e.action_type !== kind) return false;
    if (q) {
      const hay = `${e.summary} ${e.category} ${e.target_layer} ${e.target_path} ${e.client_name} ${e.record_id || ''}`.toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });
  currentFilteredActions = filtered;
  if (!filtered.length) {
    el.innerHTML = '<div style="color:var(--muted);font-size:13px">No memory actions recorded yet. Add a memory, update a project, or let an AI client save to Mnemosyne to see live entries here.</div>';
    return;
  }
  el.innerHTML = filtered.map(e => {
    const [label, cls] = actionBadgeMeta(e.action_type);
    const res = pendingResolutionFor(e);
    const badgeHtml = res
      ? `<span class="badge" style="opacity:.75">${esc(label)}</span><span class="badge ${res[1]}">&rarr; ${esc(res[0])}</span>`
      : `<span class="badge ${cls}">${esc(label)}</span>`;
    const isFresh = freshId && e.id === freshId;
    return `
      <div class="action-row ${isFresh ? 'fresh' : ''}" onclick="openSpotcard(${e.id})">
        ${badgeHtml}
        <span class="action-summary" title="${esc(e.summary)}">${esc(e.summary)}</span>
        <span class="badge mono">${esc(e.client_name)}</span>
        <span class="action-time" title="${esc(e.timestamp)}">${esc(formatShortTime(e.timestamp))}</span>
      </div>`;
  }).join('');
}

function actionHumanTitle(ev, label) {
  const after = ev.after_json || {};
  const before = ev.before_json || {};
  const catLabel = ev.category ? humanCategoryTitle(ev.category) : (ev.target_layer || 'Memory');
  const verDiff = (before.version && after.version && before.version !== after.version)
    ? ` (v${before.version} → v${after.version})`
    : (after.version ? ` (v${after.version})` : '');

  if (ev.action_type === 'project_updated' && after.name) {
    return `Project Updated — ${after.name}${verDiff}`;
  }
  if (ev.action_type === 'core_updated' && after.key) {
    return `Core Profile Updated — ${after.key}`;
  }
  if (ev.action_type === 'working_updated') {
    return `Working Memory Updated (${after.scope || 'global'})`;
  }
  if (ev.action_type === 'archive_ingested' && after.title) {
    return `Archive Ingested — ${after.title}`;
  }
  const verbMap = {
    ADDED: 'Added Memory',
    UPDATED: 'Updated Memory',
    PENDING: 'Pending Memory',
    APPROVED: 'Approved Memory',
    REJECTED: 'Rejected Memory',
    DELETED: 'Deleted Memory'
  };
  if (verbMap[label]) {
    return `${verbMap[label]} — ${catLabel}${verDiff}`;
  }
  return ev.summary || `${label} — ${catLabel}`;
}

function extractActionText(obj) {
  if (!obj) return '';
  if (typeof obj === 'string') return obj;
  if (typeof obj.content === 'string') return obj.content;
  if (typeof obj.current_status === 'string') return obj.current_status;
  if (typeof obj.value === 'string') return obj.value;
  if (typeof obj.recent_context === 'string') return obj.recent_context;
  if (typeof obj.objective === 'string') return obj.objective;
  return JSON.stringify(obj, null, 2);
}

function openSpotcard(id) {
  let idx = currentFilteredActions.findIndex(x => x.id === id);
  const ev = idx >= 0 ? currentFilteredActions[idx] : actionEvents.find(x => x.id === id);
  if (!ev) return;

  activeMemoryIndex = -1;
  activeProjectIndex = -1;
  activeActionIndex = idx;
  if (idx >= 0) {
    setSpotNav(true, idx, currentFilteredActions.length);
  } else {
    setSpotNav(false);
  }

  const [label, cls] = actionBadgeMeta(ev.action_type);
  const pendingRes = pendingResolutionFor(ev);
  const before = ev.before_json;
  const after = ev.after_json;
  const statusCls = ev.status === 'ok' ? 'ok' : (ev.status === 'pending_approval' ? 'warn' : 'danger');
  const visCls = ev.visibility === 'shared' ? '' : 'warn';
  const title = actionHumanTitle(ev, label);
  const timeStr = formatReadableDateTime(ev.timestamp);

  let diffHtml = '';
  let copyText = '';
  if (before && after && ev.action_type !== 'memory_approved') {
    const bText = extractActionText(before);
    const aText = extractActionText(after);
    copyText = aText;
    diffHtml = `
      <div class="diff-box diff-added">
        <div class="diff-label" style="color:var(--green)">+ After ${after.version ? '(v' + after.version + ')' : ''}</div>
        ${formatHumanBodyHtml(aText)}
      </div>
      <div class="diff-box diff-removed">
        <div class="diff-label" style="color:var(--red)">&minus; Before ${before.version ? '(v' + before.version + ')' : ''}</div>
        ${formatHumanBodyHtml(bText)}
      </div>`;
  } else if (after) {
    const aText = extractActionText(after);
    copyText = aText;
    const addLabel = ev.action_type === 'memory_approved' ? '+ Approved Content' : '+ Added / Saved Content';
    diffHtml = `
      <div class="diff-box diff-added">
        <div class="diff-label" style="color:var(--green)">${addLabel} ${after.version ? '(v' + after.version + ')' : ''}</div>
        ${formatHumanBodyHtml(aText)}
      </div>`;
  } else if (before) {
    const bText = extractActionText(before);
    copyText = bText;
    const remLabel = ev.action_type === 'memory_rejected' ? '&minus; Rejected Content' : '&minus; Removed Content';
    diffHtml = `
      <div class="diff-box diff-removed">
        <div class="diff-label" style="color:var(--red)">${remLabel} ${before.version ? '(v' + before.version + ')' : ''}</div>
        ${formatHumanBodyHtml(bText)}
      </div>`;
  }

  let extraFields = '';
  if (after && (after.latest_decisions || after.pending_tasks || after.objective || after.active_objectives || after.unresolved_questions)) {
    const sections = [];
    if (after.objective) {
      sections.push(`<div class="reader-sec"><div class="reader-sec-title">Objective</div><p class="reader-p">${formatInlineRich(after.objective)}</p></div>`);
    }
    if (Array.isArray(after.latest_decisions) && after.latest_decisions.length) {
      sections.push(`<div class="reader-sec"><div class="reader-sec-title">Decisions (${after.latest_decisions.length})</div><ul class="reader-ul">${after.latest_decisions.map(d => `<li class="reader-li">${formatListItemRich(String(d))}</li>`).join('')}</ul></div>`);
    }
    if (Array.isArray(after.pending_tasks) && after.pending_tasks.length) {
      sections.push(`<div class="reader-sec"><div class="reader-sec-title">Pending Tasks (${after.pending_tasks.length})</div><ul class="reader-ul">${after.pending_tasks.map(t => `<li class="reader-li">${formatListItemRich(String(t))}</li>`).join('')}</ul></div>`);
    }
    if (Array.isArray(after.active_objectives) && after.active_objectives.length) {
      sections.push(`<div class="reader-sec"><div class="reader-sec-title">Active Objectives</div><ul class="reader-ul">${after.active_objectives.map(o => `<li class="reader-li">${formatListItemRich(String(o))}</li>`).join('')}</ul></div>`);
    }
    if (Array.isArray(after.unresolved_questions) && after.unresolved_questions.length) {
      sections.push(`<div class="reader-sec"><div class="reader-sec-title">Unresolved Questions</div><ul class="reader-ul">${after.unresolved_questions.map(q => `<li class="reader-li">${formatListItemRich(String(q))}</li>`).join('')}</ul></div>`);
    }
    if (after.handoff_path) {
      sections.push(`<div class="reader-sec"><div class="reader-sec-title">Handoff File</div><p class="reader-p"><code class="reader-code">${esc(after.handoff_path)}</code></p></div>`);
    }
    if (sections.length) {
      extraFields = `<div class="reader-box">${sections.join('')}</div>`;
    }
  }

  const isMemId = ev.record_id && /^mem_[0-9a-f]{12}$/.test(ev.record_id);
  const recordChip = ev.record_id
    ? (isMemId
        ? `<button type="button" class="reader-mem-ref" onclick="openMemoryById('${esc(ev.record_id)}')" title="Open in Memory Reader">${esc(ev.record_id)} &#8599;</button>`
        : `<span class="mono" style="color:var(--muted)">${esc(ev.record_id)}</span>`)
    : '';

  const body = document.getElementById('spotcardBody');
  body.innerHTML = `
    <div class="reader-top">
      <div class="reader-badges">
        <span class="badge ${cls}">${esc(label)}</span>
        ${pendingRes ? `<span class="badge ${pendingRes[1]}">&rarr; ${esc(pendingRes[0])}</span>` : ''}
        <span class="badge">${esc(ev.target_layer)}</span>
        <span class="badge ${statusCls}">${esc(String(ev.status || '').toUpperCase())}</span>
        ${ev.category ? `<span class="badge info">${esc(ev.category)}</span>` : ''}
        ${ev.visibility ? `<span class="badge ${visCls}">${esc(ev.visibility)}</span>` : ''}
      </div>
      <span class="reader-time" title="${esc(ev.timestamp || '')}">${esc(timeStr)}</span>
    </div>

    <h2 class="reader-title">${esc(title)}</h2>

    <div class="spot-path">
      <div style="font-size:11px;color:var(--muted);text-transform:uppercase;letter-spacing:.05em;margin-bottom:4px">Target Path</div>
      <div class="mono" style="font-size:12.5px">${esc(ev.target_layer)} &rarr; ${esc(ev.target_path)}</div>
      ${ev.reason ? `<div style="margin-top:8px;padding-top:8px;border-top:1px solid rgba(42,48,64,.8);font-size:13px;color:var(--amber)"><strong>Reason:</strong> ${formatInlineRich(ev.reason)}</div>` : ''}
    </div>

    ${diffHtml}
    ${extraFields}

    <details style="margin-bottom:14px">
      <summary style="cursor:pointer;font-size:12px;color:var(--muted)">Inspect Raw Before / After JSON</summary>
      <pre class="raw-json" style="margin-top:8px">${esc(JSON.stringify({ before: ev.before_json, after: ev.after_json }, null, 2))}</pre>
    </details>

    <div class="reader-footer">
      <div class="reader-footer-pills">
        <span class="badge">${esc(ev.client_name || '-')}</span>
        ${ev.source_type ? `<span class="badge">${esc(ev.source_type)}</span>` : ''}
        ${ev.visibility ? `<span class="badge ${visCls}">${esc(ev.visibility)}</span>` : ''}
      </div>
      <div class="reader-footer-actions">
        ${recordChip}
        ${copyText ? `<button onclick="copyActionText(${ev.id})">Copy</button>` : ''}
      </div>
    </div>
  `;
  body.scrollTop = 0;
  document.getElementById('spotOverlay').classList.add('open');
}

async function copyActionText(id) {
  const ev = actionEvents.find(x => x.id === id);
  if (!ev) return;
  const txt = extractActionText(ev.after_json || ev.before_json);
  try {
    await navigator.clipboard.writeText(txt);
    toast('Copied action text');
  } catch (_) {
    toast('Copy failed');
  }
}

let currentFilteredMemories = [];
let activeMemoryIndex = -1;
let loadedProjects = [];
let currentFilteredProjects = [];
let activeProjectIndex = -1;
let projSortKey = 'updated';
let projSortDir = 'desc';

function setSpotNav(show, idx = 0, total = 0) {
  const nav = document.getElementById('spotNav');
  if (!nav) return;
  nav.classList.toggle('open', !!show);
  if (show) {
    const counter = document.getElementById('spotCounter');
    const prev = document.getElementById('spotPrevBtn');
    const next = document.getElementById('spotNextBtn');
    if (counter) counter.textContent = `${idx + 1} / ${total}`;
    if (prev) prev.disabled = idx <= 0;
    if (next) next.disabled = idx >= total - 1;
  }
}

function stepSpotcard(delta) {
  if (activeMemoryIndex >= 0) {
    stepMemoryReader(delta);
  } else if (activeActionIndex >= 0) {
    const nextIdx = activeActionIndex + delta;
    if (nextIdx >= 0 && nextIdx < currentFilteredActions.length) {
      openSpotcard(currentFilteredActions[nextIdx].id);
    }
  } else if (activeProjectIndex >= 0) {
    const nextIdx = activeProjectIndex + delta;
    if (nextIdx >= 0 && nextIdx < currentFilteredProjects.length) {
      openProjectSpotcard(nextIdx, false);
    }
  }
}

function closeSpotcard() {
  activeMemoryIndex = -1;
  activeActionIndex = -1;
  activeProjectIndex = -1;
  setSpotNav(false);
  document.getElementById('spotOverlay').classList.remove('open');
}

document.addEventListener('keydown', e => {
  const overlay = document.getElementById('spotOverlay');
  if (!overlay || !overlay.classList.contains('open')) return;
  if (e.key === 'Escape') {
    closeSpotcard();
    return;
  }
  const tag = (e.target && e.target.tagName) ? e.target.tagName.toLowerCase() : '';
  if (tag === 'input' || tag === 'textarea' || tag === 'select') return;
  if (activeMemoryIndex >= 0 || activeActionIndex >= 0 || activeProjectIndex >= 0) {
    if (e.key === 'ArrowLeft') { e.preventDefault(); stepSpotcard(-1); }
    if (e.key === 'ArrowRight') { e.preventDefault(); stepSpotcard(1); }
  }
});

function connectActionStream() {
  const st = document.getElementById('streamStatus');
  const es = new EventSource('/admin/actions/stream?admin_token=' + encodeURIComponent(ADMIN_TOKEN));
  es.onopen = () => {
    st.innerHTML = '<span class="live-dot"></span>Live stream connected (real-time HTTP, MCP &amp; CLI updates)';
  };
  es.addEventListener('action', evt => {
    try {
      const ev = JSON.parse(evt.data);
      if (!actionEvents.some(x => x.id === ev.id)) {
        actionEvents.unshift(ev);
        if (actionEvents.length > 250) actionEvents.pop();
        renderActions(ev.id);
        refreshStatus();
        if (['memory_pending', 'memory_approved', 'memory_rejected', 'memory_deleted'].includes(ev.action_type)) {
          loadPending();
          if (memoryViewMode === 'browse') loadAllMemories();
        } else if (['memory_added', 'memory_updated'].includes(ev.action_type) && memoryViewMode === 'browse') {
          loadAllMemories();
        }
        if (activeTabName !== 'actions') {
          unreadActions++;
          const b = document.getElementById('actionsUnread');
          b.textContent = String(unreadActions);
          b.style.display = 'inline-block';
        }
      }
    } catch (_) {}
  });
  es.onerror = () => {
    st.innerHTML = '<span class="badge warn">Reconnecting live stream...</span>';
  };
}

function esc(s) {
  return String(s ?? '').replace(/[&<>"']/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]));
}

async function refreshStatus() {
  const data = await api('/admin/status');
  const r = data.results || {};
  privacyMode = !!r.global_privacy_mode;
  const pBtn = document.getElementById('privacyBtn');
  const banner = document.getElementById('privacyBanner');
  if (pBtn) {
    pBtn.textContent = privacyMode ? 'Privacy: ON' : 'Privacy: OFF';
    pBtn.classList.toggle('privacy-on', privacyMode);
  }
  banner.classList.toggle('active', privacyMode);
  const c = r.counts || {};
  const pending = c.pending_approvals ?? 0;
  document.getElementById('stActive').textContent = c.active_memories ?? 0;
  document.getElementById('stPending').textContent = pending;
  document.getElementById('stProjects').textContent = c.projects ?? 0;
  document.getElementById('stArchive').textContent = c.archive_conversations ?? 0;
  const pCard = document.getElementById('statPendingCard');
  if (pCard) pCard.classList.toggle('has-pending', pending > 0);
  const appBadge = document.getElementById('approvalsBadge');
  if (appBadge) {
    appBadge.textContent = pending;
    appBadge.style.display = pending > 0 ? 'inline-block' : 'none';
  }
}

async function togglePrivacy() {
  await api('/admin/privacy', { method: 'POST', body: JSON.stringify({ enabled: !privacyMode }) });
  toast('Privacy mode ' + (!privacyMode ? 'ENABLED' : 'disabled'));
  await refreshStatus();
}

async function syncMirror() {
  const res = await api('/admin/sync-mirror', { method: 'POST' });
  toast(res.message || 'Markdown mirror synced');
}

async function loadPending() {
  const pending = await api('/admin/pending');
  const el = document.getElementById('pendingList');
  if (!pending.length) {
    el.innerHTML = '<div style="color:var(--muted);font-size:13px">No pending memories to review.</div>';
  } else {
    el.innerHTML = pending.map(m => `
      <div class="item">
        <div class="item-meta">
          <span class="badge warn">${esc(m.category)}</span>
          <span>${esc(m.type)}</span>
          <span>source: ${esc(m.source_type)} (${esc(m.source_app)})</span>
          <span>imp: ${m.importance}</span>
          <span class="mono">${esc(m.id)}</span>
        </div>
        <div class="item-content">${esc(m.content)}</div>
        <div class="row">
          <button class="success" onclick="approveMem('${esc(m.id)}', this)">Approve</button>
          <button class="danger" onclick="rejectMem('${esc(m.id)}', this)">Reject</button>
        </div>
      </div>`).join('');
  }

  const forgets = await api('/admin/forgets');
  const fel = document.getElementById('forgetList');
  const openF = forgets.filter(f => f.status === 'pending');
  if (!openF.length) {
    fel.innerHTML = '<div style="color:var(--muted);font-size:13px">No pending deletion requests.</div>';
  } else {
    fel.innerHTML = openF.map(f => `
      <div class="item">
        <div class="item-meta">
          <span class="badge danger">FORGET</span>
          <span class="mono">${esc(f.memory_id)}</span>
          <span>requested by: ${esc(f.requested_by)}</span>
        </div>
        <div class="item-content">Reason: ${esc(f.reason)}</div>
        <div class="row">
          <button class="danger" onclick="resolveForget('${esc(f.id)}', true, this)">Confirm Delete</button>
          <button onclick="resolveForget('${esc(f.id)}', false, this)">Reject</button>
        </div>
      </div>`).join('');
  }
}

async function approveMem(id, btn) {
  if (btn) btn.disabled = true;
  try {
    await api('/admin/pending/' + id + '/approve', { method: 'POST' });
    toast('Approved ' + id);
    await refreshAll();
  } catch (_) {
    if (btn) btn.disabled = false;
  }
}
async function rejectMem(id, btn) {
  if (btn) btn.disabled = true;
  try {
    await api('/admin/pending/' + id + '/reject', { method: 'POST' });
    toast('Rejected ' + id);
    await refreshAll();
  } catch (_) {
    if (btn) btn.disabled = false;
  }
}
async function resolveForget(id, approve, btn) {
  if (btn) btn.disabled = true;
  try {
    await api('/admin/forgets/' + id, { method: 'POST', body: JSON.stringify({ approve }) });
    toast(approve ? 'Deleted memory' : 'Rejected forget request');
    await refreshAll();
  } catch (_) {
    if (btn) btn.disabled = false;
  }
}

let allCategories = [];
let loadedMemories = [];
let coreEntries = [];
let editingCoreKey = null;
let workingMemoryState = {
  scope: 'global',
  recent_context: '',
  active_objectives: [],
  unresolved_questions: [],
  updated_at: ''
};
let memoryViewMode = 'browse';
let lastSearchQuery = '';
let memSortKey = 'updated';
let memSortDir = 'desc';

function onNewCatChange() {
  const sel = document.getElementById('newCat');
  const custom = document.getElementById('newCatCustom');
  if (!sel || !custom) return;
  if (sel.value === '__custom__') {
    custom.style.display = 'block';
    custom.focus();
  } else {
    custom.style.display = 'none';
  }
}

function getSortedCategories() {
  const names = new Map();
  for (const c of allCategories) {
    names.set(c.name, c.record_count || 0);
  }
  for (const m of loadedMemories) {
    if (m.category && !names.has(m.category)) {
      names.set(m.category, 0);
    }
  }
  for (const ce of coreEntries) {
    if (ce.category && !names.has(ce.category)) {
      names.set(ce.category, 0);
    }
  }
  return Array.from(names.entries()).sort((a, b) => a[0].localeCompare(b[0]));
}

function buildCategoryOptionsHtml(selectedVal, includeCustom = true) {
  const sorted = getSortedCategories();
  const hasSelected = selectedVal && sorted.some(([n]) => n === selectedVal);
  let html = '';
  if (selectedVal && selectedVal !== '__custom__' && !hasSelected) {
    html += `<option value="${esc(selectedVal)}">${esc(selectedVal)}</option>`;
  }
  html += sorted.map(([name, cnt]) =>
    `<option value="${esc(name)}">${esc(name)}${cnt > 0 ? ' (' + cnt + ')' : ''}</option>`
  ).join('');
  if (includeCustom) {
    html += '<option value="__custom__">+ New custom category...</option>';
  }
  return html;
}

function populateCategorySelects() {
  const sorted = getSortedCategories();
  const nameSet = new Set(sorted.map(([n]) => n));

  const newCat = document.getElementById('newCat');
  if (newCat) {
    const prev = newCat.value || 'preferences.communication';
    newCat.innerHTML = buildCategoryOptionsHtml(prev, true);
    if (prev === '__custom__' || nameSet.has(prev)) {
      newCat.value = prev;
    } else if (nameSet.has('preferences.communication')) {
      newCat.value = 'preferences.communication';
    }
    onNewCatChange();
  }

  const filterCat = document.getElementById('memFilterCat');
  if (filterCat) {
    const prev = filterCat.value || '';
    filterCat.innerHTML = '<option value="">All categories</option>' + buildCategoryOptionsHtml('', false);
    if (prev && nameSet.has(prev)) {
      filterCat.value = prev;
    }
  }

  const coreCat = document.getElementById('coreCat');
  if (coreCat) {
    const prev = coreCat.value || 'preferences.work';
    coreCat.innerHTML = buildCategoryOptionsHtml(prev, true);
    if (prev === '__custom__' || nameSet.has(prev)) {
      coreCat.value = prev;
    } else if (nameSet.has('preferences.work')) {
      coreCat.value = 'preferences.work';
    }
    onCoreCatChange();
  }
}

async function loadCategories() {
  const list = await api('/admin/categories');
  allCategories = Array.isArray(list) ? list : [];
  populateCategorySelects();
}

function updateSortButtons() {
  const labels = {
    relevance: 'Relevance',
    updated: 'Updated',
    created: 'Created',
    importance: 'Importance',
    hits: 'Hits',
    category: 'Category'
  };
  const relBtn = document.getElementById('sortBtn-relevance');
  if (relBtn) relBtn.style.display = memoryViewMode === 'search' ? 'inline-block' : 'none';

  for (const key of Object.keys(labels)) {
    const btn = document.getElementById('sortBtn-' + key);
    if (!btn) continue;
    const isActive = memSortKey === key;
    btn.classList.toggle('active', isActive);
    if (isActive && key !== 'relevance') {
      const arrow = key === 'category'
        ? (memSortDir === 'asc' ? ' A→Z' : ' Z→A')
        : (memSortDir === 'desc' ? ' ↓' : ' ↑');
      btn.textContent = labels[key] + arrow;
    } else {
      btn.textContent = labels[key];
    }
  }
}

function setMemorySort(key) {
  if (memSortKey === key && key !== 'relevance') {
    memSortDir = memSortDir === 'desc' ? 'asc' : 'desc';
  } else {
    memSortKey = key;
    memSortDir = key === 'category' ? 'asc' : 'desc';
  }
  applyMemoryView();
}

function resetMemoryFilters() {
  const setVal = (id, val) => { const el = document.getElementById(id); if (el) el.value = val; };
  setVal('memFilterCat', '');
  setVal('memFilterType', '');
  setVal('memFilterVis', '');
  setVal('memFilterStatus', 'active');
  setVal('memFilterImp', '');
  setVal('memFilterHits', '');
  if (memoryViewMode === 'search') {
    searchMemories();
  } else {
    applyMemoryView();
  }
}

function onMemoryFilterChange() {
  if (memoryViewMode === 'search' && lastSearchQuery) {
    searchMemories(true);
  } else {
    applyMemoryView();
  }
}

function applyMemoryView() {
  updateSortButtons();
  const cat = document.getElementById('memFilterCat')?.value || '';
  const type = document.getElementById('memFilterType')?.value || '';
  const vis = document.getElementById('memFilterVis')?.value || '';
  const status = document.getElementById('memFilterStatus')?.value || 'active';
  const imp = document.getElementById('memFilterImp')?.value || '';
  const hitsFilter = document.getElementById('memFilterHits')?.value || '';

  let list = loadedMemories.filter(m => {
    if (cat && !(m.category === cat || (m.category || '').startsWith(cat + '.'))) return false;
    if (type && m.type !== type) return false;
    if (vis && m.visibility !== vis) return false;
    if (status !== 'all' && m.status !== status) return false;
    const score = Number(m.importance || 0);
    if (imp === 'high' && score < 8) return false;
    if (imp === 'med' && (score < 5 || score > 7)) return false;
    if (imp === 'low' && score > 4) return false;
    const hc = Number(m.hit_count || 0);
    if (hitsFilter === 'hit' && hc <= 0) return false;
    if (hitsFilter === 'never' && hc !== 0) return false;
    return true;
  });

  if (memSortKey !== 'relevance') {
    const dir = memSortDir === 'asc' ? 1 : -1;
    list = list.slice().sort((a, b) => {
      if (memSortKey === 'updated') {
        return String(a.updated_at || '').localeCompare(String(b.updated_at || '')) * dir;
      }
      if (memSortKey === 'created') {
        return String(a.created_at || '').localeCompare(String(b.created_at || '')) * dir;
      }
      if (memSortKey === 'importance') {
        const diff = (Number(a.importance || 0) - Number(b.importance || 0)) * dir;
        if (diff !== 0) return diff;
        return String(b.updated_at || '').localeCompare(String(a.updated_at || ''));
      }
      if (memSortKey === 'hits') {
        const diff = (Number(a.hit_count || 0) - Number(b.hit_count || 0)) * dir;
        if (diff !== 0) return diff;
        return String(b.updated_at || '').localeCompare(String(a.updated_at || ''));
      }
      if (memSortKey === 'category') {
        const diff = String(a.category || '').localeCompare(String(b.category || '')) * dir;
        if (diff !== 0) return diff;
        return String(b.updated_at || '').localeCompare(String(a.updated_at || ''));
      }
      return 0;
    });
  }

  const info = document.getElementById('memoryCountInfo');
  if (info) {
    if (memoryViewMode === 'search') {
      info.textContent = `Search "${lastSearchQuery}": ${list.length} of ${loadedMemories.length} results`;
    } else {
      info.textContent = `Showing ${list.length} of ${loadedMemories.length} memories`;
    }
  }
  currentFilteredMemories = list;
  renderMemories(list);
}

function formatReadableDateTime(iso) {
  if (!iso) return '-';
  const d = new Date(iso);
  if (isNaN(d.getTime())) return iso;
  const pad = n => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

function humanCategoryTitle(cat) {
  return String(cat || 'Memory')
    .split('.')
    .map(p => p.replace(/[-_]+/g, ' ').replace(/\b\w/g, c => c.toUpperCase()))
    .join(' · ');
}

function splitTopLevel(str, delimChar) {
  const parts = [];
  let cur = '';
  let depth = 0;
  for (let i = 0; i < str.length; i++) {
    const ch = str[i];
    if (ch === '(' || ch === '[') depth++;
    else if ((ch === ')' || ch === ']') && depth > 0) depth--;
    if (ch === delimChar && depth === 0) {
      if (cur.trim()) parts.push(cur.trim());
      cur = '';
    } else {
      cur += ch;
    }
  }
  if (cur.trim()) parts.push(cur.trim());
  return parts;
}

function splitSentencesSmart(text) {
  const out = [];
  let cur = '';
  let depth = 0;
  const abbrevs = /(?:^|\s)(?:e\.g|i\.e|vs|etc|Dr|Mr|Mrs|Ms|St|Prof|No|v\d+(?:\.\d+)*)$/i;
  for (let i = 0; i < text.length; i++) {
    const ch = text[i];
    if (ch === '(' || ch === '[') depth++;
    else if ((ch === ')' || ch === ']') && depth > 0) depth--;
    cur += ch;
    if (depth === 0 && (ch === '.' || ch === '!' || ch === '?')) {
      const next = text[i + 1];
      const next2 = text[i + 2];
      if (next === ' ' && next2 && /[A-ZÇĞİÖŞÜ(\["]/.test(next2)) {
        const beforeDot = cur.slice(0, -1);
        const prevChar = beforeDot[beforeDot.length - 1] || '';
        if (!/\d/.test(prevChar) && !abbrevs.test(beforeDot)) {
          out.push(cur.trim());
          cur = '';
          i++; // skip space
        }
      }
    }
  }
  if (cur.trim()) out.push(cur.trim());
  return out;
}

function findTopLevelColon(str) {
  let depth = 0;
  for (let i = 0; i < str.length; i++) {
    const ch = str[i];
    if (ch === '(' || ch === '[') depth++;
    else if ((ch === ')' || ch === ']') && depth > 0) depth--;
    if (ch === ':' && depth === 0) {
      const prev = str[i - 1] || '';
      const next = str[i + 1] || '';
      if (next === '/' || (/\d/.test(prev) && /\d/.test(next))) continue;
      if (i > 1 && i <= 92 && (next === ' ' || next === '')) return i;
    }
  }
  return -1;
}

function formatInlineRich(raw) {
  let s = esc(raw);
  // Protect inline backtick code spans first
  const tokens = [];
  const stash = html => {
    const key = `\u0000TOK${tokens.length}\u0000`;
    tokens.push(html);
    return key;
  };
  s = s.replace(/`([^`]+)`/g, (_, code) => stash(`<code class="reader-code">${code}</code>`));
  // Full URLs
  s = s.replace(/\bhttps?:\/\/[^\s<>"')]+/g, url => {
    const clean = url.replace(/[.,;]+$/, '');
    const trail = url.slice(clean.length);
    const label = clean.replace(/^https?:\/\/(www\.)?/, '').slice(0, 42) + (clean.length > 52 ? '…' : '');
    return stash(`<a class="reader-link" href="${clean}" target="_blank" rel="noopener noreferrer">${label} &#8599;</a>`) + trail;
  });
  // Bare domain links (youtube.com/..., instagram.com/..., github.com/...)
  s = s.replace(/\b((?:youtube\.com|youtu\.be|instagram\.com|github\.com)\/[^\s<>"'),;]+)/g, domain => {
    const clean = domain.replace(/[.,;]+$/, '');
    const trail = domain.slice(clean.length);
    const label = clean.slice(0, 40) + (clean.length > 40 ? '…' : '');
    return stash(`<a class="reader-link" href="https://${clean}" target="_blank" rel="noopener noreferrer">${label} &#8599;</a>`) + trail;
  });
  // Memory record IDs -> clickable jump
  s = s.replace(/\b(mem_[0-9a-f]{12})\b/g, id =>
    stash(`<button type="button" class="reader-mem-ref" onclick="openMemoryById('${id}')">${id}</button>`)
  );
  // Local filesystem paths (/Users/... or ~/...)
  s = s.replace(/(^|[\s(])((?:\/Users\/|~\/)[A-Za-z0-9._\-/]+)/g, (_, pre, path) =>
    pre + stash(`<code class="reader-code">${path}</code>`)
  );
  // Signed P&L / percentage highlights
  s = s.replace(/(^|[\s(/])(\+[0-9][0-9.,]*(?:\s*(?:TL|USD|\$)|%))/g, '$1<span class="num-pos">$2</span>');
  s = s.replace(/(^|[\s(/])(-[0-9][0-9.,]*(?:\s*(?:TL|USD|\$)|%))/g, '$1<span class="num-neg">$2</span>');
  // Restore stashed HTML
  s = s.replace(/\u0000TOK(\d+)\u0000/g, (_, idx) => tokens[Number(idx)] || '');
  return s;
}

function formatListItemRich(item) {
  const trimmed = item.replace(/^(?:and\s+|ve\s+)/i, '').replace(/[.;]+$/, '').trim();
  // Pattern: "SYMBOL (details...)" or "Name (details...)"
  const parenMatch = trimmed.match(/^([A-Za-z0-9ÇĞİÖŞÜçğıöşü._\-/ ]{1,36})\s*\((.+)\)$/);
  if (parenMatch) {
    return `<strong>${esc(parenMatch[1].trim())}</strong> &mdash; ${formatInlineRich(parenMatch[2].trim())}`;
  }
  const cIdx = findTopLevelColon(trimmed);
  if (cIdx > 0 && cIdx <= 48) {
    return `<strong>${esc(trimmed.slice(0, cIdx).trim())}:</strong> ${formatInlineRich(trimmed.slice(cIdx + 1).trim())}`;
  }
  return formatInlineRich(trimmed);
}

function trySplitEnumeratedItems(val) {
  const cleanVal = val.trim().replace(/\.$/, '');
  // 1. Semicolon-separated list (2+ entries)
  const semiParts = splitTopLevel(cleanVal, ';');
  if (semiParts.length >= 2) return semiParts;
  // 2. Comma-separated parenthetical items like "THYAO (...), FROTO (...), and ASELS (...)"
  const commaParts = splitTopLevel(cleanVal, ',').map(x => x.replace(/^and\s+/i, '').trim()).filter(Boolean);
  if (commaParts.length >= 2 && commaParts.every(x => /\(.+\)$/.test(x))) {
    return commaParts;
  }
  return null;
}

function renderSentenceBlock(sentence) {
  const cIdx = findTopLevelColon(sentence);
  if (cIdx > 0) {
    const label = sentence.slice(0, cIdx).trim();
    const rest = sentence.slice(cIdx + 1).trim();
    const listItems = trySplitEnumeratedItems(rest);
    if (listItems) {
      return `
        <div class="reader-sec">
          <div class="reader-sec-title">${esc(label)}</div>
          <ul class="reader-ul">${listItems.map(it => `<li class="reader-li">${formatListItemRich(it)}</li>`).join('')}</ul>
        </div>`;
    }
    return `<p class="reader-p"><strong>${esc(label)}:</strong> ${formatInlineRich(rest)}</p>`;
  }
  return `<p class="reader-p">${formatInlineRich(sentence)}</p>`;
}

function formatHumanBodyHtml(rawText) {
  const body = String(rawText || '').trim();
  if (!body) return '<p class="reader-p" style="color:var(--muted)">(empty)</p>';

  const rawBlocks = body.split(/\n\s*\n/).map(b => b.trim()).filter(Boolean);
  const htmlParts = [];

  for (const block of rawBlocks) {
    const bLines = block.split(/\r?\n/).map(l => l.trim()).filter(Boolean);
    const isLineList = bLines.length > 1 || /^([-•*]|\d+[.)])\s+/.test(bLines[0] || '');

    if (bLines.length > 1) {
      let pendingUl = [];
      const flushUl = () => {
        if (pendingUl.length) {
          htmlParts.push(`<ul class="reader-ul">${pendingUl.map(li => `<li class="reader-li">${li}</li>`).join('')}</ul>`);
          pendingUl = [];
        }
      };
      for (const line of bLines) {
        const bulletM = line.match(/^(?:[-•*]|\d+[.)])\s+(.+)$/);
        if (bulletM) {
          pendingUl.push(formatListItemRich(bulletM[1]));
        } else {
          flushUl();
          if (line.endsWith(':') && line.length <= 95) {
            htmlParts.push(`<div class="reader-sec"><div class="reader-sec-title">${esc(line.slice(0, -1))}</div></div>`);
          } else {
            htmlParts.push(renderSentenceBlock(line));
          }
        }
      }
      flushUl();
      continue;
    }

    const single = bLines[0] || '';
    if (isLineList) {
      const bulletM = single.match(/^(?:[-•*]|\d+[.)])\s+(.+)$/);
      if (bulletM) {
        htmlParts.push(`<ul class="reader-ul"><li class="reader-li">${formatListItemRich(bulletM[1])}</li></ul>`);
        continue;
      }
    }

    if (/\(\d+\)\s+/.test(single) && (single.match(/\(\d+\)\s+/g) || []).length >= 2) {
      const chunks = single.split(/(?=\(\d+\)\s+)/).map(s => s.trim()).filter(Boolean);
      const intro = [];
      const numItems = [];
      for (const ch of chunks) {
        const nm = ch.match(/^\((\d+)\)\s+(.+)$/);
        if (nm) numItems.push(`<strong>#${nm[1]}</strong> ${formatInlineRich(nm[2])}`);
        else intro.push(ch);
      }
      if (intro.length) htmlParts.push(`<p class="reader-p">${formatInlineRich(intro.join(' '))}</p>`);
      if (numItems.length) {
        htmlParts.push(`<ul class="reader-ul">${numItems.map(li => `<li class="reader-li">${li}</li>`).join('')}</ul>`);
      }
      continue;
    }

    const sentences = splitSentencesSmart(single);
    if (sentences.length <= 1) {
      htmlParts.push(renderSentenceBlock(single));
    } else {
      for (const sent of sentences) {
        htmlParts.push(renderSentenceBlock(sent));
      }
    }
  }
  return htmlParts.join('');
}

function parseMemoryForReader(mem) {
  const raw = String(mem.content || '').trim();
  let tag = '';
  let title = '';
  let body = raw;

  const lines = raw.split(/\r?\n/);
  const firstLine = (lines[0] || '').trim();

  // Case 1: "[slug-tag] Title..."
  const tagMatch = firstLine.match(/^\[([^\]]+)\]\s*(.*)$/);
  if (tagMatch) {
    tag = tagMatch[1].trim();
    const restFirst = tagMatch[2].trim();
    if (lines.length > 1) {
      title = restFirst || humanCategoryTitle(mem.category);
      body = lines.slice(1).join('\n').trim();
    } else if (restFirst.length <= 120) {
      title = restFirst;
      body = '';
    } else {
      title = humanCategoryTitle(mem.category);
      body = restFirst;
    }
  } else if (lines.length > 1 && firstLine.length <= 130 && !/^[-•*]\s/.test(firstLine) && !/^\d+\.\s/.test(firstLine)) {
    title = firstLine.replace(/:\s*$/, '');
    body = lines.slice(1).join('\n').trim();
  } else {
    title = humanCategoryTitle(mem.category);
  }

  const bodyHtml = body ? formatHumanBodyHtml(body) : `<p class="reader-p">${formatInlineRich(raw)}</p>`;
  return { tag, title, bodyHtml };
}

function openMemoryReader(index) {
  if (!currentFilteredMemories.length) return;
  const idx = Math.max(0, Math.min(index, currentFilteredMemories.length - 1));
  const m = currentFilteredMemories[idx];
  if (!m) return;
  activeActionIndex = -1;
  activeProjectIndex = -1;
  activeMemoryIndex = idx;
  setSpotNav(true, idx, currentFilteredMemories.length);

  const { tag, title, bodyHtml } = parseMemoryForReader(m);
  const statusCls = m.status === 'active' ? 'ok' : (m.status === 'pending_approval' ? 'warn' : 'danger');
  const visCls = m.visibility === 'shared' ? '' : 'warn';
  const updatedStr = formatReadableDateTime(m.updated_at || m.created_at);
  const createdStr = formatReadableDateTime(m.created_at);
  const hitCount = Number(m.hit_count || 0);
  const lastHitStr = m.last_hit_at
    ? `${formatReadableDateTime(m.last_hit_at)}${m.last_hit_by ? ' by ' + m.last_hit_by : ''}`
    : '';

  const body = document.getElementById('spotcardBody');
  body.innerHTML = `
    <div class="reader-top">
      <div class="reader-badges">
        <span class="badge ${statusCls}">${esc(String(m.status || '').toUpperCase())}</span>
        <span class="badge info">${esc(String(m.type || '').toUpperCase())}</span>
        <span class="badge">${esc(m.category)}</span>
        <span class="badge ${visCls}">${esc(m.visibility)}</span>
        ${tag ? `<span class="badge proj">${esc(tag)}</span>` : ''}
      </div>
      <span class="reader-time" title="Updated: ${esc(m.updated_at || '')}">${esc(updatedStr)}</span>
    </div>

    <h2 class="reader-title">${esc(title)}</h2>

    <div class="reader-box">
      ${bodyHtml}
      <div class="reader-note">
        <span>&#9432;</span>
        <span>Formatted for human reading from stored AI memory &middot; Created ${esc(createdStr)}${m.valid_from ? ' &middot; Valid from ' + esc(m.valid_from) : ''}${m.valid_until ? ' &middot; Valid until ' + esc(m.valid_until) : ''}${lastHitStr ? ' &middot; Last bot hit ' + esc(lastHitStr) : ''}</span>
      </div>
    </div>

    <details style="margin-bottom:14px">
      <summary style="cursor:pointer;font-size:12px;color:var(--muted)">Inspect Raw Stored Text</summary>
      <pre class="raw-json" style="margin-top:8px">${esc(m.content)}</pre>
    </details>

    <div class="reader-footer">
      <div class="reader-footer-pills">
        <span class="badge ok">Importance: ${esc(m.importance)}/10</span>
        <span class="badge ${hitCount > 0 ? 'info' : ''}">Hits: ${esc(hitCount)}</span>
        <span class="badge">v${esc(m.version)}</span>
        <span class="badge">${esc(m.source_type)}</span>
        ${m.source_app ? `<span class="badge">${esc(m.source_app)}</span>` : ''}
      </div>
      <div class="reader-footer-actions">
        <span class="mono" style="color:var(--muted)">${esc(m.id)}</span>
        <button onclick="copyMemoryContent('${esc(m.id)}')">Copy</button>
        <button class="danger" onclick="deleteFromReader('${esc(m.id)}')">Delete</button>
      </div>
    </div>
  `;
  body.scrollTop = 0;
  document.getElementById('spotOverlay').classList.add('open');
}

function stepMemoryReader(delta) {
  if (activeMemoryIndex < 0) return;
  const nextIdx = activeMemoryIndex + delta;
  if (nextIdx >= 0 && nextIdx < currentFilteredMemories.length) {
    openMemoryReader(nextIdx);
  }
}

function openMemoryById(id) {
  let idx = currentFilteredMemories.findIndex(x => x.id === id);
  if (idx >= 0) {
    openMemoryReader(idx);
    return;
  }
  const found = loadedMemories.find(x => x.id === id);
  if (found) {
    currentFilteredMemories = [found, ...currentFilteredMemories.filter(x => x.id !== id)];
    openMemoryReader(0);
  } else {
    toast('Memory ' + id + ' not in loaded list');
  }
}

async function copyMemoryContent(id) {
  const m = loadedMemories.find(x => x.id === id);
  if (!m) return;
  try {
    await navigator.clipboard.writeText(m.content);
    toast('Copied memory text');
  } catch (_) {
    toast('Copy failed');
  }
}

async function deleteFromReader(id) {
  if (!confirm('Permanently delete ' + id + ' and purge indexes?')) return;
  await api('/admin/forget', { method: 'POST', body: JSON.stringify({ id, reason: 'Owner dashboard delete' }) });
  toast('Deleted ' + id);
  closeSpotcard();
  await refreshAll();
}

function renderMemories(list) {
  const el = document.getElementById('memoryList');
  if (!list || !list.length) {
    el.innerHTML = '<div style="color:var(--muted);font-size:13px">No memories match the current search or filters.</div>';
    return;
  }
  el.innerHTML = list.map((m, idx) => {
    const shortDate = (m.updated_at || m.created_at || '').slice(0, 10);
    const hitCount = Number(m.hit_count || 0);
    return `
    <div class="item item-clickable" onclick="openMemoryReader(${idx})">
      <div class="item-meta">
        <span class="badge">${esc(m.category)}</span>
        <span class="badge ${m.status==='active'?'ok':'warn'}">${esc(m.status)}</span>
        <span class="badge info">${esc(m.type)}</span>
        <span>imp: ${esc(m.importance)}</span>
        <span class="${hitCount > 0 ? 'badge info' : ''}">${esc(hitCount)} ${hitCount === 1 ? 'hit' : 'hits'}</span>
        <span>v${m.version}</span>
        <span>${esc(m.visibility)}</span>
        <span>${esc(m.source_type)}</span>
        ${shortDate ? `<span class="mono">${esc(shortDate)}</span>` : ''}
        <span class="mono">${esc(m.id)}</span>
        <span class="item-read-hint">Read &rarr;</span>
      </div>
      <div class="item-content item-preview">${esc(m.content)}</div>
      <div class="row">
        <button class="danger" onclick="event.stopPropagation(); forgetMem('${esc(m.id)}')">Delete</button>
      </div>
    </div>`;
  }).join('');
}

async function loadAllMemories() {
  const list = await api('/admin/memories?limit=1000');
  loadedMemories = Array.isArray(list) ? list : [];
  memoryViewMode = 'browse';
  lastSearchQuery = '';
  if (memSortKey === 'relevance') {
    memSortKey = 'updated';
    memSortDir = 'desc';
  }
  populateCategorySelects();
  applyMemoryView();
  if (actionEvents.some(e => e.action_type === 'memory_pending')) {
    renderActions();
  }
}

async function showAllMemories() {
  const qEl = document.getElementById('searchQuery');
  if (qEl) qEl.value = '';
  await loadAllMemories();
}

async function searchMemories(preserveSort = false) {
  const q = document.getElementById('searchQuery').value.trim();
  if (!q) return loadAllMemories();
  const cat = document.getElementById('memFilterCat')?.value || '';
  const status = document.getElementById('memFilterStatus')?.value || 'active';
  const payload = {
    query: q,
    categories: cat ? [cat] : [],
    include_historical: status === 'all' || status === 'superseded',
    limit: 50,
    max_tokens: 12000
  };
  const res = await api('/admin/search', { method: 'POST', body: JSON.stringify(payload) });
  loadedMemories = res.results || [];
  memoryViewMode = 'search';
  lastSearchQuery = q;
  if (!preserveSort) {
    memSortKey = 'relevance';
    memSortDir = 'desc';
  }
  applyMemoryView();
}

async function addMemory() {
  const catSel = document.getElementById('newCat').value;
  const category = catSel === '__custom__'
    ? document.getElementById('newCatCustom').value.trim()
    : catSel.trim();
  const content = document.getElementById('newContent').value.trim();
  if (!category) {
    toast('Please select or enter a category');
    return;
  }
  if (!content) {
    toast('Please enter memory content');
    return;
  }
  const body = {
    category,
    type: document.getElementById('newType').value,
    visibility: document.getElementById('newVis').value,
    importance: Number(document.getElementById('newImp').value) || 7,
    content,
    source: 'explicit_user_statement'
  };
  const res = await api('/admin/memories', { method: 'POST', body: JSON.stringify(body) });
  if (res.status === 'ok' || res.status === 'pending_approval') {
    document.getElementById('newContent').value = '';
    if (catSel === '__custom__') {
      document.getElementById('newCatCustom').value = '';
    }
    toggleDrawer('addMemoryDrawer', false);
    toast('Saved (' + res.status + ')');
    await refreshAll();
    const sel = document.getElementById('newCat');
    if (sel && Array.from(sel.options).some(o => o.value === category)) {
      sel.value = category;
      onNewCatChange();
    }
  } else {
    toast(res.message || 'Save failed');
  }
}

async function forgetMem(id) {
  if (!confirm('Permanently delete ' + id + ' and purge indexes?')) return;
  await api('/admin/forget', { method: 'POST', body: JSON.stringify({ id, reason: 'Owner dashboard delete' }) });
  toast('Deleted ' + id);
  await refreshAll();
}

const SUGGESTED_CORE_KEYS = [
  'name',
  'background',
  'communication_style',
  'work_style',
  'learning_style',
  'education',
  'location_education',
  'languages',
  'devices_summary',
  'primary_interface',
  'engineering_pushback_rule',
  'timezone',
  'goals'
];

function populateCoreKeySelect() {
  const sel = document.getElementById('coreKey');
  if (!sel) return;
  const prev = sel.value || '';
  const existingKeys = coreEntries.map(e => e.key).sort((a, b) => a.localeCompare(b));
  const existingSet = new Set(existingKeys);
  const suggested = SUGGESTED_CORE_KEYS.filter(k => !existingSet.has(k));

  let html = '<option value="">Select a key...</option>';
  if (existingKeys.length) {
    html += '<optgroup label="Existing Core Keys">' +
      existingKeys.map(k => `<option value="${esc(k)}">${esc(k)}</option>`).join('') +
      '</optgroup>';
  }
  if (suggested.length) {
    html += '<optgroup label="Suggested Keys">' +
      suggested.map(k => `<option value="${esc(k)}">${esc(k)}</option>`).join('') +
      '</optgroup>';
  }
  html += '<option value="__custom__">+ New custom key...</option>';
  sel.innerHTML = html;

  if (prev === '__custom__' || existingSet.has(prev) || suggested.includes(prev)) {
    sel.value = prev;
  } else {
    sel.value = '';
  }
  onCoreKeyChange(true);
}

function onCoreKeyChange(keepValue = false) {
  const sel = document.getElementById('coreKey');
  const custom = document.getElementById('coreKeyCustom');
  if (!sel || !custom) return;
  if (sel.value === '__custom__') {
    custom.style.display = 'block';
    if (!keepValue) custom.focus();
    return;
  }
  custom.style.display = 'none';
  if (!keepValue && sel.value) {
    const existing = coreEntries.find(e => e.key === sel.value);
    const catSel = document.getElementById('coreCat');
    const valEl = document.getElementById('coreVal');
    if (existing) {
      if (catSel && existing.category) {
        if (!Array.from(catSel.options).some(o => o.value === existing.category)) {
          catSel.innerHTML = buildCategoryOptionsHtml(existing.category, true);
        }
        catSel.value = existing.category;
        onCoreCatChange();
      }
      if (valEl) valEl.value = existing.value || '';
    } else if (valEl) {
      valEl.value = '';
    }
  }
}

function onCoreCatChange() {
  const sel = document.getElementById('coreCat');
  const custom = document.getElementById('coreCatCustom');
  if (!sel || !custom) return;
  if (sel.value === '__custom__') {
    custom.style.display = 'block';
    custom.focus();
  } else {
    custom.style.display = 'none';
  }
}

function onInlineCoreCatChange() {
  const sel = document.getElementById('inlineCoreCat');
  const custom = document.getElementById('inlineCoreCatCustom');
  if (!sel || !custom) return;
  if (sel.value === '__custom__') {
    custom.style.display = 'block';
    custom.focus();
  } else {
    custom.style.display = 'none';
  }
}

function renderCoreEntries() {
  const el = document.getElementById('coreList');
  if (!el) return;
  if (!coreEntries.length) {
    el.innerHTML = '<div style="color:var(--muted);font-size:13px">No core profile entries yet.</div>';
    return;
  }
  el.innerHTML = coreEntries.map((entry, idx) => {
    if (editingCoreKey === entry.key) {
      const catOptions = buildCategoryOptionsHtml(entry.category || 'identity', true);
      const vis = entry.visibility || 'shared';
      return `
        <div class="item item-editing">
          <div class="item-meta" style="margin-bottom:10px">
            <strong>${esc(entry.key)}</strong>
            <span class="badge info">EDITING</span>
            <span class="inline-edit-hint">Esc to cancel &middot; &#8984;/Ctrl+Enter to save</span>
          </div>
          <div class="grid2" style="margin-bottom:10px">
            <div class="field">
              <label class="field-label" for="inlineCoreCat">Category</label>
              <select id="inlineCoreCat" onchange="onInlineCoreCatChange()">${catOptions}</select>
              <input id="inlineCoreCatCustom" type="text" placeholder="Enter new category..." style="display:none;margin-top:4px" />
            </div>
            <div class="field">
              <label class="field-label" for="inlineCoreVis">Visibility</label>
              <select id="inlineCoreVis">
                <option value="shared"${vis === 'shared' ? ' selected' : ''}>shared</option>
                <option value="restricted"${vis === 'restricted' ? ' selected' : ''}>restricted</option>
                <option value="private"${vis === 'private' ? ' selected' : ''}>private</option>
              </select>
            </div>
          </div>
          <div class="field" style="margin-bottom:10px">
            <label class="field-label" for="inlineCoreVal">Value</label>
            <textarea id="inlineCoreVal" rows="3" onkeydown="if(event.key==='Escape'){event.preventDefault();cancelInlineCoreEdit();}else if((event.metaKey||event.ctrlKey)&&event.key==='Enter'){event.preventDefault();saveInlineCoreEdit(${idx});}">${esc(entry.value)}</textarea>
          </div>
          <div class="row">
            <button class="primary" onclick="saveInlineCoreEdit(${idx})">Save Changes</button>
            <button onclick="cancelInlineCoreEdit()">Cancel</button>
          </div>
        </div>`;
    }
    const visCls = entry.visibility && entry.visibility !== 'shared' ? 'warn' : '';
    return `
      <div class="item item-clickable" onclick="startInlineCoreEdit(${idx})">
        <div class="item-meta">
          <strong>${esc(entry.key)}</strong>
          ${entry.category ? `<span class="badge">${esc(entry.category)}</span>` : ''}
          ${entry.visibility ? `<span class="badge ${visCls}">${esc(entry.visibility)}</span>` : ''}
          <span class="item-read-hint">Click to edit &#9998;</span>
        </div>
        <div class="item-content">${esc(entry.value)}</div>
      </div>`;
  }).join('');

  if (editingCoreKey) {
    const entry = coreEntries.find(e => e.key === editingCoreKey);
    const catSel = document.getElementById('inlineCoreCat');
    if (catSel && entry && entry.category) {
      catSel.value = entry.category;
    }
    const ta = document.getElementById('inlineCoreVal');
    if (ta) {
      ta.focus();
      ta.setSelectionRange(ta.value.length, ta.value.length);
    }
  }
}

function startInlineCoreEdit(idx) {
  const entry = coreEntries[idx];
  if (!entry) return;
  editingCoreKey = entry.key;
  renderCoreEntries();
}

function cancelInlineCoreEdit() {
  editingCoreKey = null;
  renderCoreEntries();
}

async function saveInlineCoreEdit(idx) {
  const entry = coreEntries[idx];
  if (!entry) return;
  const catSel = document.getElementById('inlineCoreCat');
  const catCustom = document.getElementById('inlineCoreCatCustom');
  const visSel = document.getElementById('inlineCoreVis');
  const valEl = document.getElementById('inlineCoreVal');
  const category = (catSel && catSel.value === '__custom__')
    ? (catCustom ? catCustom.value.trim() : '')
    : (catSel ? catSel.value.trim() : (entry.category || 'identity'));
  const visibility = visSel ? visSel.value : (entry.visibility || 'shared');
  const value = valEl ? valEl.value.trim() : '';
  if (!category) {
    toast('Please select or enter a category');
    return;
  }
  if (!value) {
    toast('Value cannot be empty');
    return;
  }
  await api('/admin/core', {
    method: 'POST',
    body: JSON.stringify({ key: entry.key, value, category, visibility })
  });
  editingCoreKey = null;
  toast('Saved core entry: ' + entry.key);
  await Promise.all([loadCategories(), loadCoreAndWorking(), loadActions()]);
}

async function loadCoreAndWorking() {
  const core = await api('/admin/core');
  if (Array.isArray(core.entries)) {
    coreEntries = core.entries;
  } else {
    const prof = (core.results && core.results.profile) || {};
    coreEntries = Object.entries(prof).map(([key, value]) => ({
      key,
      value: String(value ?? ''),
      category: 'identity',
      visibility: 'shared'
    }));
  }
  populateCoreKeySelect();
  populateCategorySelects();
  renderCoreEntries();

  const wm = await api('/admin/working');
  const r = wm.results || {};
  workingMemoryState = {
    scope: r.scope || 'global',
    recent_context: r.recent_context || '',
    active_objectives: Array.isArray(r.active_objectives) ? r.active_objectives : [],
    unresolved_questions: Array.isArray(r.unresolved_questions) ? r.unresolved_questions : [],
    updated_at: r.updated_at || ''
  };
  renderWorkingCard();
}

function renderWorkingCard() {
  const el = document.getElementById('workingCard');
  if (!el) return;
  const w = workingMemoryState;
  const hasAny = w.recent_context || w.active_objectives.length || w.unresolved_questions.length;
  const updatedStr = w.updated_at ? formatReadableDateTime(w.updated_at) : '';

  if (!hasAny) {
    el.innerHTML = `
      <div class="item item-clickable" onclick="openWorkingSpotcard()">
        <div class="item-meta">
          <span class="badge info">GLOBAL</span>
          <span class="item-read-hint">Click to edit &#9998;</span>
        </div>
        <div style="color:var(--muted);font-size:13px">No working memory set yet. Click to add current focus, objectives, or open questions.</div>
      </div>`;
    return;
  }

  const objHtml = w.active_objectives.length
    ? `<div class="reader-sec"><div class="reader-sec-title">Active Objectives (${w.active_objectives.length})</div><ul class="reader-ul">${w.active_objectives.map(o => `<li class="reader-li">${formatListItemRich(String(o))}</li>`).join('')}</ul></div>`
    : '';
  const qHtml = w.unresolved_questions.length
    ? `<div class="reader-sec"><div class="reader-sec-title">Unresolved Questions (${w.unresolved_questions.length})</div><ul class="reader-ul">${w.unresolved_questions.map(q => `<li class="reader-li">${formatListItemRich(String(q))}</li>`).join('')}</ul></div>`
    : '';

  el.innerHTML = `
    <div class="item item-clickable" style="margin-bottom:0" onclick="openWorkingSpotcard()">
      <div class="item-meta" style="margin-bottom:10px">
        <span class="badge info">${esc(String(w.scope || 'global').toUpperCase())}</span>
        ${updatedStr ? `<span class="mono">${esc(updatedStr)}</span>` : ''}
        <span class="item-read-hint">Click to edit &#9998;</span>
      </div>
      <div class="reader-box" style="margin-bottom:0">
        ${w.recent_context ? formatHumanBodyHtml(w.recent_context) : '<p class="reader-p" style="color:var(--muted)">(no context)</p>'}
        ${objHtml}
        ${qHtml}
      </div>
    </div>`;
}

function openWorkingSpotcard() {
  activeMemoryIndex = -1;
  activeActionIndex = -1;
  activeProjectIndex = -1;
  setSpotNav(false);
  const w = workingMemoryState;
  const updatedStr = w.updated_at ? formatReadableDateTime(w.updated_at) : '';
  const body = document.getElementById('spotcardBody');
  body.innerHTML = `
    <div class="spot-head">
      <div>
        <div class="item-meta" style="margin-bottom:6px">
          <span class="badge info">WORKING MEMORY</span>
          <span class="badge">${esc(w.scope || 'global')}</span>
          ${updatedStr ? `<span class="mono" style="color:var(--muted)">Updated ${esc(updatedStr)}</span>` : ''}
        </div>
        <h3 style="margin:0;font-size:17px">Edit Working Memory (${esc(w.scope || 'global')})</h3>
      </div>
      <button onclick="closeSpotcard()">&times; Close</button>
    </div>

    <div class="field" style="margin-bottom:12px">
      <label class="field-label" for="spotWorkContext">Current Working Context</label>
      <textarea id="spotWorkContext" rows="5" placeholder="What are you focused on right now?" onkeydown="if((event.metaKey||event.ctrlKey)&&event.key==='Enter'){event.preventDefault();saveWorkingFromSpotcard();}">${esc(w.recent_context || '')}</textarea>
    </div>

    <div class="field" style="margin-bottom:12px">
      <label class="field-label" for="spotWorkObj">Active Objectives (one per line)</label>
      <textarea id="spotWorkObj" rows="3" placeholder="One objective per line..." onkeydown="if((event.metaKey||event.ctrlKey)&&event.key==='Enter'){event.preventDefault();saveWorkingFromSpotcard();}">${esc((w.active_objectives || []).join('\n'))}</textarea>
    </div>

    <div class="field" style="margin-bottom:14px">
      <label class="field-label" for="spotWorkQ">Unresolved Questions (one per line)</label>
      <textarea id="spotWorkQ" rows="3" placeholder="One question per line..." onkeydown="if((event.metaKey||event.ctrlKey)&&event.key==='Enter'){event.preventDefault();saveWorkingFromSpotcard();}">${esc((w.unresolved_questions || []).join('\n'))}</textarea>
    </div>

    <div class="reader-footer">
      <span style="font-size:12px;color:var(--muted)">Esc to cancel &middot; &#8984;/Ctrl+Enter to save</span>
      <div class="reader-footer-actions">
        <button onclick="closeSpotcard()">Cancel</button>
        <button id="btnSaveWorking" class="primary" onclick="saveWorkingFromSpotcard()">Save Working Memory</button>
      </div>
    </div>
  `;
  body.scrollTop = 0;
  document.getElementById('spotOverlay').classList.add('open');
  const ta = document.getElementById('spotWorkContext');
  if (ta) {
    ta.focus();
    ta.setSelectionRange(ta.value.length, ta.value.length);
  }
}

async function saveWorkingFromSpotcard() {
  const btn = document.getElementById('btnSaveWorking');
  if (btn) { btn.disabled = true; btn.textContent = 'Saving...'; }
  try {
    const recent_context = (document.getElementById('spotWorkContext')?.value || '').trim();
    const active_objectives = (document.getElementById('spotWorkObj')?.value || '')
      .split(/\r?\n/).map(s => s.trim()).filter(Boolean);
    const unresolved_questions = (document.getElementById('spotWorkQ')?.value || '')
      .split(/\r?\n/).map(s => s.trim()).filter(Boolean);
    await api('/admin/working', {
      method: 'PUT',
      body: JSON.stringify({
        scope: workingMemoryState.scope || 'global',
        active_objectives,
        recent_context,
        unresolved_questions
      })
    });
    closeSpotcard();
    toast('Working memory updated');
    await Promise.all([loadCoreAndWorking(), loadActions()]);
  } catch (_) {
    if (btn) { btn.disabled = false; btn.textContent = 'Save Working Memory'; }
  }
}

async function saveCoreEntry() {
  const keySel = document.getElementById('coreKey').value;
  const key = keySel === '__custom__'
    ? document.getElementById('coreKeyCustom').value.trim()
    : keySel.trim();
  const catSel = document.getElementById('coreCat').value;
  const category = catSel === '__custom__'
    ? document.getElementById('coreCatCustom').value.trim()
    : catSel.trim();
  const value = document.getElementById('coreVal').value.trim();
  if (!key) {
    toast('Please select or enter a key');
    return;
  }
  if (!category) {
    toast('Please select or enter a category');
    return;
  }
  if (!value) {
    toast('Please enter a compact value');
    return;
  }
  const existing = coreEntries.find(e => e.key === key);
  const visibility = (existing && existing.visibility) || 'shared';
  await api('/admin/core', { method: 'POST', body: JSON.stringify({ key, value, category, visibility }) });
  document.getElementById('coreKey').value = '';
  document.getElementById('coreKeyCustom').value = '';
  document.getElementById('coreKeyCustom').style.display = 'none';
  if (catSel === '__custom__') {
    document.getElementById('coreCatCustom').value = '';
  }
  document.getElementById('coreVal').value = '';
  editingCoreKey = null;
  toggleDrawer('addCoreDrawer', false);
  toast('Core profile updated: ' + key);
  await Promise.all([loadCategories(), loadCoreAndWorking(), loadActions()]);
}

const PROJECT_LIFECYCLE_PILLS = [
  { tag: '[ACTIVE]', label: 'ACTIVE', cls: 'ok', bucket: 'active' },
  { tag: '[STABLE]', label: 'STABLE', cls: 'info', bucket: 'stable' },
  { tag: '[PAUSED]', label: 'PAUSED', cls: 'warn', bucket: 'paused' },
  { tag: '[ARCHIVED]', label: 'ARCHIVED', cls: '', bucket: 'archived' }
];

let formProjTags = new Set();
let formProjExtraTags = [];
let spotProjTags = new Set();
let spotProjExtraTags = [];

function badgeMetaForTag(tag) {
  const known = PROJECT_LIFECYCLE_PILLS.find(p => p.tag === tag);
  if (known) return { label: known.label, cls: known.cls, bucket: known.bucket };
  const label = tag.replace(/^\[|\]$/g, '').trim();
  const u = label.toUpperCase();
  if (u.startsWith('ACTIVE')) return { label, cls: 'ok', bucket: 'active' };
  if (u.startsWith('STABLE') || u.startsWith('LIVE')) return { label, cls: 'info', bucket: 'stable' };
  if (u.startsWith('PAUSED') || u.startsWith('PARKED')) return { label, cls: 'warn', bucket: 'paused' };
  if (u.startsWith('ARCHIVED')) return { label, cls: '', bucket: 'archived' };
  return { label, cls: 'warn', bucket: 'paused' };
}

function parseProjectLifecycle(statusText) {
  let rest = String(statusText || '').trim();
  const rawTags = [];
  while (true) {
    const m = rest.match(/^(\[[^\]]+\])\s*(.*)$/s);
    if (!m) break;
    rawTags.push(m[1].trim());
    rest = m[2].trim();
  }

  const knownSet = new Set();
  const extraTags = [];
  const badges = [];
  const buckets = new Set();

  for (const raw of rawTags) {
    const u = raw.toUpperCase();
    const exact = PROJECT_LIFECYCLE_PILLS.find(p => p.tag.toUpperCase() === u);
    if (exact) {
      knownSet.add(exact.tag);
    } else {
      extraTags.push(raw);
    }
  }

  for (const pill of PROJECT_LIFECYCLE_PILLS) {
    if (knownSet.has(pill.tag)) {
      badges.push({ tag: pill.tag, label: pill.label, cls: pill.cls });
      buckets.add(pill.bucket);
    }
  }
  for (const et of extraTags) {
    const meta = badgeMetaForTag(et);
    badges.push({ tag: et, label: meta.label, cls: meta.cls });
    buckets.add(meta.bucket);
  }
  if (!badges.length) {
    badges.push({ tag: '', label: 'IN PROGRESS', cls: 'warn' });
    buckets.add('active');
  }

  let rank = 2;
  if (buckets.has('active')) rank = 0;
  else if (buckets.has('stable')) rank = 1;
  else if (buckets.has('paused')) rank = 2;
  else if (buckets.has('archived')) rank = 3;

  return {
    tags: Array.from(knownSet),
    extraTags,
    badges,
    buckets,
    rank,
    body: rest
  };
}

function applyProjectLifecycle(selectedSet, extraTags, rawStatus) {
  let body = String(rawStatus || '').trim();
  while (/^\[[^\]]+\]/.test(body)) {
    body = body.replace(/^\[[^\]]+\]\s*/, '').trim();
  }
  const ordered = [];
  for (const pill of PROJECT_LIFECYCLE_PILLS) {
    if (selectedSet.has(pill.tag)) ordered.push(pill.tag);
  }
  for (const et of (extraTags || [])) {
    if (et && !ordered.includes(et)) ordered.push(et);
  }
  if (!ordered.length) return body;
  return body ? `${ordered.join(' ')} ${body}` : ordered.join(' ');
}

function renderLifecyclePicker(containerId, selectedSet, toggleFnName) {
  const el = document.getElementById(containerId);
  if (!el) return;
  el.innerHTML = PROJECT_LIFECYCLE_PILLS.map((pill, i) => {
    const isSel = selectedSet.has(pill.tag);
    return `<button type="button" class="tag-pill ${pill.cls} ${isSel ? 'selected' : ''}" onclick="${toggleFnName}(${i})">${isSel ? '&#10003; ' : ''}${esc(pill.label)}</button>`;
  }).join('');
}

function toggleFormProjTag(idx) {
  const pill = PROJECT_LIFECYCLE_PILLS[idx];
  if (!pill) return;
  if (formProjTags.has(pill.tag)) formProjTags.delete(pill.tag);
  else formProjTags.add(pill.tag);
  renderLifecyclePicker('projLifePicker', formProjTags, 'toggleFormProjTag');
}

function toggleSpotProjTag(idx) {
  const pill = PROJECT_LIFECYCLE_PILLS[idx];
  if (!pill) return;
  if (spotProjTags.has(pill.tag)) spotProjTags.delete(pill.tag);
  else spotProjTags.add(pill.tag);
  renderLifecyclePicker('spotProjLifePicker', spotProjTags, 'toggleSpotProjTag');
}

function renderLifecycleBadgesHtml(life) {
  return (life.badges || []).map(b => `<span class="badge ${b.cls}">${esc(b.label)}</span>`).join('');
}

function populateProjectSelect() {
  const sel = document.getElementById('projSelect');
  if (!sel) return;
  const prev = sel.value || '__new__';
  const sorted = loadedProjects.slice().sort((a, b) => String(a.name || '').localeCompare(String(b.name || '')));
  let html = '<option value="__new__">+ New project...</option>';
  if (sorted.length) {
    html += '<optgroup label="Existing Projects">' +
      sorted.map(p => `<option value="${esc(p.slug)}">${esc(p.name)} (${esc(p.slug)})</option>`).join('') +
      '</optgroup>';
  }
  sel.innerHTML = html;
  if (prev === '__new__' || sorted.some(p => p.slug === prev)) {
    sel.value = prev;
  } else {
    sel.value = '__new__';
  }
  const custom = document.getElementById('projNameCustom');
  if (custom) custom.style.display = sel.value === '__new__' ? 'block' : 'none';
  renderLifecyclePicker('projLifePicker', formProjTags, 'toggleFormProjTag');
}

function onProjSelectChange() {
  const sel = document.getElementById('projSelect');
  const custom = document.getElementById('projNameCustom');
  if (!sel || !custom) return;
  if (sel.value === '__new__') {
    custom.style.display = 'block';
    custom.value = '';
    formProjTags = new Set();
    formProjExtraTags = [];
    renderLifecyclePicker('projLifePicker', formProjTags, 'toggleFormProjTag');
    document.getElementById('projVis').value = 'shared';
    document.getElementById('projHandoff').value = '';
    document.getElementById('projObj').value = '';
    document.getElementById('projStatus').value = '';
    document.getElementById('projDec').value = '';
    document.getElementById('projTasks').value = '';
    custom.focus();
    return;
  }
  custom.style.display = 'none';
  const p = loadedProjects.find(x => x.slug === sel.value);
  if (!p) return;
  const life = parseProjectLifecycle(p.current_status);
  formProjTags = new Set(life.tags);
  formProjExtraTags = life.extraTags.slice();
  renderLifecyclePicker('projLifePicker', formProjTags, 'toggleFormProjTag');
  document.getElementById('projVis').value = p.visibility || 'shared';
  document.getElementById('projHandoff').value = p.handoff_path || '';
  document.getElementById('projObj').value = p.objective || '';
  document.getElementById('projStatus').value = life.body || '';
  document.getElementById('projDec').value = (p.latest_decisions || []).join('\n');
  document.getElementById('projTasks').value = (p.pending_tasks || []).join('\n');
}

function resetProjectForm() {
  const sel = document.getElementById('projSelect');
  if (sel) sel.value = '__new__';
  onProjSelectChange();
}

function updateProjectSortButtons() {
  const labels = {
    updated: 'Updated',
    lifecycle: 'Lifecycle',
    name: 'Name',
    version: 'Version'
  };
  for (const key of Object.keys(labels)) {
    const btn = document.getElementById('projSortBtn-' + key);
    if (!btn) continue;
    const isActive = projSortKey === key;
    btn.classList.toggle('active', isActive);
    if (isActive) {
      const arrow = (key === 'name' || key === 'lifecycle')
        ? (projSortDir === 'asc' ? ' A→Z' : ' Z→A')
        : (projSortDir === 'desc' ? ' ↓' : ' ↑');
      btn.textContent = labels[key] + (key === 'lifecycle' ? (projSortDir === 'asc' ? ' ↑' : ' ↓') : arrow);
    } else {
      btn.textContent = labels[key];
    }
  }
}

function setProjectSort(key) {
  if (projSortKey === key) {
    projSortDir = projSortDir === 'desc' ? 'asc' : 'desc';
  } else {
    projSortKey = key;
    projSortDir = (key === 'name' || key === 'lifecycle') ? 'asc' : 'desc';
  }
  applyProjectView();
}

function resetProjectFilters() {
  const setVal = (id, val) => { const el = document.getElementById(id); if (el) el.value = val; };
  setVal('projSearch', '');
  setVal('projFilterLife', '');
  setVal('projFilterVis', '');
  setVal('projFilterTasks', '');
  applyProjectView();
}

function applyProjectView() {
  updateProjectSortButtons();
  const q = (document.getElementById('projSearch')?.value || '').trim().toLowerCase();
  const lifeF = document.getElementById('projFilterLife')?.value || '';
  const visF = document.getElementById('projFilterVis')?.value || '';
  const tasksF = document.getElementById('projFilterTasks')?.value || '';

  let list = loadedProjects.filter(p => {
    const life = parseProjectLifecycle(p.current_status);
    if (lifeF && !life.buckets.has(lifeF)) return false;
    if (visF && (p.visibility || 'shared') !== visF) return false;
    const taskCount = (p.pending_tasks || []).length;
    if (tasksF === 'has' && taskCount === 0) return false;
    if (tasksF === 'none' && taskCount > 0) return false;
    if (q) {
      const hay = [
        p.name, p.slug, p.objective, p.current_status, p.handoff_path,
        ...(p.latest_decisions || []),
        ...(p.pending_tasks || [])
      ].filter(Boolean).join(' ').toLowerCase();
      if (!hay.includes(q)) return false;
    }
    return true;
  });

  const dir = projSortDir === 'asc' ? 1 : -1;
  list = list.slice().sort((a, b) => {
    if (projSortKey === 'updated') {
      return String(a.updated_at || '').localeCompare(String(b.updated_at || '')) * dir;
    }
    if (projSortKey === 'name') {
      return String(a.name || '').localeCompare(String(b.name || '')) * dir;
    }
    if (projSortKey === 'version') {
      const diff = (Number(a.version || 0) - Number(b.version || 0)) * dir;
      if (diff !== 0) return diff;
      return String(b.updated_at || '').localeCompare(String(a.updated_at || ''));
    }
    if (projSortKey === 'lifecycle') {
      const ra = parseProjectLifecycle(a.current_status).rank;
      const rb = parseProjectLifecycle(b.current_status).rank;
      if (ra !== rb) return (ra - rb) * dir;
      return String(b.updated_at || '').localeCompare(String(a.updated_at || ''));
    }
    return 0;
  });

  currentFilteredProjects = list;
  const info = document.getElementById('projectCountInfo');
  if (info) {
    info.textContent = `Showing ${list.length} of ${loadedProjects.length} projects`;
  }
  renderProjects(list);
}

function renderProjects(list) {
  const el = document.getElementById('projectList');
  if (!el) return;
  if (!list.length) {
    el.innerHTML = '<div style="color:var(--muted);font-size:13px">No projects match the current filter.</div>';
    return;
  }
  el.innerHTML = list.map((p, idx) => {
    const life = parseProjectLifecycle(p.current_status);
    const visCls = (p.visibility || 'shared') === 'shared' ? '' : 'warn';
    const shortDate = (p.updated_at || '').slice(0, 10);
    const decCount = (p.latest_decisions || []).length;
    const taskCount = (p.pending_tasks || []).length;
    const handoffFile = p.handoff_path ? p.handoff_path.split('/').pop() : '';
    return `
      <div class="item item-clickable" onclick="openProjectSpotcard(${idx}, false)">
        <div class="item-meta">
          <strong>${esc(p.name)}</strong>
          ${renderLifecycleBadgesHtml(life)}
          <span class="badge mono">${esc(p.slug)}</span>
          <span class="badge ${visCls}">${esc(p.visibility || 'shared')}</span>
          <span>v${esc(p.version)}</span>
          ${shortDate ? `<span class="mono">${esc(shortDate)}</span>` : ''}
          <span class="item-read-hint">Open &rarr;</span>
        </div>
        <div class="item-content item-preview">${p.objective ? `<strong>Objective:</strong> ${esc(p.objective)}\n` : ''}<strong>Status:</strong> ${esc(life.body || p.current_status || '-')}</div>
        <div class="item-meta" style="margin-bottom:0;font-size:12px">
          <span>Decisions: <strong>${decCount}</strong></span>
          <span>Pending tasks: <strong>${taskCount}</strong></span>
          ${handoffFile ? `<span class="mono" title="${esc(p.handoff_path)}">handoff: ${esc(handoffFile)}</span>` : ''}
        </div>
      </div>`;
  }).join('');
}

function openProjectSpotcard(index, editMode = false) {
  if (!currentFilteredProjects.length) return;
  const idx = Math.max(0, Math.min(index, currentFilteredProjects.length - 1));
  const p = currentFilteredProjects[idx];
  if (!p) return;

  activeMemoryIndex = -1;
  activeActionIndex = -1;
  activeProjectIndex = idx;
  setSpotNav(true, idx, currentFilteredProjects.length);

  const life = parseProjectLifecycle(p.current_status);
  const visCls = (p.visibility || 'shared') === 'shared' ? '' : 'warn';
  const updatedStr = formatReadableDateTime(p.updated_at);
  const body = document.getElementById('spotcardBody');

  if (editMode) {
    spotProjTags = new Set(life.tags);
    spotProjExtraTags = life.extraTags.slice();
    const statusBody = life.body || '';
    const vis = p.visibility || 'shared';

    body.innerHTML = `
      <div class="reader-top">
        <div class="reader-badges">
          <span class="badge proj">EDIT PROJECT</span>
          <span class="badge mono">${esc(p.slug)}</span>
          <span class="badge">v${esc(p.version)}</span>
        </div>
        <span class="reader-time">Updated ${esc(updatedStr)}</span>
      </div>

      <h2 class="reader-title">Edit ${esc(p.name)}</h2>

      <div class="grid2" style="margin-bottom:10px">
        <div class="field">
          <label class="field-label" for="spotProjName">Project Name</label>
          <input id="spotProjName" type="text" value="${esc(p.name)}" />
        </div>
        <div class="field">
          <label class="field-label" for="spotProjVis">Visibility</label>
          <select id="spotProjVis">
            <option value="shared"${vis === 'shared' ? ' selected' : ''}>shared</option>
            <option value="restricted"${vis === 'restricted' ? ' selected' : ''}>restricted</option>
            <option value="private"${vis === 'private' ? ' selected' : ''}>private</option>
          </select>
        </div>
      </div>

      <div class="field" style="margin-bottom:10px">
        <span class="field-label">Lifecycle Status (select one or more)</span>
        <div id="spotProjLifePicker" class="tag-picker"></div>
      </div>

      <div class="field" style="margin-bottom:10px">
        <label class="field-label" for="spotProjHandoff">Handoff Markdown Path</label>
        <input id="spotProjHandoff" type="text" value="${esc(p.handoff_path || '')}" placeholder="/path/to/repo/HANDOFF.md" />
      </div>

      <div class="field" style="margin-bottom:10px">
        <label class="field-label" for="spotProjObj">Objective</label>
        <textarea id="spotProjObj" rows="2" onkeydown="if((event.metaKey||event.ctrlKey)&&event.key==='Enter'){event.preventDefault();saveProjectFromSpotcard(${idx});}">${esc(p.objective || '')}</textarea>
      </div>

      <div class="field" style="margin-bottom:10px">
        <label class="field-label" for="spotProjStatus">Current Status</label>
        <textarea id="spotProjStatus" rows="3" onkeydown="if((event.metaKey||event.ctrlKey)&&event.key==='Enter'){event.preventDefault();saveProjectFromSpotcard(${idx});}">${esc(statusBody)}</textarea>
      </div>

      <div class="field" style="margin-bottom:10px">
        <label class="field-label" for="spotProjDec">Latest Decisions (one per line)</label>
        <textarea id="spotProjDec" rows="4" onkeydown="if((event.metaKey||event.ctrlKey)&&event.key==='Enter'){event.preventDefault();saveProjectFromSpotcard(${idx});}">${esc((p.latest_decisions || []).join('\n'))}</textarea>
      </div>

      <div class="field" style="margin-bottom:14px">
        <label class="field-label" for="spotProjTasks">Pending Tasks (one per line)</label>
        <textarea id="spotProjTasks" rows="3" onkeydown="if((event.metaKey||event.ctrlKey)&&event.key==='Enter'){event.preventDefault();saveProjectFromSpotcard(${idx});}">${esc((p.pending_tasks || []).join('\n'))}</textarea>
      </div>

      <div class="reader-footer">
        <span style="font-size:12px;color:var(--muted)">&#8984;/Ctrl+Enter to save</span>
        <div class="reader-footer-actions">
          <button onclick="openProjectSpotcard(${idx}, false)">Cancel</button>
          <button id="btnSaveSpotProject" class="primary" onclick="saveProjectFromSpotcard(${idx})">Save Changes</button>
        </div>
      </div>
    `;
    renderLifecyclePicker('spotProjLifePicker', spotProjTags, 'toggleSpotProjTag');
    body.scrollTop = 0;
    document.getElementById('spotOverlay').classList.add('open');
    const st = document.getElementById('spotProjStatus');
    if (st) st.focus();
    return;
  }

  const decs = Array.isArray(p.latest_decisions) ? p.latest_decisions : [];
  const tasks = Array.isArray(p.pending_tasks) ? p.pending_tasks : [];

  const sections = [];
  if (p.objective) {
    sections.push(`<div class="reader-sec"><div class="reader-sec-title">Objective</div>${formatHumanBodyHtml(p.objective)}</div>`);
  }
  sections.push(`<div class="reader-sec"><div class="reader-sec-title">Current Status</div>${formatHumanBodyHtml(life.body || p.current_status || '(none)')}</div>`);
  if (decs.length) {
    sections.push(`<div class="reader-sec"><div class="reader-sec-title">Latest Decisions (${decs.length})</div><ul class="reader-ul">${decs.map(d => `<li class="reader-li">${formatListItemRich(String(d))}</li>`).join('')}</ul></div>`);
  }
  if (tasks.length) {
    sections.push(`<div class="reader-sec"><div class="reader-sec-title">Pending Tasks (${tasks.length})</div><ul class="reader-ul">${tasks.map(t => `<li class="reader-li">${formatListItemRich(String(t))}</li>`).join('')}</ul></div>`);
  } else {
    sections.push(`<div class="reader-sec"><div class="reader-sec-title">Pending Tasks</div><p class="reader-p" style="color:var(--muted)">No pending tasks.</p></div>`);
  }
  if (p.handoff_path) {
    sections.push(`<div class="reader-sec"><div class="reader-sec-title">Handoff File</div><p class="reader-p"><code class="reader-code">${esc(p.handoff_path)}</code></p></div>`);
  }

  body.innerHTML = `
    <div class="reader-top">
      <div class="reader-badges">
        ${renderLifecycleBadgesHtml(life)}
        <span class="badge proj">PROJECT</span>
        <span class="badge ${visCls}">${esc(p.visibility || 'shared')}</span>
        <span class="badge mono">${esc(p.slug)}</span>
      </div>
      <span class="reader-time" title="${esc(p.updated_at || '')}">${esc(updatedStr)}</span>
    </div>

    <h2 class="reader-title">${esc(p.name)}</h2>

    <div class="reader-box">
      ${sections.join('')}
    </div>

    <div class="reader-footer">
      <div class="reader-footer-pills">
        <span class="badge">v${esc(p.version)}</span>
        <span class="badge">${decs.length} decisions</span>
        <span class="badge">${tasks.length} pending</span>
      </div>
      <div class="reader-footer-actions">
        <button onclick="copyProjectSummary(${idx})">Copy</button>
        <button class="primary" onclick="openProjectSpotcard(${idx}, true)">Edit Project</button>
      </div>
    </div>
  `;
  body.scrollTop = 0;
  document.getElementById('spotOverlay').classList.add('open');
}

async function copyProjectSummary(idx) {
  const p = currentFilteredProjects[idx];
  if (!p) return;
  const lines = [
    `${p.name} (${p.slug}, v${p.version})`,
    p.objective ? `Objective: ${p.objective}` : '',
    p.current_status ? `Status: ${p.current_status}` : '',
    (p.latest_decisions || []).length ? `Decisions:\n- ${(p.latest_decisions || []).join('\n- ')}` : '',
    (p.pending_tasks || []).length ? `Pending Tasks:\n- ${(p.pending_tasks || []).join('\n- ')}` : '',
    p.handoff_path ? `Handoff: ${p.handoff_path}` : ''
  ].filter(Boolean).join('\n\n');
  try {
    await navigator.clipboard.writeText(lines);
    toast('Copied project summary');
  } catch (_) {
    toast('Copy failed');
  }
}

async function saveProjectFromSpotcard(idx) {
  const p = currentFilteredProjects[idx];
  if (!p) return;
  const btn = document.getElementById('btnSaveSpotProject');
  const name = (document.getElementById('spotProjName')?.value || '').trim() || p.name;
  const visibility = document.getElementById('spotProjVis')?.value || p.visibility || 'shared';
  const handoff_path = (document.getElementById('spotProjHandoff')?.value || '').trim() || null;
  const objective = (document.getElementById('spotProjObj')?.value || '').trim();
  const rawStatus = (document.getElementById('spotProjStatus')?.value || '').trim();
  const current_status = applyProjectLifecycle(spotProjTags, spotProjExtraTags, rawStatus);
  const latest_decisions = (document.getElementById('spotProjDec')?.value || '')
    .split(/\r?\n/).map(s => s.trim()).filter(Boolean);
  const pending_tasks = (document.getElementById('spotProjTasks')?.value || '')
    .split(/\r?\n/).map(s => s.trim()).filter(Boolean);

  if (btn) { btn.disabled = true; btn.textContent = 'Saving...'; }
  try {
    await api('/admin/projects', {
      method: 'PUT',
      body: JSON.stringify({
        name,
        slug: p.slug,
        objective,
        current_status,
        latest_decisions,
        pending_tasks,
        handoff_path,
        visibility
      })
    });
    toast('Project updated: ' + name);
    await Promise.all([loadProjects(), loadActions(), refreshStatus()]);
    const newIdx = currentFilteredProjects.findIndex(x => x.slug === p.slug);
    if (newIdx >= 0) {
      openProjectSpotcard(newIdx, false);
    } else {
      closeSpotcard();
    }
  } catch (_) {
    if (btn) { btn.disabled = false; btn.textContent = 'Save Changes'; }
  }
}

async function loadProjects() {
  const list = await api('/admin/projects');
  loadedProjects = Array.isArray(list) ? list : [];
  populateProjectSelect();
  applyProjectView();
}

async function saveProject() {
  const selVal = document.getElementById('projSelect').value;
  let name = '';
  let slug = null;
  if (selVal === '__new__') {
    name = document.getElementById('projNameCustom').value.trim();
  } else {
    const existing = loadedProjects.find(x => x.slug === selVal);
    name = existing ? existing.name : selVal;
    slug = selVal;
  }
  if (!name) {
    toast('Please select an existing project or enter a new project name');
    return;
  }
  const visibility = document.getElementById('projVis').value || 'shared';
  const rawStatus = document.getElementById('projStatus').value.trim();
  const current_status = applyProjectLifecycle(formProjTags, formProjExtraTags, rawStatus);
  const dec = document.getElementById('projDec').value.split(/\r?\n/).map(s => s.trim()).filter(Boolean);
  const tasks = document.getElementById('projTasks').value.split(/\r?\n/).map(s => s.trim()).filter(Boolean);
  const handoff_path = document.getElementById('projHandoff').value.trim() || null;
  const objective = document.getElementById('projObj').value.trim();

  await api('/admin/projects', {
    method: 'PUT',
    body: JSON.stringify({
      name,
      slug,
      objective: objective || null,
      current_status: current_status || null,
      latest_decisions: selVal === '__new__' ? (dec.length ? dec : null) : dec,
      pending_tasks: selVal === '__new__' ? (tasks.length ? tasks : null) : tasks,
      handoff_path,
      visibility
    })
  });
  toast('Project saved & mirrored: ' + name);
  resetProjectForm();
  toggleDrawer('addProjectDrawer', false);
  await refreshAll();
}

async function loadArchive() {
  const list = await api('/admin/archive');
  const el = document.getElementById('archiveList');
  if (!list.length) {
    el.innerHTML = '<div style="color:var(--muted);font-size:13px">No archived conversations yet. Use `mnemosyne import` or `/v1/archive/ingest`.</div>';
    return;
  }
  el.innerHTML = list.map(c => `
    <div class="item">
      <div class="item-meta">
        <span class="badge">${esc(c.source_app)}</span>
        <strong>${esc(c.title)}</strong>
        <span>${c.message_count} messages</span>
        <span class="badge ${c.extracted_at?'ok':'warn'}">${c.extracted_at ? 'Extracted' : 'Unextracted'}</span>
        <span class="mono">${esc(c.id)}</span>
      </div>
    </div>`).join('');
}

async function runExtraction() {
  const model = document.getElementById('extractModel').value.trim() || null;
  const limit = Number(document.getElementById('extractLimit').value) || 5;
  toast('Running local Ollama extraction...');
  const res = await api('/admin/extract', { method: 'POST', body: JSON.stringify({ model, limit }) });
  toast(`Extracted ${res.conversations_processed || 0} convs -> ${res.candidate_memories_queued || 0} pending candidates`);
  await refreshAll();
}

async function loadClients() {
  const list = await api('/admin/clients');
  const el = document.getElementById('clientList');
  if (!list.length) {
    el.innerHTML = '<div style="color:var(--muted);font-size:13px">No client tokens yet.</div>';
    return;
  }
  el.innerHTML = list.map(c => `
    <div class="item">
      <div class="item-meta">
        <strong>${esc(c.name)}</strong>
        <span class="badge">${esc(c.role)}</span>
        <span class="badge ${c.revoked_at?'danger':'ok'}">${c.revoked_at ? 'Revoked' : 'Active'}</span>
        <span class="mono">${esc(c.id)}</span>
      </div>
      <div style="font-size:12px;color:var(--muted);margin-bottom:6px">
        Allowed: ${esc((c.allowed_categories||[]).join(', '))} | Denied: ${esc((c.denied_categories||[]).join(', ') || 'none')}
      </div>
      ${!c.revoked_at ? `<button class="danger" onclick="revokeClient('${esc(c.id)}')">Revoke</button>` : ''}
    </div>`).join('');
}

async function createClient() {
  const name = document.getElementById('cliName').value.trim();
  if (!name) return;
  const allowed_categories = document.getElementById('cliAllow').value.split(',').map(s=>s.trim()).filter(Boolean);
  const denied_categories = document.getElementById('cliDeny').value.split(',').map(s=>s.trim()).filter(Boolean);
  const res = await api('/admin/clients', {
    method: 'POST',
    body: JSON.stringify({
      name,
      role: document.getElementById('cliRole').value,
      allowed_categories,
      denied_categories,
      can_auto_approve_explicit: document.getElementById('cliAuto').checked
    })
  });
  if (res.token) {
    const box = document.getElementById('newTokenBox');
    box.style.display = 'block';
    box.textContent = 'Save this token now (shown once):\n' + res.token;
    document.getElementById('cliName').value = '';
    await loadClients();
  } else {
    toast(res.message || 'Error creating client');
  }
}

async function revokeClient(id) {
  await api('/admin/clients/' + id + '/revoke', { method: 'POST' });
  toast('Client revoked');
  await loadClients();
}

async function loadHealth() {
  const h = await api('/admin/health');
  const hb = document.getElementById('healthBadge');
  const ab = document.getElementById('alertBanner');
  const alerts = h.active_alerts || [];
  if (h.status === 'healthy' && alerts.length === 0) {
    hb.textContent = 'Health: OK';
    hb.className = 'badge ok';
    ab.classList.remove('active');
  } else if (h.status !== 'healthy') {
    hb.textContent = 'Health: UNHEALTHY';
    hb.className = 'badge danger';
    ab.textContent = 'SYSTEM HEALTH ALERT: ' + (h.errors || []).concat(alerts).join(' | ');
    ab.classList.add('active');
  } else {
    hb.textContent = 'Health: ATTENTION';
    hb.className = 'badge warn';
    ab.textContent = 'DOCTOR ALERT: ' + alerts.join(' | ');
    ab.classList.add('active');
  }

  const wd = h.watchdog || {};
  document.getElementById('watchdogSummary').innerHTML =
    `DB Read/Write Canary: <strong>${h.db_ok ? 'OK' : 'FAILED'}</strong> | ` +
    `Markdown Mirror: <strong>${h.mirror_ok ? 'OK' : 'MISSING'}</strong> | ` +
    `Watchdog Last Check: <strong>${esc(wd.last_check || 'pending')}</strong> | ` +
    `Watchdog Status: <strong>${esc(wd.last_status || 'init')}</strong> | ` +
    `Auto-Restarts: <strong>${wd.total_restarts ?? 0}</strong>`;

  renderDoctorReport(h.last_doctor);
}

function renderDoctorReport(rep) {
  const el = document.getElementById('doctorChecks');
  if (!rep || !rep.checks) {
    el.innerHTML = '<div style="color:var(--muted);font-size:13px">No doctor run recorded yet.</div>';
    return;
  }
  const head = `<div class="item-meta" style="margin-bottom:10px">
    <span class="badge ${rep.overall_status==='healthy'||rep.overall_status==='healed'?'ok':(rep.overall_status==='degraded'?'warn':'danger')}">${esc(rep.overall_status)}</span>
    <span>trigger: ${esc(rep.trigger)}</span>
    <span>at: ${esc(rep.timestamp)}</span>
  </div>`;
  const rows = rep.checks.map(c => `
    <div class="item">
      <div class="item-meta">
        <span class="badge ${c.severity==='ok'||c.severity==='fixed'?'ok':(c.severity==='warn'?'warn':'danger')}">${esc(c.severity)}</span>
        <strong>${esc(c.name)}</strong>
        ${c.auto_fixed ? '<span class="badge ok">AUTO-FIXED</span>' : ''}
      </div>
      <div class="item-content">${esc(c.message)}</div>
      ${c.fix_detail ? `<div style="font-size:12px;color:var(--green)">Fix: ${esc(c.fix_detail)}</div>` : ''}
    </div>`).join('');
  el.innerHTML = head + rows;
}

async function runDoctor(autoFix) {
  toast('Running Mnemosyne Doctor...');
  const rep = await api('/admin/doctor', { method: 'POST', body: JSON.stringify({ auto_fix: autoFix, notify: false }) });
  renderDoctorReport(rep);
  toast('Doctor finished: ' + (rep.overall_status || 'done'));
  await loadHealth();
}

let pendingRestoreFile = null;

function openBackupSpotcard() {
  pendingRestoreFile = null;
  activeMemoryIndex = -1;
  activeActionIndex = -1;
  activeProjectIndex = -1;
  setSpotNav(false);
  document.getElementById('spotcardBody').innerHTML = `
    <div class="spot-head">
      <div>
        <div class="item-meta" style="margin-bottom:6px">
          <span class="badge ok">BACKUP &amp; RESTORE</span>
          <span class="mono" style="color:var(--muted)">WAL-safe SQLite snapshot</span>
        </div>
        <h3 style="margin:0;font-size:17px">On-Demand Backup &amp; Restore</h3>
      </div>
      <button onclick="closeSpotcard()">Close</button>
    </div>

    <div class="grid2" style="gap:12px">
      <div class="item" style="margin-bottom:0;display:flex;flex-direction:column;justify-content:space-between;gap:12px">
        <div>
          <h3 style="margin:0 0 6px;font-size:15px">1. Take Backup</h3>
          <div style="font-size:13px;color:var(--muted);line-height:1.45">
            Creates a fresh verified SQLite snapshot (<span class="mono">.db.gz</span>) and opens a Save dialog so you can choose any folder.
          </div>
        </div>
        <div>
          <button id="btnTakeBackup" class="primary" style="width:100%" onclick="runOnDemandBackup()">Take Backup</button>
        </div>
      </div>

      <div class="item" style="margin-bottom:0;display:flex;flex-direction:column;justify-content:space-between;gap:12px">
        <div>
          <h3 style="margin:0 0 6px;font-size:15px">2. Restore from Backup</h3>
          <div style="font-size:13px;color:var(--muted);line-height:1.45">
            Select a <span class="mono">.db</span> or <span class="mono">.db.gz</span> backup file. Validates integrity and saves a safety backup of your current DB before restoring.
          </div>
        </div>
        <div>
          <input id="backupRestoreInput" type="file" accept=".db,.gz" style="display:none" onchange="onBackupFileSelected(this)" />
          <button id="btnSelectRestore" style="width:100%" onclick="document.getElementById('backupRestoreInput').click()">Select Backup File...</button>
        </div>
      </div>
    </div>

    <div id="backupSpotStatus" style="margin-top:14px"></div>
  `;
  document.getElementById('spotOverlay').classList.add('open');
}

async function runOnDemandBackup() {
  const btn = document.getElementById('btnTakeBackup');
  const statusEl = document.getElementById('backupSpotStatus');
  btn.disabled = true;
  btn.textContent = 'Preparing backup...';
  statusEl.innerHTML = '<div class="spot-path">Creating WAL-safe snapshot and verifying integrity...</div>';
  try {
    const res = await fetch('/admin/backup/download', {
      method: 'POST',
      headers: { 'X-Mnemosyne-Admin': ADMIN_TOKEN }
    });
    if (!res.ok) {
      let msg = 'HTTP ' + res.status;
      try { const e = await res.json(); if (e && e.message) msg = e.message; } catch (_) {}
      throw new Error(msg);
    }
    const filename = res.headers.get('X-Mnemosyne-Filename') || 'mnemosyne-backup.db.gz';
    const blob = await res.blob();
    const sizeMb = (blob.size / (1024 * 1024)).toFixed(2);

    if (window.showSaveFilePicker) {
      try {
        const handle = await window.showSaveFilePicker({
          suggestedName: filename,
          types: [{ description: 'Mnemosyne SQLite Backup (.db.gz)', accept: { 'application/gzip': ['.gz'] } }]
        });
        const writable = await handle.createWritable();
        await writable.write(blob);
        await writable.close();
        statusEl.innerHTML = `<div class="diff-box diff-added"><div class="diff-label" style="color:var(--green)">Backup Saved</div><div class="mono">${esc(handle.name || filename)} (${sizeMb} MB)</div></div>`;
        toast('Backup saved: ' + (handle.name || filename));
        return;
      } catch (err) {
        if (err && err.name === 'AbortError') {
          statusEl.innerHTML = '<div class="spot-path" style="color:var(--muted)">Save cancelled.</div>';
          return;
        }
      }
    }

    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = filename;
    document.body.appendChild(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 4000);
    statusEl.innerHTML = `<div class="diff-box diff-added"><div class="diff-label" style="color:var(--green)">Backup Downloaded</div><div class="mono">${esc(filename)} (${sizeMb} MB)</div></div>`;
    toast('Backup downloaded: ' + filename);
  } catch (e) {
    statusEl.innerHTML = `<div class="diff-box diff-removed"><div class="diff-label" style="color:var(--red)">Backup Failed</div><div>${esc(e.message || String(e))}</div></div>`;
    toast('Backup failed: ' + (e.message || e));
  } finally {
    btn.disabled = false;
    btn.textContent = 'Take Backup';
  }
}

function onBackupFileSelected(input) {
  const file = input.files && input.files[0];
  if (!file) return;
  pendingRestoreFile = file;
  const sizeMb = (file.size / (1024 * 1024)).toFixed(2);
  document.getElementById('backupSpotStatus').innerHTML = `
    <div class="spot-path" style="border-color:var(--amber)">
      <div style="font-size:12px;color:var(--amber);font-weight:700;margin-bottom:4px">READY TO RESTORE</div>
      <div class="mono" style="margin-bottom:6px">${esc(file.name)} (${sizeMb} MB)</div>
      <div style="font-size:12.5px;color:var(--muted);margin-bottom:10px">
        This replaces your live Mnemosyne database with the selected backup. A pre-restore safety snapshot of your current DB will be saved automatically in <span class="mono">~/.mnemosyne/backups/</span> first.
      </div>
      <div class="row">
        <button id="btnConfirmRestore" class="danger" onclick="confirmAndRestoreBackup()">Confirm &amp; Restore</button>
        <button onclick="pendingRestoreFile=null;document.getElementById('backupSpotStatus').innerHTML=''">Cancel</button>
      </div>
    </div>
  `;
  input.value = '';
}

async function confirmAndRestoreBackup() {
  if (!pendingRestoreFile) return;
  const file = pendingRestoreFile;
  const btn = document.getElementById('btnConfirmRestore');
  const statusEl = document.getElementById('backupSpotStatus');
  if (btn) { btn.disabled = true; btn.textContent = 'Restoring...'; }
  statusEl.innerHTML = `<div class="spot-path">Validating and restoring <span class="mono">${esc(file.name)}</span>...</div>`;
  try {
    const buf = await file.arrayBuffer();
    const res = await fetch('/admin/backup/restore', {
      method: 'POST',
      headers: {
        'Content-Type': 'application/octet-stream',
        'X-Mnemosyne-Admin': ADMIN_TOKEN
      },
      body: buf
    });
    const data = await res.json().catch(() => ({}));
    if (!res.ok) {
      throw new Error(data.message || ('HTTP ' + res.status));
    }
    pendingRestoreFile = null;
    statusEl.innerHTML = `
      <div class="diff-box diff-added">
        <div class="diff-label" style="color:var(--green)">Restore Complete</div>
        <div>Restored <strong>${esc(data.active_memories)}</strong> active memories and <strong>${esc(data.projects)}</strong> projects.</div>
        <div style="margin-top:6px;font-size:12px;color:var(--muted)">Pre-restore safety backup: <span class="mono">${esc(data.safety_backup_path)}</span></div>
      </div>
    `;
    toast('Backup restored successfully');
    await refreshAll();
  } catch (e) {
    statusEl.innerHTML = `<div class="diff-box diff-removed"><div class="diff-label" style="color:var(--red)">Restore Failed (Live DB Untouched)</div><div>${esc(e.message || String(e))}</div></div>`;
    toast('Restore failed: ' + (e.message || e));
  }
}

async function refreshAll() {
  await Promise.all([refreshStatus(), loadHealth(), loadActions(), loadPending(), loadCategories(), loadAllMemories(), loadCoreAndWorking(), loadProjects(), loadArchive(), loadClients()]);
}

refreshAll();
connectActionStream();
</script>
</body>
</html>
"##;
