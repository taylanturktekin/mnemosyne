pub mod mcp;
pub mod openapi;
pub mod ui;

use crate::domain::{ClientContext, OpStatus, ProtocolResponse};
use crate::service::doctor::{
    export_gzipped_backup, quick_health_check, restore_from_backup_bytes, run_doctor,
};
use crate::service::extractor::extract_from_archive;
use crate::service::{
    ArchiveIngestParams, ArchiveSearchParams, CreateClientRequest, ForgetParams, MnemosyneService,
    ProjectQuery, ProjectUpsertParams, RelateParams, SaveParams, SearchParams, UpdateParams,
    WorkingUpdateParams,
};
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, Request, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::middleware::{self, Next};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::time::Duration;
use tokio_stream::wrappers::ReceiverStream;
use tower_http::cors::{AllowOrigin, CorsLayer};

pub fn build_router(svc: MnemosyneService) -> Router {
    let port = svc.cfg.port;
    let allowed_origins = vec![
        HeaderValue::from_str(&format!("http://127.0.0.1:{port}"))
            .expect("valid loopback origin"),
        HeaderValue::from_str(&format!("http://localhost:{port}"))
            .expect("valid localhost origin"),
    ];
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(allowed_origins))
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::OPTIONS])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            HeaderName::from_static("x-mnemosyne-admin"),
            HeaderName::from_static("x-mnemosyne-private"),
            HeaderName::from_static("x-mnemosyne-session"),
        ]);

    let admin_routes = Router::new()
        // Local Owner Governance API (protected by loopback Host/Origin + per-boot admin token or owner Bearer token)
        .route("/admin/health", get(admin_health))
        .route("/admin/doctor", post(admin_run_doctor))
        .route("/admin/backup/download", post(admin_backup_download))
        .route(
            "/admin/backup/restore",
            post(admin_backup_restore).layer(DefaultBodyLimit::max(100 * 1024 * 1024)),
        )
        .route("/admin/actions", get(admin_list_actions))
        .route("/admin/actions/stream", get(admin_stream_actions))
        .route("/admin/status", get(admin_status))
        .route("/admin/privacy", post(admin_set_privacy))
        .route("/admin/sync-mirror", post(admin_sync_mirror))
        .route("/admin/pending", get(admin_pending))
        .route("/admin/pending/{id}/approve", post(admin_approve))
        .route("/admin/pending/{id}/reject", post(admin_reject))
        .route("/admin/forgets", get(admin_forgets))
        .route("/admin/forgets/{id}", post(admin_resolve_forget))
        .route("/admin/categories", get(admin_list_categories))
        .route("/admin/memories", get(admin_list_memories).post(admin_save_memory))
        .route("/admin/search", post(admin_search))
        .route("/admin/forget", post(admin_forget))
        .route("/admin/core", get(admin_get_core).post(admin_upsert_core))
        .route("/admin/working", get(admin_get_working).put(admin_update_working))
        .route("/admin/projects", get(admin_list_projects).put(admin_upsert_project))
        .route("/admin/archive", get(admin_list_archive))
        .route("/admin/extract", post(admin_run_extract))
        .route("/admin/clients", get(admin_list_clients).post(admin_create_client))
        .route("/admin/clients/{id}/revoke", post(admin_revoke_client))
        .route_layer(middleware::from_fn_with_state(svc.clone(), require_local_admin));

    Router::new()
        // Embedded Web UI + Health + OpenAPI + MCP Streamable HTTP
        .route("/", get(serve_ui))
        .route("/healthz", get(serve_healthz))
        .route("/openapi.json", get(serve_openapi))
        .route("/mcp", post(handle_http_mcp))
        // Authenticated v1 Protocol REST API
        .route("/v1/status", get(v1_status))
        .route("/v1/core", get(v1_core))
        .route("/v1/working", get(v1_get_working).put(v1_update_working))
        .route("/v1/categories", get(v1_categories))
        .route("/v1/search", post(v1_search))
        .route("/v1/memories", post(v1_save))
        .route("/v1/memories/{id}", get(v1_get).put(v1_update))
        .route("/v1/relations", post(v1_relate))
        .route("/v1/forget", post(v1_forget))
        .route("/v1/projects/{project}", get(v1_get_project))
        .route("/v1/projects", put(v1_upsert_project))
        .route("/v1/archive/search", post(v1_search_archive))
        .route("/v1/archive/ingest", post(v1_ingest_archive))
        .merge(admin_routes)
        .layer(cors)
        .with_state(svc)
}

fn is_loopback_host(host: &str, port: u16) -> bool {
    let h = host.trim().to_ascii_lowercase();
    h == format!("127.0.0.1:{port}")
        || h == format!("localhost:{port}")
        || h == format!("[::1]:{port}")
        || h == "127.0.0.1"
        || h == "localhost"
        || h == "[::1]"
}

fn is_loopback_origin(origin: &str, port: u16) -> bool {
    let o = origin.trim().to_ascii_lowercase();
    o == format!("http://127.0.0.1:{port}")
        || o == format!("http://localhost:{port}")
        || o == format!("http://[::1]:{port}")
}

fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn extract_query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key && !v.is_empty() {
                return Some(v.to_string());
            }
        }
    }
    None
}

async fn require_local_admin(
    State(svc): State<MnemosyneService>,
    req: Request,
    next: Next,
) -> Response {
    let port = svc.cfg.port;
    let headers = req.headers();

    if let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) {
        if !is_loopback_host(host, port) {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "status": "permission_denied",
                    "message": "Admin API only accepts loopback Host headers."
                })),
            )
                .into_response();
        }
    }

    if let Some(origin) = headers.get(header::ORIGIN).and_then(|v| v.to_str().ok()) {
        if !is_loopback_origin(origin, port) {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({
                    "status": "permission_denied",
                    "message": "Cross-origin requests to Admin API are forbidden."
                })),
            )
                .into_response();
        }
    }

    // 1. Per-boot Web UI admin token (header or SSE query param)
    let header_token = headers
        .get("x-mnemosyne-admin")
        .and_then(|v| v.to_str().ok());
    let query_token = req
        .uri()
        .query()
        .and_then(|q| extract_query_param(q, "admin_token"));

    if header_token
        .map(|t| constant_time_eq(t, &svc.admin_token))
        .unwrap_or(false)
        || query_token
            .as_deref()
            .map(|t| constant_time_eq(t, &svc.admin_token))
            .unwrap_or(false)
    {
        return next.run(req).await;
    }

    // 2. Owner-role Bearer token (for local CLI/scripts)
    if let Some(bearer) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")))
    {
        if let Ok(Some(ctx)) = svc.authenticate_token(bearer, None, false) {
            if ctx.is_owner() {
                return next.run(req).await;
            }
        }
    }

    (
        StatusCode::UNAUTHORIZED,
        Json(json!({
            "status": "permission_denied",
            "message": "Missing or invalid admin session token. Open the local Web UI or pass an owner Bearer token."
        })),
    )
        .into_response()
}

async fn serve_ui(State(svc): State<MnemosyneService>, headers: HeaderMap) -> impl IntoResponse {
    if let Some(host) = headers.get(header::HOST).and_then(|v| v.to_str().ok()) {
        if !is_loopback_host(host, svc.cfg.port) {
            return (StatusCode::FORBIDDEN, Html("Forbidden host".to_string())).into_response();
        }
    }
    let html = ui::DASHBOARD_HTML
        .replace("__MNEMOSYNE_ADMIN_TOKEN__", &svc.admin_token)
        .replace("__MNEMOSYNE_VERSION__", crate::domain::PROTOCOL_VERSION);
    (
        [
            (header::CACHE_CONTROL, "no-store"),
            (header::X_FRAME_OPTIONS, "DENY"),
        ],
        Html(html),
    )
        .into_response()
}

async fn serve_healthz(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    let (healthy, payload) = quick_health_check(&svc.cfg, &svc.db);
    let code = if healthy {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (code, Json(payload))
}

async fn serve_openapi(State(svc): State<MnemosyneService>) -> Json<Value> {
    Json(openapi::build_openapi_spec(&svc.cfg))
}

fn extract_client_ctx(
    svc: &MnemosyneService,
    headers: &HeaderMap,
) -> Result<ClientContext, (StatusCode, Json<Value>)> {
    let session_private = headers
        .get("x-mnemosyne-private")
        .and_then(|v| v.to_str().ok())
        .map(|s| s.eq_ignore_ascii_case("true") || s == "1")
        .unwrap_or(false);
    let session_id = headers
        .get("x-mnemosyne-session")
        .and_then(|v| v.to_str().ok())
        .map(String::from);

    let auth = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")));

    let Some(token) = auth else {
        return Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "status": "permission_denied",
                "message": "Missing Authorization: Bearer <token> header."
            })),
        ));
    };

    match svc.authenticate_token(token, session_id, session_private) {
        Ok(Some(ctx)) => Ok(ctx),
        Ok(None) => Err((
            StatusCode::UNAUTHORIZED,
            Json(json!({
                "status": "permission_denied",
                "message": "Invalid or revoked client token."
            })),
        )),
        Err(e) => Err((
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "status": "error", "message": e.to_string() })),
        )),
    }
}

async fn handle_http_mcp(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Json(req): Json<Value>,
) -> impl IntoResponse {
    let ctx = match extract_client_ctx(&svc, &headers) {
        Ok(c) => c,
        Err(e) => return e.into_response(),
    };
    match mcp::handle_mcp_request(&svc, &ctx, req).await {
        Some(resp) => (StatusCode::OK, Json(resp)).into_response(),
        None => StatusCode::ACCEPTED.into_response(),
    }
}

// =========================================================================
// v1 Protocol REST Endpoints
// =========================================================================

async fn v1_status(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => (StatusCode::OK, Json(serde_json::to_value(svc.memory_status(&ctx)).unwrap())).into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
struct CoreQuery {
    max_tokens: Option<usize>,
}

async fn v1_core(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Query(q): Query<CoreQuery>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_get_core(&ctx, q.max_tokens)).into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
struct WorkingQuery {
    scope: Option<String>,
    max_tokens: Option<usize>,
}

async fn v1_get_working(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Query(q): Query<WorkingQuery>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_get_working(&ctx, q.scope, q.max_tokens)).into_response(),
        Err(e) => e.into_response(),
    }
}

async fn v1_update_working(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Json(body): Json<WorkingUpdateParams>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_update_working(&ctx, body)).into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
struct CatQuery {
    parent: Option<String>,
    limit: Option<usize>,
}

async fn v1_categories(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Query(q): Query<CatQuery>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_list_categories(&ctx, q.parent, q.limit.unwrap_or(20))).into_response(),
        Err(e) => e.into_response(),
    }
}

async fn v1_search(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Json(body): Json<SearchParams>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_search(&ctx, body).await).into_response(),
        Err(e) => e.into_response(),
    }
}

async fn v1_save(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Json(body): Json<SaveParams>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_save(&ctx, body).await).into_response(),
        Err(e) => e.into_response(),
    }
}

async fn v1_get(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_get(&ctx, &id)).into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
struct UpdateBody {
    expected_version: i64,
    content: String,
    #[serde(default)]
    reason: String,
    #[serde(default = "default_true")]
    preserve_history: bool,
    valid_from: Option<String>,
}
fn default_true() -> bool {
    true
}

async fn v1_update(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateBody>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(
            svc.memory_update(
                &ctx,
                UpdateParams {
                    id,
                    expected_version: body.expected_version,
                    content: body.content,
                    reason: body.reason,
                    preserve_history: body.preserve_history,
                    valid_from: body.valid_from,
                },
            )
            .await,
        )
        .into_response(),
        Err(e) => e.into_response(),
    }
}

async fn v1_relate(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Json(body): Json<RelateParams>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_relate(&ctx, body)).into_response(),
        Err(e) => e.into_response(),
    }
}

async fn v1_forget(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Json(body): Json<ForgetParams>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_forget_request(&ctx, body)).into_response(),
        Err(e) => e.into_response(),
    }
}

#[derive(Deserialize)]
struct ProjectGetQuery {
    max_tokens: Option<usize>,
    include: Option<String>,
}

async fn v1_get_project(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Path(project): Path<String>,
    Query(q): Query<ProjectGetQuery>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => {
            let include = q
                .include
                .map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect())
                .unwrap_or_default();
            Json(svc.memory_get_project(
                &ctx,
                ProjectQuery {
                    project,
                    include,
                    max_tokens: q.max_tokens,
                },
            ))
            .into_response()
        }
        Err(e) => e.into_response(),
    }
}

async fn v1_upsert_project(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Json(body): Json<ProjectUpsertParams>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_upsert_project(&ctx, body)).into_response(),
        Err(e) => e.into_response(),
    }
}

async fn v1_search_archive(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Json(body): Json<ArchiveSearchParams>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_search_archive(&ctx, body)).into_response(),
        Err(e) => e.into_response(),
    }
}

async fn v1_ingest_archive(
    State(svc): State<MnemosyneService>,
    headers: HeaderMap,
    Json(body): Json<ArchiveIngestParams>,
) -> impl IntoResponse {
    match extract_client_ctx(&svc, &headers) {
        Ok(ctx) => Json(svc.memory_archive_ingest(&ctx, body)).into_response(),
        Err(e) => e.into_response(),
    }
}

// =========================================================================
// Local Owner Governance API (for embedded localhost Web UI)
// =========================================================================

async fn admin_health(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    let (_healthy, payload) = quick_health_check(&svc.cfg, &svc.db);
    Json(payload)
}

#[derive(Deserialize)]
struct DoctorReq {
    #[serde(default = "default_true")]
    auto_fix: bool,
    #[serde(default)]
    notify: bool,
}

async fn admin_run_doctor(
    State(svc): State<MnemosyneService>,
    Json(body): Json<DoctorReq>,
) -> impl IntoResponse {
    match run_doctor(&svc.cfg, &svc.db, body.auto_fix, body.notify, "web_ui_manual").await {
        Ok(report) => Json(serde_json::to_value(report).unwrap_or_default()),
        Err(e) => Json(json!({ "status": "error", "message": e.to_string() })),
    }
}

async fn admin_backup_download(State(svc): State<MnemosyneService>) -> Response {
    match export_gzipped_backup(&svc.cfg, &svc.db) {
        Ok((filename, bytes)) => {
            let mut resp = (StatusCode::OK, bytes).into_response();
            let headers = resp.headers_mut();
            headers.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/gzip"),
            );
            if let Ok(cd) = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")) {
                headers.insert(header::CONTENT_DISPOSITION, cd);
            }
            if let Ok(fn_hdr) = HeaderValue::from_str(&filename) {
                headers.insert(HeaderName::from_static("x-mnemosyne-filename"), fn_hdr);
            }
            resp
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "status": "error", "message": e.to_string() })),
        )
            .into_response(),
    }
}

async fn admin_backup_restore(
    State(svc): State<MnemosyneService>,
    body: Bytes,
) -> impl IntoResponse {
    match restore_from_backup_bytes(&svc.cfg, &svc.db, &body) {
        Ok(summary) => {
            let _ = svc.sync_mirror();
            (
                StatusCode::OK,
                Json(json!({
                    "status": "ok",
                    "active_memories": summary.active_memories,
                    "projects": summary.projects,
                    "safety_backup_path": summary.safety_backup_path,
                })),
            )
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "status": "error", "message": e.to_string() })),
        ),
    }
}

#[derive(Deserialize)]
struct ActionsQuery {
    limit: Option<usize>,
    after_id: Option<i64>,
}

async fn admin_list_actions(
    State(svc): State<MnemosyneService>,
    Query(q): Query<ActionsQuery>,
) -> impl IntoResponse {
    let lim = q.limit.unwrap_or(100).clamp(1, 500);
    Json(svc.list_action_events(lim, q.after_id).unwrap_or_default())
}

/// Real-time SSE feed combining instant in-process broadcast AND 1.5s SQLite tailing
/// so writes from external stdio MCP / CLI processes appear live in the Web UI too.
async fn admin_stream_actions(
    State(svc): State<MnemosyneService>,
) -> impl IntoResponse {
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Event, Infallible>>(64);
    let mut bcast = svc.subscribe_actions();

    tokio::spawn(async move {
        let mut last_id: i64 = svc
            .list_action_events(1, None)
            .ok()
            .and_then(|v| v.first().map(|e| e.id))
            .unwrap_or(0);

        let mut poll = tokio::time::interval(Duration::from_millis(1500));
        poll.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                ev = bcast.recv() => {
                    if let Ok(action) = ev {
                        if action.id > last_id {
                            last_id = action.id;
                            if let Ok(data) = serde_json::to_string(&action) {
                                if tx.send(Ok(Event::default().event("action").data(data))).await.is_err() {
                                    break;
                                }
                            }
                        }
                    }
                }
                _ = poll.tick() => {
                    if let Ok(new_events) = svc.list_action_events(50, Some(last_id)) {
                        for action in new_events {
                            if action.id > last_id {
                                last_id = action.id;
                                if let Ok(data) = serde_json::to_string(&action) {
                                    if tx.send(Ok(Event::default().event("action").data(data))).await.is_err() {
                                        return;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    });

    Sse::new(ReceiverStream::new(rx)).keep_alive(KeepAlive::default())
}

async fn admin_status(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    let ctx = svc.owner_context();
    Json(svc.memory_status(&ctx))
}

#[derive(Deserialize)]
struct PrivacyToggle {
    enabled: bool,
}

async fn admin_set_privacy(
    State(svc): State<MnemosyneService>,
    Json(body): Json<PrivacyToggle>,
) -> impl IntoResponse {
    match svc.set_global_privacy_mode(body.enabled) {
        Ok(()) => Json(json!({ "status": "ok", "privacy_mode": body.enabled })),
        Err(e) => Json(json!({ "status": "error", "message": e.to_string() })),
    }
}

async fn admin_sync_mirror(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    match svc.sync_mirror() {
        Ok(()) => Json(json!({
            "status": "ok",
            "message": format!("Synced Markdown mirror in {}", svc.cfg.exports_dir().display())
        })),
        Err(e) => Json(json!({ "status": "error", "message": e.to_string() })),
    }
}

async fn admin_pending(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    Json(
        svc.list_memories_by_status(Some("pending_approval"), 100)
            .unwrap_or_default(),
    )
}

async fn admin_approve(
    State(svc): State<MnemosyneService>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match svc.approve_memory(&id).await {
        Ok(rec) => (StatusCode::OK, Json(json!({ "status": "ok", "record": rec }))),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "status": "error", "message": e.to_string() })),
        ),
    }
}

async fn admin_reject(
    State(svc): State<MnemosyneService>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match svc.reject_memory(&id) {
        Ok(true) => (StatusCode::OK, Json(json!({ "status": "ok" }))),
        Ok(false) => (
            StatusCode::CONFLICT,
            Json(json!({
                "status": "empty",
                "message": "Pending memory not found or already resolved."
            })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "status": "error", "message": e.to_string() })),
        ),
    }
}

async fn admin_forgets(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    Json(svc.list_forget_requests().unwrap_or_default())
}

#[derive(Deserialize)]
struct ResolveForgetBody {
    approve: bool,
}

async fn admin_resolve_forget(
    State(svc): State<MnemosyneService>,
    Path(id): Path<String>,
    Json(body): Json<ResolveForgetBody>,
) -> impl IntoResponse {
    match svc.resolve_forget_request(&id, body.approve) {
        Ok(true) => (StatusCode::OK, Json(json!({ "status": "ok" }))),
        Ok(false) => (
            StatusCode::CONFLICT,
            Json(json!({
                "status": "empty",
                "message": "Pending forget request not found or already resolved."
            })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "status": "error", "message": e.to_string() })),
        ),
    }
}

#[derive(Deserialize)]
struct AdminMemoriesQuery {
    status: Option<String>,
    limit: Option<usize>,
}

async fn admin_list_categories(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    Json(svc.list_all_categories().unwrap_or_default())
}

async fn admin_list_memories(
    State(svc): State<MnemosyneService>,
    Query(q): Query<AdminMemoriesQuery>,
) -> impl IntoResponse {
    let lim = q.limit.unwrap_or(500).clamp(1, 2000);
    Json(
        svc.list_admin_memories_by_status(q.status.as_deref(), lim)
            .unwrap_or_default(),
    )
}

async fn admin_save_memory(
    State(svc): State<MnemosyneService>,
    Json(body): Json<SaveParams>,
) -> impl IntoResponse {
    let ctx = svc.owner_context();
    Json(svc.memory_save(&ctx, body).await)
}

async fn admin_search(
    State(svc): State<MnemosyneService>,
    Json(body): Json<SearchParams>,
) -> impl IntoResponse {
    let ctx = svc.owner_context();
    Json(svc.admin_search_memories(&ctx, body).await)
}

async fn admin_forget(
    State(svc): State<MnemosyneService>,
    Json(body): Json<ForgetParams>,
) -> impl IntoResponse {
    let ctx = svc.owner_context();
    Json(svc.memory_forget_request(&ctx, body))
}

async fn admin_get_core(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    let ctx = svc.owner_context();
    let mut val = serde_json::to_value(svc.memory_get_core(&ctx, Some(2000))).unwrap_or_default();
    if let Some(obj) = val.as_object_mut() {
        obj.insert(
            "entries".into(),
            json!(svc.list_core_entries().unwrap_or_default()),
        );
    }
    Json(val)
}

#[derive(Deserialize)]
struct CoreEntryBody {
    key: String,
    value: String,
    category: String,
    visibility: String,
}

async fn admin_upsert_core(
    State(svc): State<MnemosyneService>,
    Json(body): Json<CoreEntryBody>,
) -> impl IntoResponse {
    match svc.upsert_core_profile(&body.key, &body.value, &body.category, &body.visibility) {
        Ok(()) => Json(ProtocolResponse::<Value>::ok(json!({"saved": true}), 10, false)),
        Err(e) => Json(ProtocolResponse::<Value>::with_status(OpStatus::Error, e.to_string())),
    }
}

async fn admin_get_working(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    let ctx = svc.owner_context();
    Json(svc.memory_get_working(&ctx, Some("global".into()), Some(2000)))
}

async fn admin_update_working(
    State(svc): State<MnemosyneService>,
    Json(body): Json<WorkingUpdateParams>,
) -> impl IntoResponse {
    let ctx = svc.owner_context();
    Json(svc.memory_update_working(&ctx, body))
}

async fn admin_list_projects(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    Json(svc.list_projects().unwrap_or_default())
}

async fn admin_upsert_project(
    State(svc): State<MnemosyneService>,
    Json(body): Json<ProjectUpsertParams>,
) -> impl IntoResponse {
    let ctx = svc.owner_context();
    Json(svc.memory_upsert_project(&ctx, body))
}

async fn admin_list_archive(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    Json(svc.list_conversations(100).unwrap_or_default())
}

#[derive(Deserialize)]
struct ExtractBody {
    conversation_id: Option<String>,
    limit: Option<usize>,
    model: Option<String>,
}

async fn admin_run_extract(
    State(svc): State<MnemosyneService>,
    Json(body): Json<ExtractBody>,
) -> impl IntoResponse {
    match extract_from_archive(
        &svc,
        body.conversation_id.as_deref(),
        body.limit.unwrap_or(5),
        body.model.as_deref(),
    )
    .await
    {
        Ok(report) => Json(serde_json::to_value(report).unwrap_or_default()),
        Err(e) => Json(json!({ "status": "error", "message": e.to_string() })),
    }
}

async fn admin_list_clients(State(svc): State<MnemosyneService>) -> impl IntoResponse {
    Json(svc.list_clients().unwrap_or_default())
}

async fn admin_create_client(
    State(svc): State<MnemosyneService>,
    Json(body): Json<CreateClientRequest>,
) -> impl IntoResponse {
    match svc.create_client(body) {
        Ok((client, token)) => Json(json!({ "status": "ok", "client": client, "token": token })),
        Err(e) => Json(json!({ "status": "error", "message": e.to_string() })),
    }
}

async fn admin_revoke_client(
    State(svc): State<MnemosyneService>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match svc.revoke_client(&id) {
        Ok(ok) => Json(json!({ "status": if ok { "ok" } else { "empty" } })),
        Err(e) => Json(json!({ "status": "error", "message": e.to_string() })),
    }
}
