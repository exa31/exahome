//! Embedded Axum HTTP + SSE server with secret verification, audit logging, and SPA serving.

use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::{
    extract::{ConnectInfo, Path as AxumPath, Query, Request, State},
    http::{header, HeaderName, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        IntoResponse, Response,
    },
    routing::{delete, get, post, put},
    Json, Router,
};
use futures_util::stream::Stream;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::sync::{broadcast, oneshot};
use tokio_stream::wrappers::BroadcastStream;
use tokio_stream::StreamExt;
use tower_http::cors::{AllowOrigin, CorsLayer};

use crate::auth::{
    extract_client_ip, extract_user_agent, make_session_cookie_value, scope_allows,
    verify_request, RateLimiter, SESSION_COOKIE_NAME,
};
use crate::ac_protocol;
use crate::db::{AccessLog, Db, NewAccessLog, ServerSettings};
use crate::openapi;
use crate::store::{templates, Button, Remote, Store};
use crate::tuya::{cloud, ir_rf, lan};

#[cfg(feature = "embed-ui")]
#[derive(rust_embed::RustEmbed)]
#[folder = "../frontend/dist"]
struct EmbeddedUi;

#[derive(Debug, Clone, Serialize)]
pub struct StateEvent {
    pub event: String,
    pub remote_id: Option<String>,
    pub ts: String,
    pub state: Value,
}

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub db: Db,
    pub internal_token: String,
    pub cookie_key: String,
    pub rate_limiter: RateLimiter,
    pub log_tx: broadcast::Sender<AccessLog>,
    pub state_tx: broadcast::Sender<StateEvent>,
    pub static_dir: Option<PathBuf>,
    pub active_port: Arc<Mutex<u16>>,
    pub active_host: Arc<Mutex<String>>,
}

impl AppState {
    pub fn new(
        store: Store,
        db: Db,
        internal_token: String,
        static_dir: Option<PathBuf>,
    ) -> Self {
        let cookie_key = db.cookie_signing_key();
        let settings = db.get_settings();
        let (log_tx, _) = broadcast::channel(256);
        let (state_tx, _) = broadcast::channel(128);
        Self {
            store,
            db,
            internal_token,
            cookie_key,
            rate_limiter: RateLimiter::default(),
            log_tx,
            state_tx,
            static_dir,
            active_port: Arc::new(Mutex::new(settings.port)),
            active_host: Arc::new(Mutex::new(settings.bind_host)),
        }
    }

    pub fn build_state_payload(&self) -> Value {
        let data = self.store.snapshot();
        let devs: Vec<Value> = data.devices.iter().map(|d| d.to_api_json()).collect();
        let port = *self.active_port.lock().expect("port lock");
        let host = self.active_host.lock().expect("host lock").clone();
        let lan_ip = lan::get_lan_ip();
        json!({
            "devices": devs,
            "remotes": data.remotes,
            "templates": templates(),
            "ac_protocols": ac_protocol::list_protocols(),
            "lan_ip": lan_ip,
            "lan_url": format!("http://{lan_ip}:{port}"),
            "port": port,
            "bind_host": host,
        })
    }

    pub fn broadcast_state(&self, event: &str, remote_id: Option<&str>) {
        if self.state_tx.receiver_count() == 0 {
            return;
        }
        let _ = self.state_tx.send(StateEvent {
            event: event.to_string(),
            remote_id: remote_id.map(str::to_string),
            ts: chrono::Utc::now().to_rfc3339(),
            state: self.build_state_payload(),
        });
    }

    pub fn lan_url(&self) -> String {
        let port = *self.active_port.lock().expect("port lock");
        format!("http://{}:{port}", lan::get_lan_ip())
    }
}

pub struct ServerHandle {
    state: AppState,
    shutdown_tx: Mutex<Option<oneshot::Sender<()>>>,
}

impl ServerHandle {
    pub fn new(state: AppState) -> Self {
        Self {
            state,
            shutdown_tx: Mutex::new(None),
        }
    }

    pub fn is_running(&self) -> bool {
        self.shutdown_tx.lock().expect("tx lock").is_some()
    }

    pub fn start(&self, host: &str, port: u16) -> Result<(), String> {
        let mut slot = self.shutdown_tx.lock().expect("tx lock");
        if slot.is_some() {
            return Ok(());
        }
        let addr: SocketAddr = format!("{host}:{port}")
            .parse()
            .map_err(|e| format!("Alamat bind tidak valid ({host}:{port}): {e}"))?;
        let std_listener = std::net::TcpListener::bind(addr)
            .map_err(|e| format!("Gagal membuka port {addr}: {e}"))?;
        std_listener
            .set_nonblocking(true)
            .map_err(|e| format!("Socket error: {e}"))?;
        let listener = tokio::net::TcpListener::from_std(std_listener)
            .map_err(|e| format!("Tokio listener error: {e}"))?;

        *self.state.active_host.lock().expect("host lock") = host.to_string();
        *self.state.active_port.lock().expect("port lock") = port;

        let (tx, rx) = oneshot::channel::<()>();
        *slot = Some(tx);
        let router = build_router(self.state.clone());

        tokio::spawn(async move {
            let server = axum::serve(
                listener,
                router.into_make_service_with_connect_info::<SocketAddr>(),
            )
            .with_graceful_shutdown(async {
                let _ = rx.await;
            });
            if let Err(e) = server.await {
                tracing::error!("HTTP server error: {e}");
            }
        });
        Ok(())
    }

    pub fn stop(&self) {
        let tx = self.shutdown_tx.lock().expect("tx lock").take();
        if let Some(sender) = tx {
            let _ = sender.send(());
        }
    }

    pub async fn restart(&self, host: &str, port: u16) -> Result<(), String> {
        self.stop();
        tokio::time::sleep(Duration::from_millis(120)).await;
        self.start(host, port)
    }
}

fn describe_action(method: &str, path: &str) -> String {
    if path.ends_with("/ac-midea") || path.ends_with("/ac") {
        return "Smart AC Protocol".to_string();
    }
    if path.contains("/state-codes") {
        return match method {
            "DELETE" => "Hapus slot Per-State".to_string(),
            _ => "Simpan slot Per-State".to_string(),
        };
    }
    if path.ends_with("/press") {
        return "Tekan tombol remote".to_string();
    }
    if path.ends_with("/ir/inspect") {
        return "Inspeksi sinyal IR".to_string();
    }
    if path.ends_with("/ir/compare") {
        return "Bandingkan 2x tekan IR".to_string();
    }
    if path.ends_with("/learn-rf") {
        return "Rekam sinyal RF".to_string();
    }
    if path.ends_with("/learn") {
        return "Rekam sinyal IR".to_string();
    }
    if path.ends_with("/send-rf") {
        return "Kirim raw RF".to_string();
    }
    if path.ends_with("/send-ir") {
        return "Kirim raw IR".to_string();
    }
    if path.ends_with("/scan") {
        return "Scan LAN Tuya".to_string();
    }
    if path.ends_with("/auth/login") {
        return "Login Secret / PIN".to_string();
    }
    if path.ends_with("/auth/setup") {
        return "First-Time Setup".to_string();
    }
    if path.ends_with("/auth/verify-pin") {
        return "Verifikasi PIN Desktop".to_string();
    }
    if path.starts_with("/api/v1/security/pin") {
        return "Ubah Master PIN".to_string();
    }
    if path.starts_with("/api/v1/secrets") {
        return match method {
            "POST" => "Buat secret baru".to_string(),
            "DELETE" => "Cabut secret".to_string(),
            _ => "Lihat secrets".to_string(),
        };
    }
    if path.starts_with("/api/v1/server/settings") {
        return "Pengaturan server".to_string();
    }
    if path.ends_with("/state") && method == "PUT" {
        return "Sync status UI".to_string();
    }
    if path.ends_with("/test") {
        return "Tes koneksi device".to_string();
    }
    if path.ends_with("/dp") {
        return "Kirim raw DP".to_string();
    }
    if path.starts_with("/api/v1/cloud") {
        return "Tarik key Tuya Cloud".to_string();
    }
    if path.ends_with("/export") {
        return "Ekspor backup".to_string();
    }
    if path.ends_with("/import") {
        return "Impor backup".to_string();
    }
    format!("{method} {path}")
}

fn is_public_api(path: &str) -> bool {
    let p = path.strip_prefix("/api/v1").unwrap_or(path);
    matches!(
        p,
        "/health"
            | "/openapi.json"
            | "/auth/status"
            | "/auth/login"
            | "/auth/logout"
            | "/auth/setup"
            | "/auth/verify-pin"
    )
}

async fn auth_and_audit_middleware(
    State(state): State<AppState>,
    req: Request,
    next: Next,
) -> Response {
    let t0 = Instant::now();
    let method = req.method().as_str().to_string();
    let raw_path = req.uri().path().to_string();
    let path = if raw_path.starts_with("/api/v1") {
        raw_path
    } else {
        format!("/api/v1{raw_path}")
    };

    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0);
    let settings = state.db.get_settings();
    let (client_ip, country) = extract_client_ip(req.headers(), peer, settings.trust_proxy_headers);
    let user_agent = extract_user_agent(req.headers());
    let is_sse = path == "/api/v1/logs/stream" || path == "/api/v1/events";

    if is_public_api(&path) {
        let resp = next.run(req).await;
        if path != "/api/v1/health"
            && path != "/api/v1/openapi.json"
            && path != "/api/v1/auth/status"
        {
            let status_code = resp.status().as_u16();
            if let Some(log) = state.db.insert_log(NewAccessLog {
                client_ip,
                country,
                method: method.clone(),
                path: path.clone(),
                action: describe_action(&method, &path),
                auth_status: if status_code < 400 {
                    "OK".to_string()
                } else {
                    "UNAUTHORIZED".to_string()
                },
                secret_name: String::new(),
                status_code,
                latency_ms: t0.elapsed().as_millis() as u64,
                user_agent,
            }) {
                let _ = state.log_tx.send(log);
            }
        }
        return resp;
    }

    let auth_ctx = verify_request(
        req.headers(),
        &client_ip,
        &state.db,
        &state.internal_token,
        &state.cookie_key,
        settings.require_secret,
        &state.rate_limiter,
    );

    if !auth_ctx.authenticated {
        let status = if auth_ctx.auth_status == "RATE_LIMITED" {
            StatusCode::TOO_MANY_REQUESTS
        } else {
            StatusCode::UNAUTHORIZED
        };
        let msg = if auth_ctx.auth_status == "RATE_LIMITED" {
            "Terlalu banyak percobaan secret salah. Coba lagi dalam 1 menit."
        } else {
            "Akses ditolak: Secret ExaHome tidak valid atau belum diisi."
        };
        if let Some(log) = state.db.insert_log(NewAccessLog {
            client_ip,
            country,
            method: method.clone(),
            path: path.clone(),
            action: describe_action(&method, &path),
            auth_status: auth_ctx.auth_status.to_string(),
            secret_name: String::new(),
            status_code: status.as_u16(),
            latency_ms: t0.elapsed().as_millis() as u64,
            user_agent,
        }) {
            let _ = state.log_tx.send(log);
        }
        return (status, Json(json!({ "ok": false, "error": msg }))).into_response();
    }

    if !scope_allows(auth_ctx.scope, &method, &path) {
        if let Some(log) = state.db.insert_log(NewAccessLog {
            client_ip,
            country,
            method: method.clone(),
            path: path.clone(),
            action: describe_action(&method, &path),
            auth_status: "FORBIDDEN".to_string(),
            secret_name: auth_ctx.secret_name,
            status_code: StatusCode::FORBIDDEN.as_u16(),
            latency_ms: t0.elapsed().as_millis() as u64,
            user_agent,
        }) {
            let _ = state.log_tx.send(log);
        }
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "error": "Scope secret kamu tidak punya izin untuk aksi ini." })),
        )
            .into_response();
    }

    let resp = next.run(req).await;
    if !is_sse && !(method == "GET" && path == "/api/v1/logs") {
        let status_code = resp.status().as_u16();
        if let Some(log) = state.db.insert_log(NewAccessLog {
            client_ip,
            country,
            method: method.clone(),
            path: path.clone(),
            action: describe_action(&method, &path),
            auth_status: auth_ctx.auth_status.to_string(),
            secret_name: auth_ctx.secret_name,
            status_code,
            latency_ms: t0.elapsed().as_millis() as u64,
            user_agent,
        }) {
            let _ = state.log_tx.send(log);
        }
    }
    resp
}

pub fn build_router(state: AppState) -> Router {
    let api = Router::new()
        // Public
        .route("/health", get(api_health))
        .route("/openapi.json", get(api_openapi))
        .route("/auth/status", get(api_auth_status))
        .route("/auth/setup", post(api_auth_setup))
        .route("/auth/login", post(api_auth_login))
        .route("/auth/logout", post(api_auth_logout))
        .route("/auth/verify-pin", post(api_verify_pin))
        .route("/security/pin", put(api_update_pin))
        // State, realtime events & scan
        .route("/state", get(api_state))
        .route("/events", get(api_events_stream))
        .route("/scan", post(api_scan))
        .route("/ir/inspect", post(api_inspect_ir))
        .route("/ir/compare", post(api_compare_ir))
        .route("/export", get(api_export))
        .route("/import", post(api_import))
        // Devices
        .route("/devices", post(api_create_device))
        .route(
            "/devices/{id}",
            put(api_update_device).delete(api_delete_device),
        )
        .route("/devices/{id}/test", post(api_test_device))
        .route("/devices/{id}/dp", post(api_send_dp))
        .route("/devices/{id}/learn", post(api_learn_ir))
        .route("/devices/{id}/send-ir", post(api_send_ir))
        .route("/devices/{id}/learn-rf", post(api_learn_rf))
        .route("/devices/{id}/send-rf", post(api_send_rf))
        .route("/cloud/fetch-keys", post(api_cloud_fetch_keys))
        // Remotes
        .route("/remotes", post(api_create_remote))
        .route(
            "/remotes/{id}",
            put(api_update_remote).delete(api_delete_remote),
        )
        .route("/remotes/{id}/state", put(api_sync_remote_state))
        .route("/remotes/{id}/state-codes", put(api_set_remote_state_code))
        .route(
            "/remotes/{id}/state-codes/{state_key}/{value_key}",
            delete(api_delete_remote_state_code),
        )
        .route("/remotes/{id}/layout", put(api_update_remote_layout))
        .route("/remotes/{id}/ac", post(api_ac_midea))
        .route("/remotes/{id}/ac-midea", post(api_ac_midea))
        .route("/remotes/{id}/buttons", post(api_create_button))
        .route(
            "/remotes/{id}/buttons/{btn_id}",
            put(api_update_button).delete(api_delete_button),
        )
        .route(
            "/remotes/{id}/buttons/{btn_id}/press",
            post(api_press_button),
        )
        // Security, settings, logs
        .route(
            "/server/settings",
            get(api_get_settings).put(api_update_settings),
        )
        .route("/secrets", get(api_list_secrets).post(api_create_secret))
        .route("/secrets/{id}", delete(api_revoke_secret))
        .route("/logs", get(api_list_logs).delete(api_clear_logs))
        .route("/logs/stream", get(api_logs_stream))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            auth_and_audit_middleware,
        ));

    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::mirror_request())
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::COOKIE,
            HeaderName::from_static("x-exahome-internal"),
            HeaderName::from_static("x-exahome-secret"),
        ])
        .allow_credentials(true);

    Router::new()
        .nest("/api/v1", api)
        .route("/docs", get(api_docs_ui))
        .fallback(serve_spa)
        .layer(cors)
        .with_state(state)
}

async fn api_openapi() -> impl IntoResponse {
    Json(openapi::openapi_spec())
}

async fn api_docs_ui() -> impl IntoResponse {
    (
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        openapi::scalar_docs_html(),
    )
}

async fn api_health(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({
        "ok": true,
        "service": "ExaHome",
        "version": env!("CARGO_PKG_VERSION"),
        "port": *state.active_port.lock().expect("port lock"),
    }))
}

async fn api_auth_status(State(state): State<AppState>, req: Request) -> impl IntoResponse {
    let settings = state.db.get_settings();
    let peer = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|ci| ci.0);
    let (client_ip, _) = extract_client_ip(req.headers(), peer, settings.trust_proxy_headers);
    let ctx = verify_request(
        req.headers(),
        &client_ip,
        &state.db,
        &state.internal_token,
        &state.cookie_key,
        settings.require_secret,
        &RateLimiter::default(),
    );
    Json(json!({
        "authenticated": ctx.authenticated,
        "auth_status": ctx.auth_status,
        "secret_name": ctx.secret_name,
        "scope": ctx.scope,
        "require_secret": settings.require_secret,
        "needs_setup": state.db.needs_setup(),
        "has_pin": state.db.has_pin(),
        "desktop_lock_enabled": state.db.desktop_lock_enabled(),
    }))
}

fn is_direct_local_request(
    headers: &axum::http::HeaderMap,
    peer: SocketAddr,
    internal_token: &str,
) -> bool {
    if !internal_token.is_empty() {
        if let Some(tok) = headers.get("x-exahome-internal").and_then(|v| v.to_str().ok()) {
            if crate::auth::constant_time_eq(tok.trim().as_bytes(), internal_token.as_bytes()) {
                return true;
            }
        }
    }
    let has_proxy = headers.contains_key("cf-connecting-ip") || headers.contains_key("x-forwarded-for");
    peer.ip().is_loopback() && !has_proxy
}

#[derive(Deserialize)]
struct SetupBody {
    pin: Option<String>,
    desktop_lock_enabled: Option<bool>,
    create_secret_name: Option<String>,
    #[serde(default)]
    skip: bool,
}

async fn api_auth_setup(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
    Json(body): Json<SetupBody>,
) -> Response {
    if !state.db.needs_setup() {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "error": "Setup awal sudah selesai." })),
        )
            .into_response();
    }

    let has_valid_header = crate::auth::extract_header_secret(&headers)
        .and_then(|raw| state.db.verify_raw_secret(&raw))
        .is_some();

    if !is_direct_local_request(&headers, peer, &state.internal_token) && !has_valid_header {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "error": "Setup awal hanya boleh dilakukan dari akses lokal (127.0.0.1) atau aplikasi desktop." })),
        )
            .into_response();
    }

    if !body.skip {
        if let Some(ref pin) = body.pin {
            if !pin.trim().is_empty() {
                if let Err(e) = state.db.set_pin(Some(pin), body.desktop_lock_enabled, false) {
                    return (StatusCode::BAD_REQUEST, Json(json!({ "ok": false, "error": e }))).into_response();
                }
            }
        }
    }

    let mut plain_secret: Option<String> = None;
    if let Some(ref sec_name) = body.create_secret_name {
        if !sec_name.trim().is_empty() {
            if let Ok((_, raw)) = state.db.create_secret(sec_name.trim(), "control") {
                plain_secret = Some(raw);
            }
        }
    }

    state.db.mark_setup_completed();

    let cookie_subject = if state.db.has_pin() {
        "__pin__".to_string()
    } else {
        state
            .db
            .list_secrets()
            .into_iter()
            .find(|s| s.revoked_at.is_none())
            .map(|s| s.id)
            .unwrap_or_default()
    };

    let mut resp = Json(json!({
        "ok": true,
        "has_pin": state.db.has_pin(),
        "desktop_lock_enabled": state.db.desktop_lock_enabled(),
        "plain_secret": plain_secret,
    }))
    .into_response();

    if !cookie_subject.is_empty() {
        let val = make_session_cookie_value(&state.cookie_key, &cookie_subject);
        let cookie = format!("{SESSION_COOKIE_NAME}={val}; Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000");
        if let Ok(hv) = HeaderValue::from_str(&cookie) {
            resp.headers_mut().insert(header::SET_COOKIE, hv);
        }
    }
    resp
}

#[derive(Deserialize)]
struct PinVerifyBody {
    pin: String,
}

async fn api_verify_pin(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
    Json(body): Json<PinVerifyBody>,
) -> Response {
    if !is_direct_local_request(&headers, peer, &state.internal_token) {
        return (
            StatusCode::FORBIDDEN,
            Json(json!({ "ok": false, "error": "Verifikasi PIN desktop hanya diizinkan dari akses lokal." })),
        )
            .into_response();
    }
    let settings = state.db.get_settings();
    let (client_ip, _) = extract_client_ip(&headers, Some(peer), settings.trust_proxy_headers);
    if state.rate_limiter.is_limited(&client_ip) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "ok": false, "error": "Terlalu banyak percobaan PIN salah. Tunggu 1 menit." })),
        )
            .into_response();
    }
    if state.db.verify_pin(&body.pin) {
        state.rate_limiter.reset(&client_ip);
        (StatusCode::OK, Json(json!({ "ok": true }))).into_response()
    } else {
        state.rate_limiter.record_failure(&client_ip);
        (
            StatusCode::UNAUTHORIZED,
            Json(json!({ "ok": false, "error": "PIN salah." })),
        )
            .into_response()
    }
}

#[derive(Deserialize)]
struct PinUpdateBody {
    pin: Option<String>,
    desktop_lock_enabled: Option<bool>,
    #[serde(default)]
    clear: bool,
}

async fn api_update_pin(
    State(state): State<AppState>,
    Json(body): Json<PinUpdateBody>,
) -> impl IntoResponse {
    match state
        .db
        .set_pin(body.pin.as_deref(), body.desktop_lock_enabled, body.clear)
    {
        Ok(()) => (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "has_pin": state.db.has_pin(),
                "desktop_lock_enabled": state.db.desktop_lock_enabled(),
            })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

#[derive(Deserialize)]
struct LoginBody {
    #[serde(default)]
    secret: String,
    #[serde(default)]
    pin: String,
}

async fn api_auth_login(
    State(state): State<AppState>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: axum::http::HeaderMap,
    Json(body): Json<LoginBody>,
) -> Response {
    let settings = state.db.get_settings();
    let (client_ip, _) = extract_client_ip(&headers, Some(peer), settings.trust_proxy_headers);
    if state.rate_limiter.is_login_limited(&client_ip) || state.rate_limiter.is_limited(&client_ip) {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(json!({ "ok": false, "error": "Terlalu banyak percobaan login gagal (maks 5x). Tunggu 5 menit sebelum mencoba lagi." })),
        )
            .into_response();
    }
    let credential = if !body.secret.trim().is_empty() {
        body.secret.trim()
    } else {
        body.pin.trim()
    };

    if let Some(sec) = state.db.verify_raw_secret(credential) {
        state.rate_limiter.reset(&client_ip);
        state.rate_limiter.reset_login(&client_ip);
        let val = make_session_cookie_value(&state.cookie_key, &sec.id);
        let cookie = format!("{SESSION_COOKIE_NAME}={val}; Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000");
        let mut resp = Json(json!({
            "ok": true,
            "secret_name": sec.name,
            "scope": sec.scope,
        }))
        .into_response();
        if let Ok(hv) = HeaderValue::from_str(&cookie) {
            resp.headers_mut().insert(header::SET_COOKIE, hv);
        }
        return resp;
    }

    if state.db.verify_pin(credential) {
        state.rate_limiter.reset(&client_ip);
        state.rate_limiter.reset_login(&client_ip);
        let val = make_session_cookie_value(&state.cookie_key, "__pin__");
        let cookie = format!("{SESSION_COOKIE_NAME}={val}; Path=/; HttpOnly; SameSite=Lax; Max-Age=2592000");
        let mut resp = Json(json!({
            "ok": true,
            "secret_name": "Master PIN",
            "scope": "admin",
        }))
        .into_response();
        if let Ok(hv) = HeaderValue::from_str(&cookie) {
            resp.headers_mut().insert(header::SET_COOKIE, hv);
        }
        return resp;
    }

    state.rate_limiter.record_failure(&client_ip);
    state.rate_limiter.record_login_failure(&client_ip);
    (
        StatusCode::UNAUTHORIZED,
        Json(json!({ "ok": false, "error": "Secret atau PIN tidak valid." })),
    )
        .into_response()
}

async fn api_auth_logout() -> Response {
    let cookie = format!("{SESSION_COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0");
    let mut resp = Json(json!({ "ok": true })).into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    resp
}

async fn api_state(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.build_state_payload())
}

async fn api_events_stream(State(state): State<AppState>) -> Response {
    let rx = state.state_tx.subscribe();
    let initial = StateEvent {
        event: "snapshot".to_string(),
        remote_id: None,
        ts: chrono::Utc::now().to_rfc3339(),
        state: state.build_state_payload(),
    };
    let initial_data = serde_json::to_string(&initial).unwrap_or_default();
    let init_stream =
        tokio_stream::once(Ok::<Event, Infallible>(Event::default().data(initial_data)));
    let live_stream = BroadcastStream::new(rx).filter_map(|item| match item {
        Ok(ev) => {
            let data = serde_json::to_string(&ev).unwrap_or_default();
            Some(Ok(Event::default().data(data)))
        }
        Err(_) => None,
    });
    let combined = init_stream.chain(live_stream);
    let mut resp = Sse::new(combined)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)).text("keep-alive"))
        .into_response();
    resp.headers_mut().insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-transform"),
    );
    resp.headers_mut().insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    resp
}

async fn api_scan(State(state): State<AppState>, body: Option<Json<Value>>) -> impl IntoResponse {
    let timeout = body
        .and_then(|Json(v)| v.get("timeout").and_then(Value::as_f64))
        .unwrap_or(6.0);
    let scan_res = lan::scan_lan(timeout).await;
    let devices = state
        .store
        .merge_scanned_devices(&scan_res.devices)
        .unwrap_or_default();
    state.broadcast_state("devices_changed", None);
    let serialized: Vec<Value> = devices.iter().map(|d| d.to_api_json()).collect();
    Json(json!({ "scan": scan_res, "devices": serialized }))
}

async fn api_create_device(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    match state.store.upsert_device(&body) {
        Ok(dev) => {
            state.broadcast_state("devices_changed", None);
            (
                StatusCode::CREATED,
                Json(json!({ "ok": true, "device": dev.to_api_json() })),
            )
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_update_device(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(mut body): Json<Value>,
) -> impl IntoResponse {
    if let Some(m) = body.as_object_mut() {
        m.insert("id".to_string(), Value::String(id));
    }
    match state.store.upsert_device(&body) {
        Ok(dev) => {
            state.broadcast_state("devices_changed", None);
            (
                StatusCode::OK,
                Json(json!({ "ok": true, "device": dev.to_api_json() })),
            )
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_delete_device(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    match state.store.delete_device(&id) {
        Ok(true) => {
            state.broadcast_state("devices_changed", None);
            (StatusCode::OK, Json(json!({ "ok": true })))
        }
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Perangkat tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

fn maybe_save_ct(state: &AppState, dev_id: &str, current_ct: u8, res: &Value) {
    let ct = res
        .get("control_type")
        .or_else(|| res.get("detected_control_type"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as u8;
    if (ct == 1 || ct == 2) && ct != current_ct {
        let _ = state
            .store
            .upsert_device(&json!({ "id": dev_id, "control_type": ct }));
    }
}

async fn api_test_device(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    let Some(dev) = state.store.get_device(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Perangkat tidak ditemukan." })),
        );
    };
    let res = ir_rf::test_device(&dev).await;
    let ok = res.get("ok").and_then(Value::as_bool) == Some(true);
    if ok {
        maybe_save_ct(&state, &dev.id, dev.control_type, &res);
    }
    (if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST }, Json(res))
}

async fn api_send_dp(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let Some(dev) = state.store.get_device(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Perangkat tidak ditemukan." })),
        );
    };
    let dp_id = body
        .get("dp_id")
        .map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string()))
        .unwrap_or_default();
    let val = body.get("value").cloned().unwrap_or(Value::Null);
    let res = ir_rf::send_dp(&dev, &dp_id, &val).await;
    let ok = res.get("ok").and_then(Value::as_bool) == Some(true);
    (if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST }, Json(res))
}

async fn api_learn_ir(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    body: Option<Json<Value>>,
) -> impl IntoResponse {
    let Some(dev) = state.store.get_device(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Perangkat tidak ditemukan." })),
        );
    };
    let v = body.map(|Json(b)| b).unwrap_or_else(|| json!({}));
    let timeout = v.get("timeout").and_then(Value::as_u64).unwrap_or(15);
    let ct = v
        .get("control_type")
        .and_then(Value::as_u64)
        .filter(|&c| c == 1 || c == 2)
        .map(|c| c as u8);
    let mut res = ir_rf::learn_ir(&dev, timeout, ct).await;
    let ok = res.get("ok").and_then(Value::as_bool) == Some(true);
    if ok {
        if let Some(code) = res.get("code").and_then(Value::as_str).map(str::to_string) {
            if let Some(info) = ac_protocol::inspect_ir_code(&code) {
                if let Some(det) = info.detected_protocol.clone() {
                    if let Some(obj) = res.as_object_mut() {
                        obj.insert(
                            "detected_protocol".to_string(),
                            serde_json::to_value(det).unwrap_or(Value::Null),
                        );
                    }
                }
                if let Some(obj) = res.as_object_mut() {
                    obj.insert(
                        "ir_info".to_string(),
                        serde_json::to_value(info).unwrap_or(Value::Null),
                    );
                }
            }
        }
    }
    maybe_save_ct(&state, &dev.id, dev.control_type, &res);
    (if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST }, Json(res))
}

#[derive(Deserialize)]
struct InspectIrBody {
    code: String,
}

async fn api_inspect_ir(Json(body): Json<InspectIrBody>) -> impl IntoResponse {
    match ac_protocol::inspect_ir_code(&body.code) {
        Some(info) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "info": info })),
        ),
        None => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Kode IR Base64 tidak valid." })),
        ),
    }
}

#[derive(Deserialize)]
struct CompareIrBody {
    code_a: String,
    code_b: String,
}

async fn api_compare_ir(Json(body): Json<CompareIrBody>) -> impl IntoResponse {
    match ac_protocol::compare_ir_codes(&body.code_a, &body.code_b) {
        Ok(cmp) => (
            StatusCode::OK,
            Json(json!({ "ok": true, "comparison": cmp })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_send_ir(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let Some(dev) = state.store.get_device(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Perangkat tidak ditemukan." })),
        );
    };
    let code = body.get("code").and_then(Value::as_str).unwrap_or("");
    let repeat = body.get("repeat").and_then(Value::as_u64).unwrap_or(1) as u32;
    let delay_ms = body.get("delay_ms").and_then(Value::as_u64).unwrap_or(150);
    let ct = body
        .get("control_type")
        .and_then(Value::as_u64)
        .filter(|&c| c == 1 || c == 2)
        .map(|c| c as u8);
    let res = ir_rf::send_ir(&dev, code, repeat, delay_ms, ct).await;
    let ok = res.get("ok").and_then(Value::as_bool) == Some(true);
    if ok {
        maybe_save_ct(&state, &dev.id, dev.control_type, &res);
    }
    (if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST }, Json(res))
}

async fn api_learn_rf(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    body: Option<Json<Value>>,
) -> impl IntoResponse {
    let Some(dev) = state.store.get_device(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Perangkat tidak ditemukan." })),
        );
    };
    let v = body.map(|Json(b)| b).unwrap_or_else(|| json!({}));
    let timeout = v.get("timeout").and_then(Value::as_u64).unwrap_or(15);
    let freq = v.get("freq").and_then(Value::as_str).unwrap_or("0");
    let short = v.get("short").and_then(Value::as_bool).unwrap_or(false);
    let ct = v
        .get("control_type")
        .and_then(Value::as_u64)
        .filter(|&c| c == 1 || c == 2)
        .map(|c| c as u8);
    let res = ir_rf::learn_rf(&dev, timeout, freq, short, ct).await;
    let ok = res.get("ok").and_then(Value::as_bool) == Some(true);
    maybe_save_ct(&state, &dev.id, dev.control_type, &res);
    (if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST }, Json(res))
}

async fn api_send_rf(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let Some(dev) = state.store.get_device(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Perangkat tidak ditemukan." })),
        );
    };
    let code = body.get("code").and_then(Value::as_str).unwrap_or("");
    let times = body.get("times").and_then(Value::as_u64).unwrap_or(6) as u32;
    let ct = body
        .get("control_type")
        .and_then(Value::as_u64)
        .filter(|&c| c == 1 || c == 2)
        .map(|c| c as u8);
    let res = ir_rf::send_rf(&dev, code, times, ct).await;
    let ok = res.get("ok").and_then(Value::as_bool) == Some(true);
    if ok {
        maybe_save_ct(&state, &dev.id, dev.control_type, &res);
    }
    (if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST }, Json(res))
}

async fn api_cloud_fetch_keys(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let region = body.get("region").and_then(Value::as_str).unwrap_or("sg");
    let key = body.get("api_key").and_then(Value::as_str).unwrap_or("");
    let secret = body.get("api_secret").and_then(Value::as_str).unwrap_or("");
    let res = cloud::fetch_cloud_devices(region, key, secret).await;
    if res.get("ok").and_then(Value::as_bool) != Some(true) {
        return (StatusCode::BAD_REQUEST, Json(res));
    }
    let cloud_devs: Vec<cloud::CloudDevice> = res
        .get("devices")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .unwrap_or_default();
    let count = cloud_devs.len();
    let merged = state
        .store
        .merge_cloud_devices(&cloud_devs)
        .unwrap_or_default();
    state.broadcast_state("devices_changed", None);
    let serialized: Vec<Value> = merged.iter().map(|d| d.to_api_json()).collect();
    (
        StatusCode::OK,
        Json(json!({ "ok": true, "fetched_count": count, "devices": serialized })),
    )
}

async fn api_create_remote(
    State(state): State<AppState>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    match state.store.create_remote(&body) {
        Ok(remote) => {
            state.broadcast_state("remotes_changed", Some(&remote.id));
            (
                StatusCode::CREATED,
                Json(json!({ "ok": true, "remote": remote })),
            )
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_update_remote(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    match state.store.update_remote(&id, &body) {
        Ok(Some(remote)) => {
            state.broadcast_state("remotes_changed", Some(&id));
            (StatusCode::OK, Json(json!({ "ok": true, "remote": remote })))
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_delete_remote(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    match state.store.delete_remote(&id) {
        Ok(true) => {
            state.broadcast_state("remotes_changed", Some(&id));
            (StatusCode::OK, Json(json!({ "ok": true })))
        }
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

#[derive(Deserialize)]
struct UpdateLayoutBody {
    layout: Option<Vec<String>>,
    button_order: Option<Vec<String>>,
}

async fn api_update_remote_layout(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<UpdateLayoutBody>,
) -> impl IntoResponse {
    match state
        .store
        .update_remote_layout(&id, body.layout, body.button_order)
    {
        Ok(Some(remote)) => {
            state.broadcast_state("remotes_changed", Some(&id));
            (StatusCode::OK, Json(json!({ "ok": true, "remote": remote })))
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_sync_remote_state(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    match state.store.sync_remote_state(&id, &body) {
        Ok(Some(st)) => {
            state.broadcast_state("remote_state", Some(&id));
            (StatusCode::OK, Json(json!({ "ok": true, "state": st })))
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

#[derive(Deserialize)]
struct SetStateCodeBody {
    state_key: String,
    value_key: String,
    code: String,
}

async fn api_set_remote_state_code(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<SetStateCodeBody>,
) -> impl IntoResponse {
    match state
        .store
        .set_remote_state_code(&id, &body.state_key, &body.value_key, &body.code)
    {
        Ok(Some(remote)) => {
            state.broadcast_state("remotes_changed", Some(&id));
            (StatusCode::OK, Json(json!({ "ok": true, "remote": remote })))
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_delete_remote_state_code(
    State(state): State<AppState>,
    AxumPath((id, state_key, value_key)): AxumPath<(String, String, String)>,
) -> impl IntoResponse {
    match state
        .store
        .delete_remote_state_code(&id, &state_key, &value_key)
    {
        Ok(Some(remote)) => {
            state.broadcast_state("remotes_changed", Some(&id));
            (StatusCode::OK, Json(json!({ "ok": true, "remote": remote })))
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_ac_midea(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    let Some(rem) = state.store.get_remote(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        );
    };
    let dev = state
        .store
        .get_device(&rem.device_id)
        .or_else(|| state.store.snapshot().devices.into_iter().next());
    let Some(dev) = dev else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Belum ada perangkat Tuya terdaftar." })),
        );
    };
    let power = body.get("power").and_then(Value::as_bool).unwrap_or(true);
    let temp = body.get("temp").and_then(Value::as_i64).unwrap_or(25) as i32;
    let mode = body.get("mode").and_then(Value::as_str).unwrap_or("cool");
    let fan = body.get("fan").and_then(Value::as_str).unwrap_or("auto");

    let proto = if ac_protocol::is_known_protocol(&rem.ac_protocol) {
        rem.ac_protocol.as_str()
    } else {
        "midea"
    };
    let code = match ac_protocol::encode_ac(proto, power, temp, mode, fan) {
        Ok(c) => c,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({ "ok": false, "error": e })),
            );
        }
    };
    let res = ir_rf::send_ir(&dev, &code, 1, 0, None).await;
    if res.get("ok").and_then(Value::as_bool) != Some(true) {
        return (StatusCode::BAD_REQUEST, Json(res));
    }
    maybe_save_ct(&state, &dev.id, dev.control_type, &res);
    let remote_state = state
        .store
        .record_ac_state(&id, power, temp, mode, fan)
        .ok()
        .flatten();
    state.broadcast_state("remote_state", Some(&id));
    (
        StatusCode::OK,
        Json(json!({
            "ok": true,
            "latency_ms": res.get("latency_ms"),
            "remote_state": remote_state,
            "ac": remote_state.as_ref().and_then(|s| s.ac.clone()),
            "protocol": proto,
        })),
    )
}

async fn api_create_button(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    match state.store.upsert_button(&id, &body, None) {
        Ok(Some(btn)) => {
            state.broadcast_state("remotes_changed", Some(&id));
            (
                StatusCode::CREATED,
                Json(json!({ "ok": true, "button": btn })),
            )
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_update_button(
    State(state): State<AppState>,
    AxumPath((id, btn_id)): AxumPath<(String, String)>,
    Json(body): Json<Value>,
) -> impl IntoResponse {
    match state.store.upsert_button(&id, &body, Some(&btn_id)) {
        Ok(Some(btn)) => {
            state.broadcast_state("remotes_changed", Some(&id));
            (StatusCode::OK, Json(json!({ "ok": true, "button": btn })))
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_delete_button(
    State(state): State<AppState>,
    AxumPath((id, btn_id)): AxumPath<(String, String)>,
) -> impl IntoResponse {
    match state.store.delete_button(&id, &btn_id) {
        Ok(true) => {
            state.broadcast_state("remotes_changed", Some(&id));
            (StatusCode::OK, Json(json!({ "ok": true })))
        }
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Tombol atau remote tidak ditemukan." })),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn execute_button(
    state: &AppState,
    rem: &Remote,
    btn: &Button,
    dev: &crate::store::Device,
    depth: u8,
) -> Value {
    if depth > 4 {
        return json!({ "ok": false, "error": "Macro loop terdeteksi." });
    }
    match btn.kind.as_str() {
        "ir" => {
            if btn.code.trim().is_empty() {
                return json!({
                    "ok": false,
                    "error": format!("Tombol '{}' belum direkam. Aktifkan 'Atur & Rekam' lalu klik 'Rekam IR'.", btn.label),
                });
            }
            let res = ir_rf::send_ir(dev, &btn.code, btn.repeat, 150, None).await;
            if res.get("ok").and_then(Value::as_bool) == Some(true) {
                maybe_save_ct(state, &dev.id, dev.control_type, &res);
            }
            res
        }
        "rf" => {
            if btn.code.trim().is_empty() {
                return json!({
                    "ok": false,
                    "error": format!("Tombol RF '{}' belum direkam. Aktifkan 'Atur & Rekam' lalu klik 'Rekam RF'.", btn.label),
                });
            }
            let res = ir_rf::send_rf(dev, &btn.code, btn.rf_times, None).await;
            if res.get("ok").and_then(Value::as_bool) == Some(true) {
                maybe_save_ct(state, &dev.id, dev.control_type, &res);
            }
            res
        }
        "dp" => ir_rf::send_dp(dev, &btn.dp_id, &Value::String(btn.dp_value.clone())).await,
        "macro" => {
            if btn.steps.is_empty() {
                return json!({ "ok": false, "error": "Macro kosong. Edit tombol untuk menambah urutan langkah." });
            }
            let t0 = Instant::now();
            let mut results = Vec::new();
            for (i, step) in btn.steps.iter().enumerate() {
                let Some(target) = rem.buttons.iter().find(|b| b.id == step.button_id) else {
                    continue;
                };
                let r = Box::pin(execute_button(state, rem, target, dev, depth + 1)).await;
                let ok = r.get("ok").and_then(Value::as_bool) == Some(true);
                results.push(json!({ "button": target.label, "ok": ok }));
                if !ok {
                    return json!({
                        "ok": false,
                        "error": format!("Langkah '{}' gagal: {}", target.label, r.get("error").and_then(Value::as_str).unwrap_or("error")),
                        "steps": results,
                    });
                }
                if i + 1 < btn.steps.len() && step.delay_ms > 0 {
                    tokio::time::sleep(Duration::from_millis(step.delay_ms.min(5000))).await;
                }
            }
            json!({ "ok": true, "steps": results, "latency_ms": t0.elapsed().as_millis() as u64 })
        }
        other => json!({ "ok": false, "error": format!("Tipe tombol tidak dikenal: {other}") }),
    }
}

async fn api_press_button(
    State(state): State<AppState>,
    AxumPath((id, btn_id)): AxumPath<(String, String)>,
) -> impl IntoResponse {
    let Some(rem) = state.store.get_remote(&id) else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Remote tidak ditemukan." })),
        );
    };
    let Some(btn) = rem.buttons.iter().find(|b| b.id == btn_id).cloned() else {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Tombol tidak ditemukan." })),
        );
    };
    if let Err((label, expected, current)) = crate::store::evaluate_button_condition(&rem, &btn) {
        return (
            StatusCode::CONFLICT,
            Json(json!({
                "ok": false,
                "blocked": true,
                "error": format!(
                    "Tombol '{}' dinonaktifkan: syarat {} = {} belum terpenuhi (saat ini: {}).",
                    btn.label, label, expected, current
                ),
            })),
        );
    }
    let dev = state
        .store
        .get_device(&rem.device_id)
        .or_else(|| state.store.snapshot().devices.into_iter().next());
    let Some(dev) = dev else {
        return (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": "Belum ada perangkat Tuya terdaftar." })),
        );
    };
    let sig_mode = crate::store::effective_signal_mode(&rem, &btn);
    if sig_mode == "protocol" {
        let (next_power, next_ac) = crate::store::compute_next_ac_for_button(&rem, &btn);
        let code = match ac_protocol::encode_ac(
            &rem.ac_protocol,
            next_power,
            next_ac.temp,
            &next_ac.mode,
            &next_ac.fan,
        ) {
            Ok(c) => c,
            Err(e) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(json!({ "ok": false, "error": e })),
                );
            }
        };
        let res = ir_rf::send_ir(&dev, &code, 1, 0, None).await;
        if res.get("ok").and_then(Value::as_bool) != Some(true) {
            return (StatusCode::BAD_REQUEST, Json(res));
        }
        maybe_save_ct(&state, &dev.id, dev.control_type, &res);
        let remote_state = state
            .store
            .record_ac_state_with_button(
                &id,
                next_power,
                next_ac.temp,
                &next_ac.mode,
                &next_ac.fan,
                Some(&btn_id),
            )
            .ok()
            .flatten();
        state.broadcast_state("remote_state", Some(&id));
        let preview = ac_protocol::inspect_ir_code(&code).map(|i| i.preview);
        return (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "latency_ms": res.get("latency_ms"),
                "remote_state": remote_state,
                "ac": remote_state.as_ref().and_then(|s| s.ac.clone()),
                "signal_mode": "protocol",
                "protocol": rem.ac_protocol,
                "frame_preview": preview,
            })),
        );
    }

    if sig_mode == "per_state" {
        let state_key = if crate::store::is_power_button(&btn) {
            "power".to_string()
        } else {
            btn.state_key.trim().to_ascii_lowercase()
        };
        let target = match crate::store::compute_next_per_state_target(&rem, &btn) {
            Ok(t) => t,
            Err(msg) => {
                return (
                    StatusCode::CONFLICT,
                    Json(json!({ "ok": false, "blocked": true, "error": msg })),
                );
            }
        };
        let Some(code) = crate::store::lookup_state_code(&rem, &state_key, &target) else {
            let label = crate::store::resolve_state_label(&rem, &state_key);
            return (
                StatusCode::BAD_REQUEST,
                Json(json!({
                    "ok": false,
                    "error": format!(
                        "Kode untuk {label} = {target} belum direkam. Buka Atur & Rekam untuk merekam slot ini."
                    ),
                })),
            );
        };
        let res = if btn.kind == "rf" {
            ir_rf::send_rf(&dev, code, btn.rf_times, None).await
        } else {
            ir_rf::send_ir(&dev, code, btn.repeat, 150, None).await
        };
        if res.get("ok").and_then(Value::as_bool) != Some(true) {
            return (StatusCode::BAD_REQUEST, Json(res));
        }
        maybe_save_ct(&state, &dev.id, dev.control_type, &res);
        let remote_state = state
            .store
            .record_remote_press_with_value(&id, &btn_id, Some(&target))
            .ok()
            .flatten();
        state.broadcast_state("remote_state", Some(&id));
        let preview = if btn.kind == "ir" {
            ac_protocol::inspect_ir_code(code).map(|i| i.preview)
        } else {
            None
        };
        return (
            StatusCode::OK,
            Json(json!({
                "ok": true,
                "latency_ms": res.get("latency_ms"),
                "remote_state": remote_state,
                "signal_mode": "per_state",
                "target_value": target,
                "frame_preview": preview,
            })),
        );
    }
    let mut res = execute_button(&state, &rem, &btn, &dev, 0).await;
    let ok = res.get("ok").and_then(Value::as_bool) == Some(true);
    if ok {
        let st = state.store.record_remote_press(&id, &btn_id).ok().flatten();
        state.broadcast_state("remote_state", Some(&id));
        if let Some(m) = res.as_object_mut() {
            m.insert(
                "remote_state".to_string(),
                serde_json::to_value(st).unwrap_or(Value::Null),
            );
            m.insert("signal_mode".to_string(), Value::String("pure".to_string()));
            if btn.kind == "ir" {
                if let Some(info) = ac_protocol::inspect_ir_code(&btn.code) {
                    m.insert("frame_preview".to_string(), Value::String(info.preview));
                }
            }
        }
    }
    (if ok { StatusCode::OK } else { StatusCode::BAD_REQUEST }, Json(res))
}

async fn api_export(State(state): State<AppState>) -> impl IntoResponse {
    Json(state.store.export_remotes())
}

async fn api_import(State(state): State<AppState>, Json(body): Json<Value>) -> impl IntoResponse {
    let replace = body.get("replace").and_then(Value::as_bool).unwrap_or(false);
    match state.store.import_remotes(&body, replace) {
        Ok(remotes) => {
            state.broadcast_state("remotes_changed", None);
            (StatusCode::OK, Json(json!({ "ok": true, "remotes": remotes })))
        }
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_get_settings(State(state): State<AppState>) -> impl IntoResponse {
    let settings = state.db.get_settings();
    let active_port = *state.active_port.lock().expect("port lock");
    let active_host = state.active_host.lock().expect("host lock").clone();
    let lan_ip = lan::get_lan_ip();
    Json(json!({
        "ok": true,
        "settings": settings,
        "active_port": active_port,
        "active_host": active_host,
        "lan_url": format!("http://{lan_ip}:{active_port}"),
        "local_url": format!("http://127.0.0.1:{active_port}"),
        "data_dir": state.store.path().parent().map(|p| p.display().to_string()).unwrap_or_default(),
    }))
}

async fn api_update_settings(
    State(state): State<AppState>,
    Json(body): Json<ServerSettings>,
) -> impl IntoResponse {
    match state.db.save_settings(&body) {
        Ok(saved) => (StatusCode::OK, Json(json!({ "ok": true, "settings": saved }))),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_list_secrets(State(state): State<AppState>) -> impl IntoResponse {
    Json(json!({ "ok": true, "secrets": state.db.list_secrets() }))
}

#[derive(Deserialize)]
struct CreateSecretBody {
    name: String,
    #[serde(default = "default_scope")]
    scope: String,
}

fn default_scope() -> String {
    "control".to_string()
}

async fn api_create_secret(
    State(state): State<AppState>,
    Json(body): Json<CreateSecretBody>,
) -> impl IntoResponse {
    match state.db.create_secret(&body.name, &body.scope) {
        Ok((meta, raw_secret)) => (
            StatusCode::CREATED,
            Json(json!({
                "ok": true,
                "secret": meta,
                "plain_secret": raw_secret,
            })),
        ),
        Err(e) => (
            StatusCode::BAD_REQUEST,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_revoke_secret(
    State(state): State<AppState>,
    AxumPath(id): AxumPath<String>,
) -> impl IntoResponse {
    match state.db.revoke_secret(&id) {
        Ok(true) => (StatusCode::OK, Json(json!({ "ok": true }))),
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Secret tidak ditemukan atau sudah dicabut." })),
        ),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

#[derive(Deserialize)]
struct LogsQuery {
    #[serde(default = "default_limit")]
    limit: usize,
    status: Option<String>,
    search: Option<String>,
}

fn default_limit() -> usize {
    120
}

async fn api_list_logs(
    State(state): State<AppState>,
    Query(q): Query<LogsQuery>,
) -> impl IntoResponse {
    let (logs, stats) = state
        .db
        .query_logs(q.limit, q.status.as_deref(), q.search.as_deref());
    Json(json!({ "ok": true, "logs": logs, "stats": stats }))
}

async fn api_clear_logs(State(state): State<AppState>) -> impl IntoResponse {
    match state.db.clear_logs() {
        Ok(()) => (StatusCode::OK, Json(json!({ "ok": true }))),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "ok": false, "error": e })),
        ),
    }
}

async fn api_logs_stream(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.log_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|item| match item {
        Ok(log) => {
            let data = serde_json::to_string(&log).unwrap_or_default();
            Some(Ok(Event::default().data(data)))
        }
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

fn build_static_response(rel: &str, bytes: Vec<u8>) -> Response {
    if rel == "manifest.webmanifest" {
        return (
            [
                (
                    header::CONTENT_TYPE,
                    "application/manifest+json; charset=utf-8".to_string(),
                ),
                (header::CACHE_CONTROL, "no-cache".to_string()),
            ],
            bytes,
        )
            .into_response();
    }

    if rel == "sw.js" {
        return (
            [
                (
                    header::CONTENT_TYPE,
                    "application/javascript; charset=utf-8".to_string(),
                ),
                (
                    header::CACHE_CONTROL,
                    "no-cache, no-store, must-revalidate".to_string(),
                ),
                (
                    HeaderName::from_static("service-worker-allowed"),
                    "/".to_string(),
                ),
            ],
            bytes,
        )
            .into_response();
    }

    if rel == "index.html" {
        return (
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
                (header::CACHE_CONTROL, "no-cache".to_string()),
            ],
            bytes,
        )
            .into_response();
    }

    let mime = mime_guess::from_path(rel).first_or_octet_stream();
    let cache_control = if rel.starts_with("assets/") {
        "public, max-age=31536000, immutable"
    } else {
        "public, max-age=86400"
    };

    (
        [
            (header::CONTENT_TYPE, mime.as_ref().to_string()),
            (header::CACHE_CONTROL, cache_control.to_string()),
        ],
        bytes,
    )
        .into_response()
}

async fn serve_spa(State(state): State<AppState>, req: Request) -> Response {
    let raw_path = req.uri().path().trim_start_matches('/');
    let rel = if raw_path.is_empty() {
        "index.html"
    } else {
        raw_path
    };

    // Never serve SPA for unknown /api paths
    if raw_path.starts_with("api/") {
        return (
            StatusCode::NOT_FOUND,
            Json(json!({ "ok": false, "error": "Endpoint tidak ditemukan." })),
        )
            .into_response();
    }

    // 1. Try disk static_dir first
    if let Some(ref dir) = state.static_dir {
        let candidate = dir.join(rel);
        if candidate.is_file() {
            if let Ok(bytes) = std::fs::read(&candidate) {
                return build_static_response(rel, bytes);
            }
        }
        let fallback = dir.join("index.html");
        if fallback.is_file() {
            if let Ok(bytes) = std::fs::read(&fallback) {
                return build_static_response("index.html", bytes);
            }
        }
    }

    // 2. Fallback to embedded frontend/dist (for single-binary Linux/macOS/Windows server)
    #[cfg(feature = "embed-ui")]
    {
        if let Some(file) = EmbeddedUi::get(rel) {
            return build_static_response(rel, file.data.into_owned());
        }
        if let Some(index) = EmbeddedUi::get("index.html") {
            return build_static_response("index.html", index.data.into_owned());
        }
    }

    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/plain; charset=utf-8")],
        "ExaHome v2 API aktif. Jalankan build frontend untuk menampilkan UI web.",
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use http::Request as HttpRequest;
    use tempfile::TempDir;
    use tower::ServiceExt;

    #[tokio::test]
    async fn auth_middleware_logs_401_cf_ip_and_200_bearer() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db, initial_secret) = Db::open(dir.path()).unwrap();
        let raw_secret = initial_secret.expect("initial admin secret");

        let state = AppState::new(store, db.clone(), "internal_tok_test".to_string(), None);
        let router = build_router(state);

        // 1. Unauthenticated request with Cloudflare header -> 401 & logged
        let mut req1 = HttpRequest::builder()
            .uri("/api/v1/state")
            .header("cf-connecting-ip", "203.0.113.42")
            .header("cf-ipcountry", "ID")
            .body(Body::empty())
            .unwrap();
        req1.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 44444))));
        let resp1 = router.clone().oneshot(req1).await.unwrap();
        assert_eq!(resp1.status(), StatusCode::UNAUTHORIZED);

        // 2. Authenticated with Bearer secret -> 200 & logged
        let mut req2 = HttpRequest::builder()
            .uri("/api/v1/state")
            .header("authorization", format!("Bearer {raw_secret}"))
            .header("cf-connecting-ip", "198.51.100.7")
            .body(Body::empty())
            .unwrap();
        req2.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 44445))));
        let resp2 = router.clone().oneshot(req2).await.unwrap();
        assert_eq!(resp2.status(), StatusCode::OK);

        // 3. Verify SQLite access_logs captured both with real IPs
        let (logs, stats) = db.query_logs(20, None, None);
        assert_eq!(stats.total, 2);
        assert_eq!(stats.ok_count, 1);
        assert_eq!(stats.denied_count, 1);
        assert!(logs.iter().any(|l| l.client_ip == "203.0.113.42"
            && l.country == "ID"
            && l.auth_status == "UNAUTHORIZED"));
        assert!(logs.iter().any(|l| l.client_ip == "198.51.100.7"
            && l.auth_status == "OK"
            && l.secret_name == "Default Admin Secret"));
    }

    #[tokio::test]
    async fn rate_limiter_and_revoke_work() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db, _) = Db::open(dir.path()).unwrap();
        let (meta, raw_ctrl) = db.create_secret("HP Test", "control").unwrap();

        let state = AppState::new(store, db.clone(), "int_tok".to_string(), None);
        let router = build_router(state);

        // Revoke secret -> 401
        assert!(db.revoke_secret(&meta.id).unwrap());
        let mut req = HttpRequest::builder()
            .uri("/api/v1/state")
            .header("x-exahome-secret", &raw_ctrl)
            .header("cf-connecting-ip", "192.0.2.50")
            .body(Body::empty())
            .unwrap();
        req.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1234))));
        assert_eq!(
            router.clone().oneshot(req).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );

        // Spam bad secrets -> eventually 429
        let mut got_429 = false;
        for _ in 0..12 {
            let mut r = HttpRequest::builder()
                .uri("/api/v1/state")
                .header("x-exahome-secret", "wrong")
                .header("cf-connecting-ip", "192.0.2.99")
                .body(Body::empty())
                .unwrap();
            r.extensions_mut()
                .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 1234))));
            if router.clone().oneshot(r).await.unwrap().status() == StatusCode::TOO_MANY_REQUESTS {
                got_429 = true;
                break;
            }
        }
        assert!(got_429);
    }

    #[tokio::test]
    async fn openapi_and_docs_are_public() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db, _) = Db::open(dir.path()).unwrap();
        let state = AppState::new(store, db, "int_tok".to_string(), None);
        let router = build_router(state);

        let r1 = router
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri("/api/v1/openapi.json")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r1.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(r1.into_body(), usize::MAX)
            .await
            .unwrap();
        let spec: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(spec["openapi"], "3.1.0");
        assert_eq!(spec["info"]["version"], env!("CARGO_PKG_VERSION"));

        let r2 = router
            .oneshot(
                HttpRequest::builder()
                    .uri("/docs")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(r2.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn first_time_setup_and_master_pin_flow() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db, _) = Db::open(dir.path()).unwrap();
        assert!(db.needs_setup());

        let state = AppState::new(store, db.clone(), "int_tok".to_string(), None);
        let router = build_router(state);

        // 1. Proxied remote request MUST be blocked from /auth/setup
        let mut remote_setup = HttpRequest::builder()
            .method("POST")
            .uri("/api/v1/auth/setup")
            .header("content-type", "application/json")
            .header("cf-connecting-ip", "203.0.113.99")
            .body(Body::from(r#"{"pin":"123456","desktop_lock_enabled":true}"#))
            .unwrap();
        remote_setup
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 3333))));
        assert_eq!(
            router.clone().oneshot(remote_setup).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );

        // 2. Direct loopback setup succeeds and sets Master PIN
        let mut local_setup = HttpRequest::builder()
            .method("POST")
            .uri("/api/v1/auth/setup")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"pin":"123456","desktop_lock_enabled":true}"#))
            .unwrap();
        local_setup
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 3333))));
        let setup_resp = router.clone().oneshot(local_setup).await.unwrap();
        assert_eq!(setup_resp.status(), StatusCode::OK);
        assert!(!db.needs_setup());
        assert!(db.has_pin());
        assert!(db.desktop_lock_enabled());

        // 3. Login with wrong PIN -> 401
        let mut bad_login = HttpRequest::builder()
            .method("POST")
            .uri("/api/v1/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"secret":"999999"}"#))
            .unwrap();
        bad_login
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 3334))));
        assert_eq!(
            router.clone().oneshot(bad_login).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );

        // 4. Login with valid Master PIN -> 200 + HttpOnly cookie works on /state
        let mut ok_login = HttpRequest::builder()
            .method("POST")
            .uri("/api/v1/auth/login")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"secret":"123456"}"#))
            .unwrap();
        ok_login
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 3335))));
        let ok_resp = router.clone().oneshot(ok_login).await.unwrap();
        assert_eq!(ok_resp.status(), StatusCode::OK);
        let cookie = ok_resp
            .headers()
            .get(header::SET_COOKIE)
            .unwrap()
            .to_str()
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_string();

        let mut st_req = HttpRequest::builder()
            .uri("/api/v1/state")
            .header("cookie", &cookie)
            .body(Body::empty())
            .unwrap();
        st_req
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 3336))));
        assert_eq!(
            router.clone().oneshot(st_req).await.unwrap().status(),
            StatusCode::OK
        );

        // 5. Clearing PIN immediately invalidates its session cookie
        db.set_pin(None, None, true).unwrap();
        let mut st_req2 = HttpRequest::builder()
            .uri("/api/v1/state")
            .header("cookie", &cookie)
            .body(Body::empty())
            .unwrap();
        st_req2
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 3337))));
        assert_eq!(
            router.clone().oneshot(st_req2).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );

        // 6. Strict login lockout: 5 failed attempts from one IP -> 6th returns 429
        for _ in 0..5 {
            let mut r = HttpRequest::builder()
                .method("POST")
                .uri("/api/v1/auth/login")
                .header("content-type", "application/json")
                .header("cf-connecting-ip", "203.0.113.77")
                .body(Body::from(r#"{"pin":"000000"}"#))
                .unwrap();
            r.extensions_mut()
                .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 3338))));
            assert_eq!(
                router.clone().oneshot(r).await.unwrap().status(),
                StatusCode::UNAUTHORIZED
            );
        }
        let mut locked = HttpRequest::builder()
            .method("POST")
            .uri("/api/v1/auth/login")
            .header("content-type", "application/json")
            .header("cf-connecting-ip", "203.0.113.77")
            .body(Body::from(r#"{"pin":"000000"}"#))
            .unwrap();
        locked
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 3339))));
        assert_eq!(
            router.oneshot(locked).await.unwrap().status(),
            StatusCode::TOO_MANY_REQUESTS
        );
    }

    #[tokio::test]
    async fn tauri_origin_cors_and_internal_token_auth() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db, _) = Db::open(dir.path()).unwrap();
        let state = AppState::new(store, db, "desk_tok_xyz".to_string(), None);
        let router = build_router(state);

        let mut req = HttpRequest::builder()
            .uri("/api/v1/auth/status")
            .header("origin", "tauri://localhost")
            .header("x-exahome-internal", "desk_tok_xyz")
            .body(Body::empty())
            .unwrap();
        req.extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 5555))));
        let resp = router.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers()
                .get(header::ACCESS_CONTROL_ALLOW_ORIGIN)
                .and_then(|v| v.to_str().ok()),
            Some("tauri://localhost")
        );
        assert_eq!(
            resp.headers()
                .get(header::ACCESS_CONTROL_ALLOW_CREDENTIALS)
                .and_then(|v| v.to_str().ok()),
            Some("true")
        );
        let body = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let v: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(v["authenticated"], true);
        assert_eq!(v["auth_status"], "LOCAL_APP");
    }

    #[tokio::test]
    async fn shared_internal_token_and_local_verify_pin() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db1, _) = Db::open(dir.path()).unwrap();
        let (db2, _) = Db::open(dir.path()).unwrap();

        let tok1 = db1.internal_token();
        let tok2 = db2.internal_token();
        assert!(!tok1.is_empty());
        assert_eq!(tok1, tok2);

        db1.set_pin(Some("246810"), Some(true), false).unwrap();
        let router = build_router(AppState::new(store, db1, tok1, None));

        // 1. Proxied request must be blocked with 403
        let mut remote_req = HttpRequest::builder()
            .method("POST")
            .uri("/api/v1/auth/verify-pin")
            .header("content-type", "application/json")
            .header("cf-connecting-ip", "203.0.113.9")
            .body(Body::from(r#"{"pin":"246810"}"#))
            .unwrap();
        remote_req
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 4441))));
        assert_eq!(
            router.clone().oneshot(remote_req).await.unwrap().status(),
            StatusCode::FORBIDDEN
        );

        // 2. Wrong PIN from loopback returns 401 "PIN salah." (not secret error)
        let mut bad_req = HttpRequest::builder()
            .method("POST")
            .uri("/api/v1/auth/verify-pin")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"pin":"000000"}"#))
            .unwrap();
        bad_req
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 4442))));
        let bad_resp = router.clone().oneshot(bad_req).await.unwrap();
        assert_eq!(bad_resp.status(), StatusCode::UNAUTHORIZED);
        let bad_body = axum::body::to_bytes(bad_resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let bad_json: Value = serde_json::from_slice(&bad_body).unwrap();
        assert_eq!(bad_json["error"], "PIN salah.");

        // 3. Correct PIN from loopback returns 200 without Bearer secret
        let mut ok_req = HttpRequest::builder()
            .method("POST")
            .uri("/api/v1/auth/verify-pin")
            .header("content-type", "application/json")
            .body(Body::from(r#"{"pin":"246810"}"#))
            .unwrap();
        ok_req
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 4443))));
        assert_eq!(
            router.oneshot(ok_req).await.unwrap().status(),
            StatusCode::OK
        );
    }

    #[tokio::test]
    async fn button_real_state_tracking_templates_sync_and_layout() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db, _) = Db::open(dir.path()).unwrap();
        let (_, admin_sec) = db.create_secret("Test Admin", "admin").unwrap();
        let state = AppState::new(store.clone(), db, "tok".to_string(), None);
        let router = build_router(state);

        // 1. All 9 universal appliance templates exist
        let tpls = templates();
        assert_eq!(tpls.len(), 9);

        // 2. AC template auto-wires toggle state defaults (Swing=OFF, LED=ON, AI=OFF)
        let ac_rem = store.create_remote(&json!({ "template": "ac", "name": "AC Kamar" })).unwrap();
        assert_eq!(ac_rem.layout, vec!["status", "ac", "buttons", "history"]);
        let ai_btn = ac_rem.buttons.iter().find(|b| b.label == "AI").unwrap();
        assert_eq!(ai_btn.state_type, "toggle");
        assert_eq!(ai_btn.state_default, "OFF");
        let led_btn = ac_rem.buttons.iter().find(|b| b.label == "LED").unwrap();
        assert_eq!(led_btn.state_type, "toggle");
        assert_eq!(led_btn.state_default, "ON");

        // 3. Toggle press flips AI OFF -> ON -> OFF
        let st1 = store.record_remote_press(&ac_rem.id, &ai_btn.id).unwrap().unwrap();
        assert_eq!(st1.values.get("ai").map(String::as_str), Some("ON"));
        let st2 = store.record_remote_press(&ac_rem.id, &ai_btn.id).unwrap().unwrap();
        assert_eq!(st2.values.get("ai").map(String::as_str), Some("OFF"));

        // 4. LED template: color value + brightness step clamped 0..100
        let led_rem = store.create_remote(&json!({ "template": "led", "name": "Lampu RGB" })).unwrap();
        let merah_btn = led_rem.buttons.iter().find(|b| b.label == "Merah").unwrap();
        let bright_up = led_rem.buttons.iter().find(|b| b.label == "Terang +").unwrap();
        let ls1 = store.record_remote_press(&led_rem.id, &merah_btn.id).unwrap().unwrap();
        assert_eq!(ls1.values.get("color").map(String::as_str), Some("Merah"));
        let ls2 = store.record_remote_press(&led_rem.id, &bright_up.id).unwrap().unwrap();
        assert_eq!(ls2.values.get("brightness").map(String::as_str), Some("100"));
        let ls3 = store.record_remote_press(&led_rem.id, &bright_up.id).unwrap().unwrap();
        assert_eq!(ls3.values.get("brightness").map(String::as_str), Some("100"));

        // 5. Reset defaults restores LED=ON, AI=OFF, AC=25°C
        let reset_st = store.sync_remote_state(&ac_rem.id, &json!({ "reset_defaults": true })).unwrap().unwrap();
        assert_eq!(reset_st.values.get("led").map(String::as_str), Some("ON"));
        assert_eq!(reset_st.values.get("ai").map(String::as_str), Some("OFF"));
        assert_eq!(reset_st.ac.as_ref().map(|a| a.temp), Some(25));

        // 6. PUT /api/v1/remotes/{id}/layout persists container + button drag order
        let new_btn_order = vec![
            led_btn.id.clone(),
            ai_btn.id.clone(),
        ];
        let mut lay_req = HttpRequest::builder()
            .method("PUT")
            .uri(format!("/api/v1/remotes/{}/layout", ac_rem.id))
            .header("authorization", format!("Bearer {admin_sec}"))
            .header("content-type", "application/json")
            .body(Body::from(
                json!({
                    "layout": ["ac", "status", "history", "buttons"],
                    "button_order": new_btn_order
                })
                .to_string(),
            ))
            .unwrap();
        lay_req
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 7001))));
        let lay_resp = router.oneshot(lay_req).await.unwrap();
        assert_eq!(lay_resp.status(), StatusCode::OK);
        let updated = store.get_remote(&ac_rem.id).unwrap();
        assert_eq!(updated.layout, vec!["ac", "status", "history", "buttons"]);
        assert_eq!(updated.buttons[0].id, led_btn.id);
        assert_eq!(updated.buttons[1].id, ai_btn.id);
        assert_eq!(updated.buttons.len(), ac_rem.buttons.len());
    }

    #[tokio::test]
    async fn realtime_sse_events_multi_client() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db, _) = Db::open(dir.path()).unwrap();
        let (_, ctrl_sec) = db.create_secret("HP PWA", "control").unwrap();
        let rem = store.create_remote(&json!({ "template": "ac", "name": "AC Test" })).unwrap();
        let state = AppState::new(store, db, "tok".to_string(), None);
        let router = build_router(state);

        // 1. Unauthorized client blocked with 401
        let mut unauth = HttpRequest::builder()
            .uri("/api/v1/events")
            .body(Body::empty())
            .unwrap();
        unauth
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 8001))));
        assert_eq!(
            router.clone().oneshot(unauth).await.unwrap().status(),
            StatusCode::UNAUTHORIZED
        );

        // 2. Two concurrent SSE subscribers connect and both get immediate snapshot
        let make_sub = |port: u16| {
            let mut req = HttpRequest::builder()
                .uri("/api/v1/events")
                .header("authorization", format!("Bearer {ctrl_sec}"))
                .body(Body::empty())
                .unwrap();
            req.extensions_mut()
                .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], port))));
            req
        };

        let r1 = router.clone().oneshot(make_sub(8002)).await.unwrap();
        let r2 = router.clone().oneshot(make_sub(8003)).await.unwrap();
        assert_eq!(r1.status(), StatusCode::OK);
        assert_eq!(r2.status(), StatusCode::OK);

        let mut s1 = r1.into_body().into_data_stream();
        let mut s2 = r2.into_body().into_data_stream();

        let snap1 = tokio::time::timeout(Duration::from_secs(2), s1.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let snap2 = tokio::time::timeout(Duration::from_secs(2), s2.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(String::from_utf8_lossy(&snap1).contains("\"event\":\"snapshot\""));
        assert!(String::from_utf8_lossy(&snap2).contains("\"event\":\"snapshot\""));

        // 3. Mutate state via PUT /state -> BOTH subscribers receive remote_state event
        let mut sync_req = HttpRequest::builder()
            .method("PUT")
            .uri(format!("/api/v1/remotes/{}/state", rem.id))
            .header("authorization", format!("Bearer {ctrl_sec}"))
            .header("content-type", "application/json")
            .body(Body::from(r#"{"values":{"ai":"ON","led":"OFF"},"ac":{"temp":23,"mode":"cool","fan":"low"}}"#))
            .unwrap();
        sync_req
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 8004))));
        assert_eq!(
            router.oneshot(sync_req).await.unwrap().status(),
            StatusCode::OK
        );

        let ev1 = tokio::time::timeout(Duration::from_secs(2), s1.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let ev2 = tokio::time::timeout(Duration::from_secs(2), s2.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        let txt1 = String::from_utf8_lossy(&ev1);
        let txt2 = String::from_utf8_lossy(&ev2);
        assert!(txt1.contains("\"event\":\"remote_state\""));
        assert!(txt1.contains("\"ai\":\"ON\""));
        assert!(txt2.contains("\"event\":\"remote_state\""));
        assert!(txt2.contains("\"temp\":23"));
    }

    #[tokio::test]
    async fn pwa_manifest_and_service_worker_headers() {
        let dir = TempDir::new().unwrap();
        let static_dir = dir.path().join("dist");
        std::fs::create_dir_all(&static_dir).unwrap();
        std::fs::write(static_dir.join("manifest.webmanifest"), r#"{"name":"ExaHome"}"#).unwrap();
        std::fs::write(static_dir.join("sw.js"), "self.addEventListener('fetch', () => {});").unwrap();
        std::fs::write(static_dir.join("index.html"), "<!doctype html>").unwrap();

        let store = Store::open(dir.path()).unwrap();
        let (db, _) = Db::open(dir.path()).unwrap();
        let state = AppState::new(store, db, "int_tok_pwa".to_string(), Some(static_dir));
        let router = build_router(state);

        let manifest_resp = router
            .clone()
            .oneshot(
                HttpRequest::builder()
                    .uri("/manifest.webmanifest")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(manifest_resp.status(), StatusCode::OK);
        assert_eq!(
            manifest_resp.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/manifest+json; charset=utf-8"
        );
        assert_eq!(
            manifest_resp.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-cache"
        );

        let sw_resp = router
            .oneshot(
                HttpRequest::builder()
                    .uri("/sw.js")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(sw_resp.status(), StatusCode::OK);
        assert_eq!(
            sw_resp.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/javascript; charset=utf-8"
        );
        assert_eq!(
            sw_resp.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-cache, no-store, must-revalidate"
        );
        assert_eq!(
            sw_resp.headers().get("service-worker-allowed").unwrap(),
            "/"
        );
    }

    #[tokio::test]
    async fn conditional_button_guard_blocks_when_off_and_updates_values_when_on() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db, _) = Db::open(dir.path()).unwrap();
        let (_, ctrl_sec) = db.create_secret("Ctrl", "control").unwrap();
        store
            .upsert_device(&json!({ "id": "dev1", "name": "IR", "ip": "127.0.0.1", "local_key": "0123456789abcdef" }))
            .unwrap();
        let rem = store.create_remote(&json!({ "name": "AC Guard", "template": "empty" })).unwrap();

        // Power button with state_power explicitly empty (tests toggle bug fix)
        let pwr = store
            .upsert_button(
                &rem.id,
                &json!({
                    "label": "Power Custom",
                    "kind": "ir",
                    "state_type": "toggle",
                    "state_key": "power",
                    "state_label": "Power",
                    "state_default": "OFF",
                    "state_power": ""
                }),
                None,
            )
            .unwrap()
            .unwrap();
        let suhu_up = store
            .upsert_button(
                &rem.id,
                &json!({
                    "label": "Suhu +",
                    "kind": "ir",
                    "state_type": "step",
                    "state_key": "temp",
                    "state_label": "Suhu",
                    "state_min": 17,
                    "state_max": 30,
                    "state_step": 1,
                    "state_unit": "°C",
                    "state_default": "25"
                }),
                None,
            )
            .unwrap()
            .unwrap();
        let ai_btn = store
            .upsert_button(
                &rem.id,
                &json!({
                    "label": "AI",
                    "kind": "ir",
                    "state_type": "toggle",
                    "state_key": "ai",
                    "state_label": "AI",
                    "state_default": "OFF"
                }),
                None,
            )
            .unwrap()
            .unwrap();
        let force_btn = store
            .upsert_button(
                &rem.id,
                &json!({
                    "label": "Force Action",
                    "kind": "ir",
                    "require_state_always": true
                }),
                None,
            )
            .unwrap()
            .unwrap();
        let custom_guard = store
            .upsert_button(
                &rem.id,
                &json!({
                    "label": "AI Only",
                    "kind": "ir",
                    "require_state_key": "ai",
                    "require_state_value": "ON"
                }),
                None,
            )
            .unwrap()
            .unwrap();

        // Reload via import/export path (normalize_remote auto-populates power==ON for non-power buttons)
        let exported = store.export_remotes();
        store.import_remotes(&exported, true).unwrap();
        let normalized_rem = store.snapshot().remotes.into_iter().next().unwrap();
        let norm_suhu = normalized_rem.buttons.iter().find(|b| b.label == "Suhu +").unwrap().clone();
        let norm_force = normalized_rem.buttons.iter().find(|b| b.label == "Force Action").unwrap().clone();
        let norm_custom = normalized_rem.buttons.iter().find(|b| b.label == "AI Only").unwrap().clone();
        assert_eq!(norm_suhu.require_state_key, "power");
        assert_eq!(norm_suhu.require_state_value, "ON");
        assert!(norm_force.require_state_always);
        assert!(norm_force.require_state_key.is_empty());
        assert_eq!(norm_custom.require_state_key, "ai");
        assert_eq!(norm_custom.require_state_value, "ON");

        // Separate ON / OFF buttons stay always clickable by default (Option A)
        let sep_rem = store.create_remote(&json!({ "name": "LED OptA", "template": "led" })).unwrap();
        let led_on = sep_rem.buttons.iter().find(|b| b.label == "ON").unwrap();
        let led_off = sep_rem.buttons.iter().find(|b| b.label == "OFF").unwrap();
        let led_warm = sep_rem.buttons.iter().find(|b| b.label == "Warm").unwrap();
        assert!(led_on.require_state_key.is_empty());
        assert!(led_off.require_state_key.is_empty());
        assert_eq!(led_warm.require_state_key, "power");
        assert_eq!(led_warm.require_state_value, "ON");

        let state = AppState::new(store.clone(), db, "int_tok_guard".to_string(), None);
        let router = build_router(state);

        // 1. Power is OFF -> Suhu + blocked with 409 Conflict
        let mut req_blocked = HttpRequest::builder()
            .method("POST")
            .uri(format!("/api/v1/remotes/{}/buttons/{}/press", normalized_rem.id, norm_suhu.id))
            .header("authorization", format!("Bearer {ctrl_sec}"))
            .body(Body::empty())
            .unwrap();
        req_blocked
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 9001))));
        let resp_blocked = router.clone().oneshot(req_blocked).await.unwrap();
        assert_eq!(resp_blocked.status(), StatusCode::CONFLICT);
        let body_bytes = axum::body::to_bytes(resp_blocked.into_body(), 4096).await.unwrap();
        let body_json: Value = serde_json::from_slice(&body_bytes).unwrap();
        assert_eq!(body_json["blocked"], true);
        assert!(store.get_remote(&normalized_rem.id).unwrap().state.values.get("temp").is_none());

        // 2. Force button (require_state_always=true) passes guard even when Power is OFF
        assert!(crate::store::evaluate_button_condition(
            &store.get_remote(&normalized_rem.id).unwrap(),
            &norm_force
        )
        .is_ok());

        // 3. Pressing Power toggles OFF -> ON even when state_power == ""
        let norm_pwr = normalized_rem.buttons.iter().find(|b| b.label == "Power Custom").unwrap().clone();
        let st_on = store.record_remote_press(&normalized_rem.id, &norm_pwr.id).unwrap().unwrap();
        assert_eq!(st_on.power, "ON");
        assert_eq!(st_on.values.get("power").map(String::as_str), Some("ON"));

        // 4. With Power ON: Suhu + passes guard & updates values["temp"] and state.mode
        let st_temp = store.record_remote_press(&normalized_rem.id, &norm_suhu.id).unwrap().unwrap();
        assert_eq!(st_temp.values.get("temp").map(String::as_str), Some("26"));
        assert_eq!(st_temp.mode, "26°C");

        // 5. Custom guard (ai == ON) blocks while ai == OFF, then passes after AI toggles ON
        assert!(crate::store::evaluate_button_condition(
            &store.get_remote(&normalized_rem.id).unwrap(),
            &norm_custom
        )
        .is_err());
        let norm_ai = normalized_rem.buttons.iter().find(|b| b.label == "AI").unwrap().clone();
        let st_ai = store.record_remote_press(&normalized_rem.id, &norm_ai.id).unwrap().unwrap();
        assert_eq!(st_ai.values.get("ai").map(String::as_str), Some("ON"));
        assert!(crate::store::evaluate_button_condition(
            &store.get_remote(&normalized_rem.id).unwrap(),
            &norm_custom
        )
        .is_ok());

        // 6. Toggle Power ON -> OFF again cleanly
        let st_off = store.record_remote_press(&normalized_rem.id, &norm_pwr.id).unwrap().unwrap();
        assert_eq!(st_off.power, "OFF");
        assert_eq!(st_off.values.get("power").map(String::as_str), Some("OFF"));

        // silence unused warnings for initial button IDs
        let _ = (pwr.id, suhu_up.id, ai_btn.id, force_btn.id, custom_guard.id);
    }

    #[tokio::test]
    async fn sync_explicit_power_overrides_stale_values_power() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let rem = store.create_remote(&json!({ "name": "Sync Test", "template": "empty" })).unwrap();

        // Add non-power button FIRST, then Power button AFTER — auto-guard must retroactively apply
        let non_pwr = store
            .upsert_button(&rem.id, &json!({ "label": "AI", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        assert!(non_pwr.require_state_key.is_empty());
        store
            .upsert_button(
                &rem.id,
                &json!({ "label": "Power", "kind": "ir", "state_type": "toggle", "state_key": "power" }),
                None,
            )
            .unwrap();
        let reloaded = store.get_remote(&rem.id).unwrap();
        let ai_after = reloaded.buttons.iter().find(|b| b.id == non_pwr.id).unwrap();
        assert_eq!(ai_after.require_state_key, "power");
        assert_eq!(ai_after.require_state_value, "ON");

        // Explicit top-level `power: "ON"` must win over stale `values.power: "OFF"`
        let st = store
            .sync_remote_state(
                &rem.id,
                &json!({
                    "power": "ON",
                    "values": { "power": "OFF", "ai": "ON" }
                }),
            )
            .unwrap()
            .unwrap();
        assert_eq!(st.power, "ON");
        assert_eq!(st.values.get("power").map(String::as_str), Some("ON"));
        assert_eq!(st.values.get("ai").map(String::as_str), Some("ON"));
    }

    #[tokio::test]
    async fn power_off_resets_volatile_button_states_like_ai() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let rem = store
            .create_remote(&json!({ "name": "Midea AC", "template": "empty", "ac_protocol": "midea" }))
            .unwrap();

        let pwr = store
            .upsert_button(
                &rem.id,
                &json!({ "label": "ON / OFF", "kind": "ir", "state_power": "TOGGLE" }),
                None,
            )
            .unwrap()
            .unwrap();
        let suhu_up = store
            .upsert_button(&rem.id, &json!({ "label": "Suhu +", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let led = store
            .upsert_button(&rem.id, &json!({ "label": "LED", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let swing = store
            .upsert_button(&rem.id, &json!({ "label": "Swing", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let ai = store
            .upsert_button(&rem.id, &json!({ "label": "AI", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let sleep = store
            .upsert_button(&rem.id, &json!({ "label": "Sleep", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let turbo = store
            .upsert_button(&rem.id, &json!({ "label": "Turbo", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let eco = store
            .upsert_button(&rem.id, &json!({ "label": "Eco", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let timer = store
            .upsert_button(&rem.id, &json!({ "label": "Timer", "kind": "ir" }), None)
            .unwrap()
            .unwrap();

        // 1. Verify smart defaults
        assert_eq!(ai.reset_on_power_off, Some(true));
        assert_eq!(sleep.reset_on_power_off, Some(true));
        assert_eq!(turbo.reset_on_power_off, Some(true));
        assert_eq!(eco.reset_on_power_off, Some(true));
        assert_eq!(timer.reset_on_power_off, Some(true));
        assert_eq!(suhu_up.reset_on_power_off, Some(false));
        assert_eq!(led.reset_on_power_off, Some(false));
        assert_eq!(swing.reset_on_power_off, Some(false));

        // 2. Power ON -> AI ON, LED OFF, Suhu 26 -> Power OFF -> AI resets to OFF, temp/LED preserved
        let st_on = store.record_remote_press(&rem.id, &pwr.id).unwrap().unwrap();
        assert_eq!(st_on.power, "ON");
        store.record_remote_press(&rem.id, &ai.id).unwrap();
        store.record_remote_press(&rem.id, &led.id).unwrap();
        let st_temp = store.record_remote_press(&rem.id, &suhu_up.id).unwrap().unwrap();
        assert_eq!(st_temp.values.get("ai").map(String::as_str), Some("ON"));
        assert_eq!(st_temp.values.get("led").map(String::as_str), Some("OFF"));
        assert_eq!(st_temp.values.get("temp").map(String::as_str), Some("26"));

        let st_off = store.record_remote_press(&rem.id, &pwr.id).unwrap().unwrap();
        assert_eq!(st_off.power, "OFF");
        assert_eq!(st_off.values.get("ai").map(String::as_str), Some("OFF"));
        assert_eq!(st_off.values.get("led").map(String::as_str), Some("OFF"));
        assert_eq!(st_off.values.get("temp").map(String::as_str), Some("26"));

        // 3. Power ON again -> AI stays OFF; turn AI ON -> AC Midea OFF resets AI to OFF
        store.record_remote_press(&rem.id, &pwr.id).unwrap();
        let st_ai = store.record_remote_press(&rem.id, &ai.id).unwrap().unwrap();
        assert_eq!(st_ai.values.get("ai").map(String::as_str), Some("ON"));
        let st_ac_off = store.record_ac_state(&rem.id, false, 26, "cool", "auto").unwrap().unwrap();
        assert_eq!(st_ac_off.power, "OFF");
        assert_eq!(st_ac_off.values.get("ai").map(String::as_str), Some("OFF"));

        // 4. Quick OFF sync resets AI to OFF
        store.sync_remote_state(&rem.id, &json!({ "power": "ON", "values": { "ai": "ON" } })).unwrap();
        let st_qoff = store.sync_remote_state(&rem.id, &json!({ "power": "OFF" })).unwrap().unwrap();
        assert_eq!(st_qoff.values.get("ai").map(String::as_str), Some("OFF"));

        // 5. Explicit reset_on_power_off: false on AI is preserved and prevents auto-reset
        let ai_persist = store
            .upsert_button(&rem.id, &json!({ "reset_on_power_off": false }), Some(&ai.id))
            .unwrap()
            .unwrap();
        assert_eq!(ai_persist.reset_on_power_off, Some(false));
        store.sync_remote_state(&rem.id, &json!({ "power": "ON", "values": { "ai": "ON" } })).unwrap();
        let st_keep = store.record_remote_press(&rem.id, &pwr.id).unwrap().unwrap();
        assert_eq!(st_keep.power, "OFF");
        assert_eq!(st_keep.values.get("ai").map(String::as_str), Some("ON"));
    }

    #[tokio::test]
    async fn midea_dynamic_buttons_step_incrementally_without_jumping() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let rem = store
            .create_remote(&json!({ "name": "AC Real Backup", "template": "empty", "ac_protocol": "midea" }))
            .unwrap();

        let pwr = store
            .upsert_button(
                &rem.id,
                &json!({ "label": "ON / OFF", "kind": "ir", "state_key": "power", "state_type": "toggle", "state_power": "TOGGLE" }),
                None,
            )
            .unwrap()
            .unwrap();
        let suhu_up = store
            .upsert_button(&rem.id, &json!({ "label": "Suhu +", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let suhu_down = store
            .upsert_button(&rem.id, &json!({ "label": "Suhu -", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let mode_btn = store
            .upsert_button(
                &rem.id,
                &json!({
                    "label": "Mode",
                    "kind": "ir",
                    "state_key": "mode",
                    "state_type": "cycle",
                    "state_default": "Auto",
                    "state_options": ["Auto", "Normal", "Eco", "Turbo"]
                }),
                None,
            )
            .unwrap()
            .unwrap();
        let fan_btn = store
            .upsert_button(&rem.id, &json!({ "label": "Fan", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let swing_btn = store
            .upsert_button(
                &rem.id,
                &json!({
                    "label": "Swing",
                    "kind": "ir",
                    "state_key": "swing",
                    "state_type": "cycle",
                    "state_default": "paling bawah",
                    "state_options": ["Auto", "atas", "agak atas", "tengah", "agak bawah", "paling bawah"]
                }),
                None,
            )
            .unwrap()
            .unwrap();
        let led_btn = store
            .upsert_button(&rem.id, &json!({ "label": "LED", "kind": "ir" }), None)
            .unwrap()
            .unwrap();
        let ai_btn = store
            .upsert_button(
                &rem.id,
                &json!({
                    "label": "AI",
                    "kind": "ir",
                    "state_key": "ai",
                    "state_type": "toggle",
                    "state_default": "OFF",
                    "state_power": "TOGGLE"
                }),
                None,
            )
            .unwrap()
            .unwrap();

        // Import/export triggers normalize_remote migration
        let exported = store.export_remotes();
        store.import_remotes(&exported, true).unwrap();
        let r = store.snapshot().remotes.into_iter().next().unwrap();
        let find_btn = |lbl: &str| r.buttons.iter().find(|b| b.label == lbl).unwrap().clone();

        let n_pwr = find_btn("ON / OFF");
        let n_up = find_btn("Suhu +");
        let n_down = find_btn("Suhu -");
        let n_mode = find_btn("Mode");
        let n_fan = find_btn("Fan");
        let n_swing = find_btn("Swing");
        let n_led = find_btn("LED");
        let n_ai = find_btn("AI");

        // Mode options migrated; Swing custom options preserved
        assert_eq!(n_mode.state_options, vec!["Cool", "Auto", "Dry", "Fan"]);
        assert_eq!(n_mode.state_default, "Cool");
        assert_eq!(
            n_swing.state_options,
            vec!["Auto", "atas", "agak atas", "tengah", "agak bawah", "paling bawah"]
        );

        // Dynamic button classification (AI with accidental state_power: "TOGGLE" stays raw 0xB9!)
        assert!(crate::store::is_midea_dynamic_button(&r, &n_pwr));
        assert!(crate::store::is_midea_dynamic_button(&r, &n_up));
        assert!(crate::store::is_midea_dynamic_button(&r, &n_down));
        assert!(crate::store::is_midea_dynamic_button(&r, &n_mode));
        assert!(crate::store::is_midea_dynamic_button(&r, &n_fan));
        assert!(!crate::store::is_midea_dynamic_button(&r, &n_swing));
        assert!(!crate::store::is_midea_dynamic_button(&r, &n_led));
        assert!(!crate::store::is_midea_dynamic_button(&r, &n_ai));
        assert_eq!(n_ai.require_state_key, "power");
        assert_eq!(n_ai.require_state_value, "ON");

        // Seed initial state: OFF at 26°C Cool Auto
        store
            .sync_remote_state(
                &r.id,
                &json!({
                    "power": "OFF",
                    "ac": { "temp": 26, "mode": "cool", "fan": "auto" },
                    "values": { "ai": "ON" }
                }),
            )
            .unwrap();

        // 1. ON / OFF from OFF -> real ON frame for 26°C Cool Auto (NOT OFF_FRAME)
        let cur = store.get_remote(&r.id).unwrap();
        let (p1, ac1) = crate::store::compute_next_midea_for_button(&cur, &n_pwr);
        assert!(p1);
        assert_eq!((ac1.temp, ac1.mode.as_str(), ac1.fan.as_str()), (26, "cool", "auto"));
        assert_eq!(
            crate::midea::encode_midea_frame(p1, ac1.temp, &ac1.mode, &ac1.fan),
            [0xB2, 0x4D, 0xBF, 0x40, 0xD0, 0x2F]
        );
        store
            .record_ac_state_with_button(&r.id, p1, ac1.temp, &ac1.mode, &ac1.fan, Some(&n_pwr.id))
            .unwrap();

        // 2. Sequential Suhu +: 26 -> 27 (0x90) -> 28 (0x80)
        let mut expected_up = [(27, 0x90u8), (28, 0x80u8)];
        for (exp_t, exp_b4) in expected_up.iter_mut() {
            let cur = store.get_remote(&r.id).unwrap();
            let (p, ac) = crate::store::compute_next_midea_for_button(&cur, &n_up);
            assert!(p);
            assert_eq!(ac.temp, *exp_t);
            let frame = crate::midea::encode_midea_frame(p, ac.temp, &ac.mode, &ac.fan);
            assert_eq!(frame[4], *exp_b4);
            store
                .record_ac_state_with_button(&r.id, p, ac.temp, &ac.mode, &ac.fan, Some(&n_up.id))
                .unwrap();
        }

        // 3. Sequential Suhu -: 28 -> 27 (0x90) -> 26 (0xD0) -> 25 (0xC0)
        for (exp_t, exp_b4) in [(27, 0x90u8), (26, 0xD0u8), (25, 0xC0u8)] {
            let cur = store.get_remote(&r.id).unwrap();
            let (p, ac) = crate::store::compute_next_midea_for_button(&cur, &n_down);
            assert!(p);
            assert_eq!(ac.temp, exp_t);
            let frame = crate::midea::encode_midea_frame(p, ac.temp, &ac.mode, &ac.fan);
            assert_eq!(frame[4], exp_b4);
            store
                .record_ac_state_with_button(&r.id, p, ac.temp, &ac.mode, &ac.fan, Some(&n_down.id))
                .unwrap();
        }

        // 4. Mode cycles cool -> auto -> dry -> fan -> cool
        for exp_mode in ["auto", "dry", "fan", "cool"] {
            let cur = store.get_remote(&r.id).unwrap();
            let (p, ac) = crate::store::compute_next_midea_for_button(&cur, &n_mode);
            assert!(p);
            assert_eq!(ac.mode, exp_mode);
            store
                .record_ac_state_with_button(&r.id, p, ac.temp, &ac.mode, &ac.fan, Some(&n_mode.id))
                .unwrap();
        }

        // Pressing Suhu + while in fan mode switches back to cool
        store
            .record_ac_state_with_button(&r.id, true, 25, "fan", "auto", Some(&n_mode.id))
            .unwrap();
        let cur = store.get_remote(&r.id).unwrap();
        let (p_fan_up, ac_fan_up) = crate::store::compute_next_midea_for_button(&cur, &n_up);
        assert!(p_fan_up);
        assert_eq!(ac_fan_up.mode, "cool");
        assert_eq!(ac_fan_up.temp, 26);
        store
            .record_ac_state_with_button(&r.id, p_fan_up, ac_fan_up.temp, &ac_fan_up.mode, &ac_fan_up.fan, Some(&n_up.id))
            .unwrap();

        // 5. Fan cycles auto -> low -> med -> high -> auto
        for exp_fan in ["low", "med", "high", "auto"] {
            let cur = store.get_remote(&r.id).unwrap();
            let (p, ac) = crate::store::compute_next_midea_for_button(&cur, &n_fan);
            assert!(p);
            assert_eq!(ac.fan, exp_fan);
            store
                .record_ac_state_with_button(&r.id, p, ac.temp, &ac.mode, &ac.fan, Some(&n_fan.id))
                .unwrap();
        }

        // 6. ON / OFF while ON -> OFF_FRAME + resets AI + sets last_button_id
        let cur = store.get_remote(&r.id).unwrap();
        let (p_off, ac_off) = crate::store::compute_next_midea_for_button(&cur, &n_pwr);
        assert!(!p_off);
        assert_eq!(
            crate::midea::encode_midea_frame(p_off, ac_off.temp, &ac_off.mode, &ac_off.fan),
            [0xB2, 0x4D, 0x7B, 0x84, 0xE0, 0x1F]
        );
        let st_off = store
            .record_ac_state_with_button(&r.id, p_off, ac_off.temp, &ac_off.mode, &ac_off.fan, Some(&n_pwr.id))
            .unwrap()
            .unwrap();
        assert_eq!(st_off.power, "OFF");
        assert_eq!(st_off.values.get("ai").map(String::as_str), Some("OFF"));
        assert_eq!(st_off.last_button_id, n_pwr.id);

        let _ = (pwr.id, suhu_up.id, suhu_down.id, mode_btn.id, fan_btn.id, swing_btn.id, led_btn.id, ai_btn.id);
    }

    #[tokio::test]
    async fn per_state_signal_mode_steps_across_recorded_slots_and_guards_bounds() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let (db, initial_secret) = Db::open(dir.path()).unwrap();
        let ctrl_sec = initial_secret.unwrap();

        // Brand-agnostic remote (ac_protocol == "")
        let rem = store
            .create_remote(&json!({ "name": "AC Merk Custom", "template": "empty", "ac_protocol": "" }))
            .unwrap();
        let pwr = store
            .upsert_button(
                &rem.id,
                &json!({ "label": "ON / OFF", "kind": "ir", "signal_mode": "per_state", "state_key": "power", "state_type": "toggle", "state_power": "TOGGLE" }),
                None,
            )
            .unwrap()
            .unwrap();
        let suhu_up = store
            .upsert_button(
                &rem.id,
                &json!({ "label": "Suhu +", "kind": "ir", "signal_mode": "per_state", "state_key": "temp", "state_type": "step", "state_min": 16, "state_max": 30, "state_step": 1, "state_unit": "°C", "state_default": "25" }),
                None,
            )
            .unwrap()
            .unwrap();
        let suhu_down = store
            .upsert_button(
                &rem.id,
                &json!({ "label": "Suhu -", "kind": "ir", "signal_mode": "per_state", "state_key": "temp", "state_type": "step", "state_min": 16, "state_max": 30, "state_step": -1, "state_unit": "°C", "state_default": "25" }),
                None,
            )
            .unwrap()
            .unwrap();
        let swing = store
            .upsert_button(
                &rem.id,
                &json!({ "label": "Swing", "kind": "ir", "signal_mode": "pure" }),
                None,
            )
            .unwrap()
            .unwrap();

        // Record non-contiguous slots: power ON/OFF + temp 23, 25, 27
        store.set_remote_state_code(&rem.id, "power", "ON", "CODE_PWR_ON").unwrap();
        store.set_remote_state_code(&rem.id, "power", "OFF", "CODE_PWR_OFF").unwrap();
        store.set_remote_state_code(&rem.id, "temp", "23", "CODE_T23").unwrap();
        store.set_remote_state_code(&rem.id, "temp", "25", "CODE_T25").unwrap();
        store.set_remote_state_code(&rem.id, "temp", "27", "CODE_T27").unwrap();

        let r = store.get_remote(&rem.id).unwrap();
        assert_eq!(crate::store::effective_signal_mode(&r, &pwr), "per_state");
        assert_eq!(crate::store::effective_signal_mode(&r, &suhu_up), "per_state");
        assert_eq!(crate::store::effective_signal_mode(&r, &suhu_down), "per_state");
        assert_eq!(crate::store::effective_signal_mode(&r, &swing), "pure");

        // Power ON -> 23 -> 25 -> 27 (jumps straight across recorded slots)
        store.sync_remote_state(&rem.id, &json!({ "power": "ON", "values": { "temp": "23" } })).unwrap();
        let r = store.get_remote(&rem.id).unwrap();
        assert_eq!(crate::store::compute_next_per_state_target(&r, &suhu_up).unwrap(), "25");
        assert!(crate::store::evaluate_button_condition(&r, &suhu_down).is_err());

        // HTTP guard returns 409 Conflict proactively at lower bound 23°C
        let state = AppState::new(store.clone(), db, "int_tok_ps".to_string(), None);
        let router = build_router(state);
        let mut req_min = HttpRequest::builder()
            .method("POST")
            .uri(format!("/api/v1/remotes/{}/buttons/{}/press", rem.id, suhu_down.id))
            .header("authorization", format!("Bearer {ctrl_sec}"))
            .body(Body::empty())
            .unwrap();
        req_min
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 9010))));
        let resp_min = router.clone().oneshot(req_min).await.unwrap();
        assert_eq!(resp_min.status(), StatusCode::CONFLICT);
        let body_min: Value = serde_json::from_slice(&axum::body::to_bytes(resp_min.into_body(), 4096).await.unwrap()).unwrap();
        assert!(body_min["error"].as_str().unwrap_or("").contains("Mentok 23"));

        // Step 23 -> 25 -> 27 -> blocked at max 27°C
        store.record_remote_press_with_value(&rem.id, &suhu_up.id, Some("25")).unwrap();
        let r25 = store.get_remote(&rem.id).unwrap();
        assert_eq!(crate::store::compute_next_per_state_target(&r25, &suhu_up).unwrap(), "27");
        assert_eq!(crate::store::compute_next_per_state_target(&r25, &suhu_down).unwrap(), "23");

        store.record_remote_press_with_value(&rem.id, &suhu_up.id, Some("27")).unwrap();
        let r27 = store.get_remote(&rem.id).unwrap();
        assert!(crate::store::evaluate_button_condition(&r27, &suhu_up).is_err());

        let mut req_max = HttpRequest::builder()
            .method("POST")
            .uri(format!("/api/v1/remotes/{}/buttons/{}/press", rem.id, suhu_up.id))
            .header("authorization", format!("Bearer {ctrl_sec}"))
            .body(Body::empty())
            .unwrap();
        req_max
            .extensions_mut()
            .insert(ConnectInfo(SocketAddr::from(([127, 0, 0, 1], 9011))));
        let resp_max = router.oneshot(req_max).await.unwrap();
        assert_eq!(resp_max.status(), StatusCode::CONFLICT);
        let body_max: Value = serde_json::from_slice(&axum::body::to_bytes(resp_max.into_body(), 4096).await.unwrap()).unwrap();
        assert!(body_max["error"].as_str().unwrap_or("").contains("Mentok 27"));

        // Explicit signal_mode: "pure" overrides protocol mode even on a Midea remote
        let m_rem = store.create_remote(&json!({ "name": "Midea Pure Override", "template": "empty", "ac_protocol": "midea" })).unwrap();
        let m_up = store
            .upsert_button(&m_rem.id, &json!({ "label": "Suhu +", "kind": "ir", "signal_mode": "pure" }), None)
            .unwrap()
            .unwrap();
        assert_eq!(crate::store::effective_signal_mode(&m_rem, &m_up), "pure");
    }

    #[tokio::test]
    async fn non_power_ai_button_with_legacy_toggle_never_flips_power_or_blocks_swing() {
        let dir = TempDir::new().unwrap();
        let store = Store::open(dir.path()).unwrap();
        let backup = json!({
            "remotes": [{
                "id": "rem_legacy_ai",
                "name": "AC Legacy AI",
                "ac_protocol": "midea",
                "buttons": [
                    { "label": "ON / OFF", "kind": "ir", "state_key": "power", "state_type": "toggle", "state_power": "TOGGLE" },
                    { "label": "Swing", "kind": "ir", "state_key": "swing", "state_type": "cycle", "state_options": ["Auto", "atas"], "require_state_key": "power", "require_state_value": "ON" },
                    { "label": "AI", "kind": "ir", "state_key": "ai", "state_type": "toggle", "state_default": "OFF", "state_power": "TOGGLE" }
                ]
            }]
        });
        let imported = store.import_remotes(&backup, true).unwrap();
        let rem = &imported[0];
        let ai = rem.buttons.iter().find(|b| b.label == "AI").unwrap();
        let swing = rem.buttons.iter().find(|b| b.label == "Swing").unwrap();

        // normalize_button automatically clears accidental TOGGLE on non-power button
        assert_eq!(ai.state_power, "");
        assert_eq!(ai.require_state_key, "power");
        assert_eq!(ai.require_state_value, "ON");

        store.sync_remote_state(&rem.id, &json!({ "power": "ON" })).unwrap();
        let st1 = store.record_remote_press(&rem.id, &ai.id).unwrap().unwrap();
        assert_eq!(st1.power, "ON");
        assert_eq!(st1.values.get("ai").map(String::as_str), Some("ON"));
        assert!(crate::store::evaluate_button_condition(&store.get_remote(&rem.id).unwrap(), swing).is_ok());

        let st2 = store.record_remote_press(&rem.id, &ai.id).unwrap().unwrap();
        assert_eq!(st2.power, "ON");
        assert_eq!(st2.values.get("ai").map(String::as_str), Some("OFF"));
        assert!(crate::store::evaluate_button_condition(&store.get_remote(&rem.id).unwrap(), swing).is_ok());
    }
}
