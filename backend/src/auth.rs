//! Secret verification, HMAC-signed HttpOnly cookies, Cloudflare real-IP, and rate limiter.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::http::HeaderMap;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use hmac::{Hmac, Mac};
use sha2::Sha256;

use crate::db::Db;

type HmacSha256 = Hmac<Sha256>;

pub const SESSION_COOKIE_NAME: &str = "exahome_session";
const RATE_WINDOW: Duration = Duration::from_secs(60);
const RATE_MAX_FAILURES: usize = 10;
const LOGIN_RATE_WINDOW: Duration = Duration::from_secs(300); // 5 minutes
const LOGIN_MAX_FAILURES: usize = 5;
const SESSION_MAX_AGE_SECS: u64 = 60 * 60 * 24 * 30; // 30 days

#[derive(Debug, Clone)]
pub struct AuthContext {
    pub authenticated: bool,
    pub auth_status: &'static str, // "LOCAL_APP" | "OK" | "OPEN" | "UNAUTHORIZED" | "FORBIDDEN" | "RATE_LIMITED"
    pub secret_name: String,
    pub scope: &'static str, // "admin" | "control" | "readonly" | ""
}

#[derive(Clone, Default)]
pub struct RateLimiter {
    failures: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
    login_failures: Arc<Mutex<HashMap<String, Vec<Instant>>>>,
}

impl RateLimiter {
    pub fn is_limited(&self, ip: &str) -> bool {
        let mut map = self.failures.lock().expect("rate lock");
        let now = Instant::now();
        let entry = map.entry(ip.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < RATE_WINDOW);
        entry.len() >= RATE_MAX_FAILURES
    }

    pub fn record_failure(&self, ip: &str) {
        let mut map = self.failures.lock().expect("rate lock");
        let now = Instant::now();
        let entry = map.entry(ip.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < RATE_WINDOW);
        entry.push(now);
    }

    pub fn reset(&self, ip: &str) {
        let mut map = self.failures.lock().expect("rate lock");
        map.remove(ip);
    }

    pub fn is_login_limited(&self, ip: &str) -> bool {
        let mut map = self.login_failures.lock().expect("login rate lock");
        let now = Instant::now();
        let entry = map.entry(ip.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < LOGIN_RATE_WINDOW);
        entry.len() >= LOGIN_MAX_FAILURES
    }

    pub fn record_login_failure(&self, ip: &str) {
        let mut map = self.login_failures.lock().expect("login rate lock");
        let now = Instant::now();
        let entry = map.entry(ip.to_string()).or_default();
        entry.retain(|t| now.duration_since(*t) < LOGIN_RATE_WINDOW);
        entry.push(now);
    }

    pub fn reset_login(&self, ip: &str) {
        let mut map = self.login_failures.lock().expect("login rate lock");
        map.remove(ip);
    }
}

pub fn extract_client_ip(headers: &HeaderMap, peer: Option<SocketAddr>, trust_proxy: bool) -> (String, String) {
    let country = if trust_proxy {
        headers
            .get("cf-ipcountry")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .trim()
            .to_string()
    } else {
        String::new()
    };

    if trust_proxy {
        if let Some(ip) = headers
            .get("cf-connecting-ip")
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return (ip.to_string(), country);
        }
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(first) = xff.split(',').next().map(str::trim).filter(|s| !s.is_empty()) {
                return (first.to_string(), country);
            }
        }
    }

    let ip = peer
        .map(|a| a.ip().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    (ip, country)
}

pub fn extract_user_agent(headers: &HeaderMap) -> String {
    headers
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .chars()
        .take(180)
        .collect()
}

fn sign_token(signing_key: &str, payload: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(signing_key.as_bytes()).expect("hmac");
    mac.update(payload.as_bytes());
    URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes())
}

pub fn make_session_cookie_value(signing_key: &str, secret_id: &str) -> String {
    let exp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() + SESSION_MAX_AGE_SECS)
        .unwrap_or(0);
    let payload = format!("{secret_id}.{exp}");
    let sig = sign_token(signing_key, &payload);
    format!("{payload}.{sig}")
}

pub fn verify_session_cookie_value(signing_key: &str, cookie_val: &str) -> Option<String> {
    let parts: Vec<&str> = cookie_val.trim().split('.').collect();
    if parts.len() != 3 {
        return None;
    }
    let secret_id = parts[0];
    let exp: u64 = parts[1].parse().ok()?;
    let sig = parts[2];
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    if now > exp {
        return None;
    }
    let expected = sign_token(signing_key, &format!("{secret_id}.{exp}"));
    if constant_time_eq(sig.as_bytes(), expected.as_bytes()) {
        Some(secret_id.to_string())
    } else {
        None
    }
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    for val in headers.get_all("cookie").iter() {
        let Ok(s) = val.to_str() else { continue };
        for part in s.split(';') {
            let trimmed = part.trim();
            if let Some(rest) = trimmed.strip_prefix(&format!("{name}=")) {
                return Some(rest.to_string());
            }
        }
    }
    None
}

pub fn extract_header_secret(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers.get("authorization").and_then(|v| v.to_str().ok()) {
        if let Some(tok) = auth.strip_prefix("Bearer ").or_else(|| auth.strip_prefix("bearer ")) {
            let t = tok.trim();
            if !t.is_empty() {
                return Some(t.to_string());
            }
        }
    }
    headers
        .get("x-exahome-secret")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

pub fn verify_request(
    headers: &HeaderMap,
    client_ip: &str,
    db: &Db,
    internal_token: &str,
    cookie_key: &str,
    require_secret: bool,
    rate_limiter: &RateLimiter,
) -> AuthContext {
    // 1. Internal token from Tauri Desktop WebView
    if !internal_token.is_empty() {
        if let Some(tok) = headers.get("x-exahome-internal").and_then(|v| v.to_str().ok()) {
            if constant_time_eq(tok.trim().as_bytes(), internal_token.as_bytes()) {
                return AuthContext {
                    authenticated: true,
                    auth_status: "LOCAL_APP",
                    secret_name: "Desktop App".to_string(),
                    scope: "admin",
                };
            }
        }
    }

    // 2. Rate-limit check for external/non-desktop requests
    if require_secret && rate_limiter.is_limited(client_ip) {
        return AuthContext {
            authenticated: false,
            auth_status: "RATE_LIMITED",
            secret_name: String::new(),
            scope: "",
        };
    }

    // 3. Bearer / X-ExaHome-Secret header
    if let Some(raw) = extract_header_secret(headers) {
        if let Some(sec) = db.verify_raw_secret(&raw) {
            rate_limiter.reset(client_ip);
            let scope = match sec.scope.as_str() {
                "admin" => "admin",
                "readonly" => "readonly",
                _ => "control",
            };
            return AuthContext {
                authenticated: true,
                auth_status: "OK",
                secret_name: sec.name,
                scope,
            };
        }
        if require_secret {
            rate_limiter.record_failure(client_ip);
            return AuthContext {
                authenticated: false,
                auth_status: "UNAUTHORIZED",
                secret_name: String::new(),
                scope: "",
            };
        }
    }

    // 4. Signed HttpOnly session cookie (API secrets or Master PIN session)
    if let Some(cookie_val) = extract_cookie(headers, SESSION_COOKIE_NAME) {
        if let Some(secret_id) = verify_session_cookie_value(cookie_key, &cookie_val) {
            if secret_id == "__pin__" {
                if db.has_pin() {
                    rate_limiter.reset(client_ip);
                    return AuthContext {
                        authenticated: true,
                        auth_status: "OK",
                        secret_name: "Master PIN".to_string(),
                        scope: "admin",
                    };
                }
            } else if let Some(sec) = db.get_active_secret_by_id(&secret_id) {
                rate_limiter.reset(client_ip);
                let scope = match sec.scope.as_str() {
                    "admin" => "admin",
                    "readonly" => "readonly",
                    _ => "control",
                };
                return AuthContext {
                    authenticated: true,
                    auth_status: "OK",
                    secret_name: sec.name,
                    scope,
                };
            }
        }
    }

    // 5. Open mode fallback (only when user explicitly turned off require_secret)
    if !require_secret {
        return AuthContext {
            authenticated: true,
            auth_status: "OPEN",
            secret_name: "Open LAN".to_string(),
            scope: "admin",
        };
    }

    rate_limiter.record_failure(client_ip);
    AuthContext {
        authenticated: false,
        auth_status: "UNAUTHORIZED",
        secret_name: String::new(),
        scope: "",
    }
}

pub fn scope_allows(scope: &str, method: &str, path: &str) -> bool {
    if scope == "admin" {
        return true;
    }
    if method == "GET" {
        // Non-admin cannot view secrets list or server settings mutations
        return !path.starts_with("/api/v1/secrets") && !path.starts_with("/api/v1/logs");
    }
    if scope == "control" {
        return path.ends_with("/press")
            || path.ends_with("/ac-midea")
            || path.ends_with("/ac")
            || (method == "PUT" && (path.ends_with("/state") || path.ends_with("/layout")))
            || path.ends_with("/auth/logout");
    }
    false
}
