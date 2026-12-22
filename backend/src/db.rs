//! Embedded SQLite database (`data/exahome.db`) for secrets, access logs, and server settings.

use std::fs;
use std::path::Path;
use std::sync::{Arc, Mutex};

use chrono::Utc;
use rand::RngCore;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiSecret {
    pub id: String,
    pub name: String,
    pub prefix: String,
    pub scope: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub revoked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccessLog {
    pub id: i64,
    pub ts: String,
    pub client_ip: String,
    pub country: String,
    pub method: String,
    pub path: String,
    pub action: String,
    pub auth_status: String,
    pub secret_name: String,
    pub status_code: u16,
    pub latency_ms: u64,
    pub user_agent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewAccessLog {
    pub client_ip: String,
    pub country: String,
    pub method: String,
    pub path: String,
    pub action: String,
    pub auth_status: String,
    pub secret_name: String,
    pub status_code: u16,
    pub latency_ms: u64,
    pub user_agent: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogStats {
    pub total: i64,
    pub ok_count: i64,
    pub denied_count: i64,
    pub rate_limited_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerSettings {
    pub bind_host: String,
    pub port: u16,
    pub require_secret: bool,
    pub trust_proxy_headers: bool,
    pub auto_start_server: bool,
    pub log_retention: i64,
}

impl Default for ServerSettings {
    fn default() -> Self {
        Self {
            bind_host: "0.0.0.0".to_string(),
            port: 5050,
            require_secret: true,
            trust_proxy_headers: true,
            auto_start_server: true,
            log_retention: 10000,
        }
    }
}

pub fn hash_secret(raw: &str) -> String {
    hex::encode(Sha256::digest(raw.as_bytes()))
}

pub fn generate_raw_secret() -> String {
    let mut bytes = [0u8; 18];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!("exh_{}", hex::encode(bytes))
}

#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
}

impl Db {
    pub fn open(data_dir: &Path) -> Result<(Self, Option<String>), String> {
        fs::create_dir_all(data_dir).map_err(|e| format!("Gagal membuat folder data: {e}"))?;
        let db_path = data_dir.join("exahome.db");
        let conn = Connection::open(&db_path)
            .map_err(|e| format!("Gagal membuka SQLite exahome.db: {e}"))?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             CREATE TABLE IF NOT EXISTS api_secrets (
               id TEXT PRIMARY KEY,
               name TEXT NOT NULL,
               prefix TEXT NOT NULL,
               key_hash TEXT NOT NULL UNIQUE,
               scope TEXT NOT NULL,
               created_at TEXT NOT NULL,
               last_used_at TEXT,
               revoked_at TEXT
             );
             CREATE TABLE IF NOT EXISTS access_logs (
               id INTEGER PRIMARY KEY AUTOINCREMENT,
               ts TEXT NOT NULL,
               client_ip TEXT NOT NULL,
               country TEXT NOT NULL DEFAULT '',
               method TEXT NOT NULL,
               path TEXT NOT NULL,
               action TEXT NOT NULL DEFAULT '',
               auth_status TEXT NOT NULL,
               secret_name TEXT NOT NULL DEFAULT '',
               status_code INTEGER NOT NULL,
               latency_ms INTEGER NOT NULL,
               user_agent TEXT NOT NULL DEFAULT ''
             );
             CREATE INDEX IF NOT EXISTS idx_access_logs_ts ON access_logs(id DESC);
             CREATE TABLE IF NOT EXISTS server_settings (
               id INTEGER PRIMARY KEY CHECK (id = 1),
               bind_host TEXT NOT NULL,
               port INTEGER NOT NULL,
               require_secret INTEGER NOT NULL,
               trust_proxy_headers INTEGER NOT NULL,
               auto_start_server INTEGER NOT NULL,
               log_retention INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS meta (
               key TEXT PRIMARY KEY,
               value TEXT NOT NULL
             );",
        )
        .map_err(|e| format!("Gagal migrasi SQLite: {e}"))?;

        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };

        // Ensure default server_settings row
        {
            let c = db.conn.lock().expect("db lock");
            let count: i64 = c
                .query_row("SELECT COUNT(*) FROM server_settings", [], |r| r.get(0))
                .unwrap_or(0);
            if count == 0 {
                let def = ServerSettings::default();
                let _ = c.execute(
                    "INSERT INTO server_settings (id, bind_host, port, require_secret, trust_proxy_headers, auto_start_server, log_retention)
                     VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6)",
                    params![
                        def.bind_host,
                        def.port as i64,
                        def.require_secret as i64,
                        def.trust_proxy_headers as i64,
                        def.auto_start_server as i64,
                        def.log_retention
                    ],
                );
            }
        }

        // Ensure cookie signing key exists
        let _ = db.cookie_signing_key();

        // Check existing secret rows before seeding to preserve setup_completed for existing DBs
        let existing_total: i64 = {
            let c = db.conn.lock().expect("db lock");
            c.query_row("SELECT COUNT(*) FROM api_secrets", [], |r| r.get(0))
                .unwrap_or(0)
        };

        // Ensure setup_completed meta key is initialized
        {
            let c = db.conn.lock().expect("db lock");
            let has_flag: Option<String> = c
                .query_row(
                    "SELECT value FROM meta WHERE key = 'setup_completed'",
                    [],
                    |r| r.get(0),
                )
                .optional()
                .unwrap_or(None);
            if has_flag.is_none() {
                let flag = if existing_total > 0 { "1" } else { "0" };
                let _ = c.execute(
                    "INSERT OR REPLACE INTO meta (key, value) VALUES ('setup_completed', ?1)",
                    params![flag],
                );
            }
        }

        // Seed an initial admin secret on first boot so tunnel is locked by default
        let active_count = db
            .list_secrets()
            .into_iter()
            .filter(|s| s.revoked_at.is_none())
            .count();
        let initial_secret = if active_count == 0 {
            let (_, raw) = db.create_secret("Default Admin Secret", "admin")?;
            Some(raw)
        } else {
            None
        };

        Ok((db, initial_secret))
    }

    fn get_meta(&self, key: &str) -> Option<String> {
        let c = self.conn.lock().expect("db lock");
        c.query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| {
            r.get(0)
        })
        .optional()
        .unwrap_or(None)
    }

    fn set_meta(&self, key: &str, value: &str) {
        let c = self.conn.lock().expect("db lock");
        let _ = c.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            params![key, value],
        );
    }

    pub fn needs_setup(&self) -> bool {
        self.get_meta("setup_completed").as_deref() != Some("1")
    }

    pub fn mark_setup_completed(&self) {
        self.set_meta("setup_completed", "1");
    }

    pub fn has_pin(&self) -> bool {
        self.get_meta("pin_hash")
            .map(|v| !v.is_empty())
            .unwrap_or(false)
    }

    pub fn desktop_lock_enabled(&self) -> bool {
        self.has_pin() && self.get_meta("desktop_lock_enabled").as_deref() == Some("1")
    }

    pub fn set_pin(
        &self,
        pin: Option<&str>,
        desktop_lock: Option<bool>,
        clear: bool,
    ) -> Result<(), String> {
        if clear {
            self.set_meta("pin_hash", "");
            self.set_meta("desktop_lock_enabled", "0");
            return Ok(());
        }
        if let Some(raw) = pin {
            let trimmed = raw.trim();
            if !trimmed.is_empty() {
                if trimmed.len() < 4 || trimmed.len() > 32 {
                    return Err("PIN harus terdiri dari 4 sampai 32 karakter.".to_string());
                }
                let mut salt_bytes = [0u8; 16];
                rand::thread_rng().fill_bytes(&mut salt_bytes);
                let salt_hex = hex::encode(salt_bytes);
                let hash = hash_secret(&format!("{salt_hex}:{trimmed}"));
                self.set_meta("pin_hash", &format!("{salt_hex}:{hash}"));
            }
        }
        if let Some(lock) = desktop_lock {
            self.set_meta("desktop_lock_enabled", if lock { "1" } else { "0" });
        }
        Ok(())
    }

    pub fn verify_pin(&self, raw_pin: &str) -> bool {
        let Some(stored) = self.get_meta("pin_hash") else {
            return false;
        };
        if stored.is_empty() {
            return false;
        }
        let Some((salt_hex, expected_hex)) = stored.split_once(':') else {
            return false;
        };
        let actual_hex = hash_secret(&format!("{salt_hex}:{}", raw_pin.trim()));
        crate::auth::constant_time_eq(actual_hex.as_bytes(), expected_hex.as_bytes())
    }

    pub fn cookie_signing_key(&self) -> String {
        let c = self.conn.lock().expect("db lock");
        let existing: Option<String> = c
            .query_row(
                "SELECT value FROM meta WHERE key = 'cookie_key'",
                [],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        if let Some(k) = existing {
            return k;
        }
        let mut bytes = [0u8; 32];
        rand::thread_rng().fill_bytes(&mut bytes);
        let k = hex::encode(bytes);
        let _ = c.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('cookie_key', ?1)",
            params![k],
        );
        k
    }

    pub fn internal_token(&self) -> String {
        let c = self.conn.lock().expect("db lock");
        let existing: Option<String> = c
            .query_row(
                "SELECT value FROM meta WHERE key = 'internal_token'",
                [],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        if let Some(tok) = existing {
            if !tok.trim().is_empty() {
                return tok;
            }
        }
        let mut bytes = [0u8; 24];
        rand::thread_rng().fill_bytes(&mut bytes);
        let tok = hex::encode(bytes);
        let _ = c.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES ('internal_token', ?1)",
            params![tok],
        );
        tok
    }

    pub fn get_settings(&self) -> ServerSettings {
        let c = self.conn.lock().expect("db lock");
        c.query_row(
            "SELECT bind_host, port, require_secret, trust_proxy_headers, auto_start_server, log_retention
             FROM server_settings WHERE id = 1",
            [],
            |r| {
                Ok(ServerSettings {
                    bind_host: r.get(0)?,
                    port: r.get::<_, i64>(1)? as u16,
                    require_secret: r.get::<_, i64>(2)? != 0,
                    trust_proxy_headers: r.get::<_, i64>(3)? != 0,
                    auto_start_server: r.get::<_, i64>(4)? != 0,
                    log_retention: r.get(5)?,
                })
            },
        )
        .unwrap_or_default()
    }

    pub fn save_settings(&self, s: &ServerSettings) -> Result<ServerSettings, String> {
        let bind_host = if s.bind_host.trim().is_empty() {
            "0.0.0.0".to_string()
        } else {
            s.bind_host.trim().to_string()
        };
        let port = if s.port == 0 { 5050 } else { s.port };
        let retention = s.log_retention.clamp(100, 100_000);
        let c = self.conn.lock().expect("db lock");
        c.execute(
            "UPDATE server_settings
             SET bind_host = ?1, port = ?2, require_secret = ?3, trust_proxy_headers = ?4, auto_start_server = ?5, log_retention = ?6
             WHERE id = 1",
            params![
                bind_host,
                port as i64,
                s.require_secret as i64,
                s.trust_proxy_headers as i64,
                s.auto_start_server as i64,
                retention
            ],
        )
        .map_err(|e| format!("Gagal menyimpan pengaturan: {e}"))?;
        Ok(ServerSettings {
            bind_host,
            port,
            require_secret: s.require_secret,
            trust_proxy_headers: s.trust_proxy_headers,
            auto_start_server: s.auto_start_server,
            log_retention: retention,
        })
    }

    pub fn create_secret(&self, name: &str, scope: &str) -> Result<(ApiSecret, String), String> {
        let clean_name = name.trim();
        if clean_name.is_empty() {
            return Err("Nama secret wajib diisi.".to_string());
        }
        let clean_scope = match scope.trim().to_ascii_lowercase().as_str() {
            s @ ("admin" | "control" | "readonly") => s.to_string(),
            _ => "control".to_string(),
        };
        let raw = generate_raw_secret();
        let prefix = format!("{}…{}", &raw[..8], &raw[raw.len() - 4..]);
        let key_hash = hash_secret(&raw);
        let id = format!("sec_{}", &Uuid::new_v4().simple().to_string()[..8]);
        let created_at = Utc::now().to_rfc3339();

        let c = self.conn.lock().expect("db lock");
        c.execute(
            "INSERT INTO api_secrets (id, name, prefix, key_hash, scope, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![id, clean_name, prefix, key_hash, clean_scope, created_at],
        )
        .map_err(|e| format!("Gagal membuat secret: {e}"))?;

        Ok((
            ApiSecret {
                id,
                name: clean_name.to_string(),
                prefix,
                scope: clean_scope,
                created_at,
                last_used_at: None,
                revoked_at: None,
            },
            raw,
        ))
    }

    pub fn list_secrets(&self) -> Vec<ApiSecret> {
        let c = self.conn.lock().expect("db lock");
        let mut stmt = match c.prepare(
            "SELECT id, name, prefix, scope, created_at, last_used_at, revoked_at
             FROM api_secrets ORDER BY created_at DESC",
        ) {
            Ok(s) => s,
            Err(_) => return Vec::new(),
        };
        let rows = stmt.query_map([], |r| {
            Ok(ApiSecret {
                id: r.get(0)?,
                name: r.get(1)?,
                prefix: r.get(2)?,
                scope: r.get(3)?,
                created_at: r.get(4)?,
                last_used_at: r.get(5)?,
                revoked_at: r.get(6)?,
            })
        });
        match rows {
            Ok(iter) => iter.flatten().collect(),
            Err(_) => Vec::new(),
        }
    }

    pub fn revoke_secret(&self, id: &str) -> Result<bool, String> {
        let now = Utc::now().to_rfc3339();
        let c = self.conn.lock().expect("db lock");
        let changed = c
            .execute(
                "UPDATE api_secrets SET revoked_at = ?1 WHERE id = ?2 AND revoked_at IS NULL",
                params![now, id],
            )
            .map_err(|e| format!("Gagal mencabut secret: {e}"))?;
        Ok(changed > 0)
    }

    pub fn verify_raw_secret(&self, raw: &str) -> Option<ApiSecret> {
        let hashed = hash_secret(raw.trim());
        let now = Utc::now().to_rfc3339();
        let c = self.conn.lock().expect("db lock");
        let found: Option<ApiSecret> = c
            .query_row(
                "SELECT id, name, prefix, scope, created_at, last_used_at, revoked_at
                 FROM api_secrets WHERE key_hash = ?1 AND revoked_at IS NULL",
                params![hashed],
                |r| {
                    Ok(ApiSecret {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        prefix: r.get(2)?,
                        scope: r.get(3)?,
                        created_at: r.get(4)?,
                        last_used_at: r.get(5)?,
                        revoked_at: r.get(6)?,
                    })
                },
            )
            .optional()
            .unwrap_or(None);
        if let Some(ref sec) = found {
            let _ = c.execute(
                "UPDATE api_secrets SET last_used_at = ?1 WHERE id = ?2",
                params![now, sec.id],
            );
        }
        found
    }

    pub fn get_active_secret_by_id(&self, id: &str) -> Option<ApiSecret> {
        let c = self.conn.lock().expect("db lock");
        c.query_row(
            "SELECT id, name, prefix, scope, created_at, last_used_at, revoked_at
             FROM api_secrets WHERE id = ?1 AND revoked_at IS NULL",
            params![id],
            |r| {
                Ok(ApiSecret {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    prefix: r.get(2)?,
                    scope: r.get(3)?,
                    created_at: r.get(4)?,
                    last_used_at: r.get(5)?,
                    revoked_at: r.get(6)?,
                })
            },
        )
        .optional()
        .unwrap_or(None)
    }

    pub fn insert_log(&self, entry: NewAccessLog) -> Option<AccessLog> {
        let ts = Utc::now().to_rfc3339();
        let retention = self.get_settings().log_retention;
        let c = self.conn.lock().expect("db lock");
        c.execute(
            "INSERT INTO access_logs (ts, client_ip, country, method, path, action, auth_status, secret_name, status_code, latency_ms, user_agent)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                ts,
                entry.client_ip,
                entry.country,
                entry.method,
                entry.path,
                entry.action,
                entry.auth_status,
                entry.secret_name,
                entry.status_code as i64,
                entry.latency_ms as i64,
                entry.user_agent
            ],
        )
        .ok()?;
        let id = c.last_insert_rowid();
        if id % 200 == 0 {
            let _ = c.execute(
                "DELETE FROM access_logs WHERE id <= (SELECT id FROM access_logs ORDER BY id DESC LIMIT 1 OFFSET ?1)",
                params![retention],
            );
        }
        Some(AccessLog {
            id,
            ts,
            client_ip: entry.client_ip,
            country: entry.country,
            method: entry.method,
            path: entry.path,
            action: entry.action,
            auth_status: entry.auth_status,
            secret_name: entry.secret_name,
            status_code: entry.status_code,
            latency_ms: entry.latency_ms,
            user_agent: entry.user_agent,
        })
    }

    pub fn query_logs(
        &self,
        limit: usize,
        auth_filter: Option<&str>,
        search: Option<&str>,
    ) -> (Vec<AccessLog>, LogStats) {
        let limit = limit.clamp(1, 500) as i64;
        let c = self.conn.lock().expect("db lock");
        let stats = c
            .query_row(
                "SELECT
                   COUNT(*),
                   SUM(CASE WHEN status_code >= 200 AND status_code < 400 THEN 1 ELSE 0 END),
                   SUM(CASE WHEN auth_status IN ('UNAUTHORIZED', 'FORBIDDEN') THEN 1 ELSE 0 END),
                   SUM(CASE WHEN auth_status = 'RATE_LIMITED' THEN 1 ELSE 0 END)
                 FROM access_logs",
                [],
                |r| {
                    Ok(LogStats {
                        total: r.get::<_, i64>(0).unwrap_or(0),
                        ok_count: r.get::<_, Option<i64>>(1)?.unwrap_or(0),
                        denied_count: r.get::<_, Option<i64>>(2)?.unwrap_or(0),
                        rate_limited_count: r.get::<_, Option<i64>>(3)?.unwrap_or(0),
                    })
                },
            )
            .unwrap_or(LogStats {
                total: 0,
                ok_count: 0,
                denied_count: 0,
                rate_limited_count: 0,
            });

        let status_pat = auth_filter
            .map(str::trim)
            .filter(|s| !s.is_empty() && *s != "ALL")
            .unwrap_or("%")
            .to_string();
        let search_pat = search
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{s}%"))
            .unwrap_or_else(|| "%".to_string());

        let mut stmt = match c.prepare(
            "SELECT id, ts, client_ip, country, method, path, action, auth_status, secret_name, status_code, latency_ms, user_agent
             FROM access_logs
             WHERE auth_status LIKE ?1
               AND (client_ip LIKE ?2 OR path LIKE ?2 OR secret_name LIKE ?2 OR action LIKE ?2)
             ORDER BY id DESC
             LIMIT ?3",
        ) {
            Ok(s) => s,
            Err(_) => return (Vec::new(), stats),
        };
        let rows = stmt.query_map(params![status_pat, search_pat, limit], |r| {
            Ok(AccessLog {
                id: r.get(0)?,
                ts: r.get(1)?,
                client_ip: r.get(2)?,
                country: r.get(3)?,
                method: r.get(4)?,
                path: r.get(5)?,
                action: r.get(6)?,
                auth_status: r.get(7)?,
                secret_name: r.get(8)?,
                status_code: r.get::<_, i64>(9)? as u16,
                latency_ms: r.get::<_, i64>(10)? as u64,
                user_agent: r.get(11)?,
            })
        });
        let list = match rows {
            Ok(iter) => iter.flatten().collect(),
            Err(_) => Vec::new(),
        };
        (list, stats)
    }

    pub fn clear_logs(&self) -> Result<(), String> {
        let c = self.conn.lock().expect("db lock");
        c.execute("DELETE FROM access_logs", [])
            .map_err(|e| format!("Gagal menghapus log: {e}"))?;
        Ok(())
    }
}
