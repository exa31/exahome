//! Thread-safe atomic JSON persistence for ExaHome (100% compatible with v1 data/store.json).

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use uuid::Uuid;

use crate::tuya::cloud::CloudDevice;
use crate::tuya::lan::ScannedDevice;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct MacroStep {
    pub button_id: String,
    #[serde(default = "default_delay")]
    pub delay_ms: u64,
}

fn default_delay() -> u64 {
    250
}

fn default_repeat() -> u32 {
    1
}

fn default_rf_freq() -> String {
    "0".to_string()
}

fn default_rf_times() -> u32 {
    6
}

fn default_kind() -> String {
    "ir".to_string()
}

fn default_color() -> String {
    "default".to_string()
}

fn default_columns() -> u8 {
    3
}

fn default_version() -> String {
    "3.3".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Device {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub ip: String,
    #[serde(default)]
    pub local_key: String,
    #[serde(default = "default_version")]
    pub version: String,
    #[serde(default)]
    pub product_key: String,
    #[serde(default)]
    pub control_type: u8,
    #[serde(default)]
    pub category: String,
    #[serde(default)]
    pub last_seen: String,
}

impl Device {
    pub fn to_api_json(&self) -> Value {
        let mut v = serde_json::to_value(self).unwrap_or_else(|_| json!({}));
        if let Some(obj) = v.as_object_mut() {
            obj.insert(
                "has_key".to_string(),
                Value::Bool(!self.local_key.trim().is_empty()),
            );
        }
        v
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Button {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default = "default_color")]
    pub color: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub code: String,
    #[serde(default = "default_repeat")]
    pub repeat: u32,
    #[serde(default = "default_rf_freq")]
    pub rf_freq: String,
    #[serde(default = "default_rf_times")]
    pub rf_times: u32,
    #[serde(default)]
    pub dp_id: String,
    #[serde(default)]
    pub dp_value: String,
    #[serde(default)]
    pub steps: Vec<MacroStep>,
    #[serde(default)]
    pub state_power: String,
    #[serde(default)]
    pub state_mode: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcState {
    pub temp: i32,
    pub mode: String,
    pub fan: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct HistoryEntry {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub power: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RemoteState {
    #[serde(default)]
    pub last_button_id: String,
    #[serde(default)]
    pub last_label: String,
    #[serde(default)]
    pub last_icon: String,
    #[serde(default)]
    pub power: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ac: Option<AcState>,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub history: Vec<HistoryEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Remote {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default)]
    pub device_id: String,
    #[serde(default = "default_columns")]
    pub columns: u8,
    #[serde(default)]
    pub ac_protocol: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub buttons: Vec<Button>,
    #[serde(default)]
    pub state: RemoteState,
    #[serde(default)]
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct StoreData {
    #[serde(default)]
    pub devices: Vec<Device>,
    #[serde(default)]
    pub remotes: Vec<Remote>,
}

#[derive(Debug, Clone, Serialize)]
pub struct TemplateSummary {
    pub key: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    pub columns: u8,
    pub button_count: usize,
}

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn new_id(prefix: &str) -> String {
    let raw = Uuid::new_v4().simple().to_string();
    format!("{prefix}_{}", &raw[..8])
}

fn normalize_button(mut b: Button) -> Button {
    if b.id.trim().is_empty() {
        b.id = new_id("btn");
    }
    b.label = b.label.trim().to_string();
    if b.label.is_empty() {
        b.label = "Tombol".to_string();
    }
    if !matches!(b.kind.as_str(), "ir" | "rf" | "dp" | "macro") {
        b.kind = "ir".to_string();
    }
    if !matches!(
        b.color.as_str(),
        "default" | "red" | "green" | "blue" | "amber" | "purple"
    ) {
        b.color = "default".to_string();
    }
    b.repeat = b.repeat.clamp(1, 10);
    b.rf_times = b.rf_times.clamp(1, 20);
    if !matches!(b.rf_freq.as_str(), "0" | "433" | "433.92" | "315") {
        b.rf_freq = "0".to_string();
    }
    let sp = b.state_power.trim().to_ascii_uppercase();
    b.state_power = match sp.as_str() {
        "ON" | "OFF" | "TOGGLE" => sp,
        _ => String::new(),
    };
    b
}

fn normalize_ac(ac: AcState) -> AcState {
    let mode = match ac.mode.trim().to_ascii_lowercase().as_str() {
        m @ ("cool" | "auto" | "dry" | "fan" | "heat") => m.to_string(),
        _ => "cool".to_string(),
    };
    let fan = match ac.fan.trim().to_ascii_lowercase().as_str() {
        f @ ("auto" | "low" | "med" | "high") => f.to_string(),
        _ => "auto".to_string(),
    };
    AcState {
        temp: ac.temp.clamp(17, 30),
        mode,
        fan,
    }
}

fn normalize_remote(mut r: Remote) -> Remote {
    r.columns = r.columns.clamp(1, 6);
    let acp = r.ac_protocol.trim().to_ascii_lowercase();
    r.ac_protocol = if acp == "midea" {
        "midea".to_string()
    } else {
        String::new()
    };
    r.buttons = r.buttons.into_iter().map(normalize_button).collect();
    r.state.power = match r.state.power.trim().to_ascii_uppercase().as_str() {
        "ON" => "ON".to_string(),
        "OFF" => "OFF".to_string(),
        _ => String::new(),
    };
    if let Some(ac) = r.state.ac.take() {
        r.state.ac = Some(normalize_ac(ac));
    }
    r.state.history.truncate(8);
    r
}

fn template_buttons(key: &str) -> (u8, &'static str, &'static str, &'static str, &'static str, Vec<Button>) {
    let mk = |label: &str, icon: &str, color: &str, kind: &str, sp: &str, sm: &str| Button {
        id: new_id("btn"),
        label: label.to_string(),
        icon: icon.to_string(),
        color: color.to_string(),
        kind: kind.to_string(),
        code: String::new(),
        repeat: 1,
        rf_freq: "0".to_string(),
        rf_times: 6,
        dp_id: String::new(),
        dp_value: String::new(),
        steps: Vec::new(),
        state_power: sp.to_string(),
        state_mode: sm.to_string(),
        notes: String::new(),
    };
    match key {
        "fan" => (
            3,
            "Kipas Angin",
            "Power, Speed, Swing, Timer, Mode.",
            "🌀",
            "",
            vec![
                mk("Power", "⏻", "red", "ir", "TOGGLE", ""),
                mk("Speed +", "▲", "blue", "ir", "", ""),
                mk("Speed -", "▼", "blue", "ir", "", ""),
                mk("Swing", "↔", "default", "ir", "", ""),
                mk("Mode", "✦", "purple", "ir", "", ""),
                mk("Timer", "⏱", "amber", "ir", "", ""),
            ],
        ),
        "led" => (
            3,
            "Lampu / LED Strip",
            "On/Off, Terang/Redup, dan pilihan warna dasar.",
            "💡",
            "",
            vec![
                mk("ON", "☀", "green", "ir", "ON", ""),
                mk("OFF", "⏻", "red", "ir", "OFF", ""),
                mk("Mode", "✦", "purple", "ir", "", ""),
                mk("Terang +", "+", "amber", "ir", "", ""),
                mk("Redup -", "−", "default", "ir", "", ""),
                mk("Warm", "●", "amber", "ir", "", "Warm"),
                mk("Cool", "●", "blue", "ir", "", "Cool"),
                mk("Merah", "●", "red", "ir", "", "Merah"),
                mk("Hijau", "●", "green", "ir", "", "Hijau"),
            ],
        ),
        "tv" => (
            3,
            "TV / STB / Audio",
            "Power, Volume, Channel, Navigasi arah, Mute, OK.",
            "📺",
            "",
            vec![
                mk("Power", "⏻", "red", "ir", "TOGGLE", ""),
                mk("Source", "⇄", "default", "ir", "", ""),
                mk("Mute", "🔇", "amber", "ir", "", ""),
                mk("Vol +", "🔊", "blue", "ir", "", ""),
                mk("Up", "▲", "default", "ir", "", ""),
                mk("CH +", "＋", "default", "ir", "", ""),
                mk("Left", "◀", "default", "ir", "", ""),
                mk("OK", "●", "green", "ir", "", ""),
                mk("Right", "▶", "default", "ir", "", ""),
                mk("Vol -", "🔉", "blue", "ir", "", ""),
                mk("Down", "▼", "default", "ir", "", ""),
                mk("CH -", "−", "default", "ir", "", ""),
                mk("Back", "↩", "default", "ir", "", ""),
                mk("Home", "⌂", "default", "ir", "", ""),
                mk("Menu", "☰", "default", "ir", "", ""),
            ],
        ),
        "ac" => (
            3,
            "AC",
            "Smart AC Midea (17°C–30°C ±1°C otomatis) + tombol tambahan.",
            "❄️",
            "midea",
            vec![
                mk("Swing", "↕", "default", "ir", "", ""),
                mk("LED", "💡", "amber", "ir", "", ""),
                mk("AI", "✦", "purple", "ir", "", ""),
            ],
        ),
        "rf_switch" => (
            3,
            "Remote RF 433/315MHz",
            "Tombol RF untuk saklar, kipas, gorden, atau stopkontak RF.",
            "📻",
            "",
            vec![
                mk("ON", "☀", "green", "rf", "ON", ""),
                mk("OFF", "⏻", "red", "rf", "OFF", ""),
                mk("Tombol A", "A", "blue", "rf", "", ""),
                mk("Tombol B", "B", "blue", "rf", "", ""),
                mk("Tombol C", "C", "amber", "rf", "", ""),
                mk("Tombol D", "D", "purple", "rf", "", ""),
            ],
        ),
        _ => (
            3,
            "Kosong",
            "Mulai dari kanvas kosong dan tambah tombol sendiri.",
            "🎛️",
            "",
            Vec::new(),
        ),
    }
}

pub fn templates() -> Vec<TemplateSummary> {
    let keys = ["empty", "fan", "led", "tv", "ac", "rf_switch"];
    keys.into_iter()
        .map(|k| {
            let (cols, label, desc, icon, _, btns) = template_buttons(k);
            TemplateSummary {
                key: k,
                label,
                description: desc,
                icon,
                columns: cols,
                button_count: btns.len(),
            }
        })
        .collect()
}

#[derive(Clone)]
pub struct Store {
    path: PathBuf,
    inner: Arc<RwLock<StoreData>>,
}

impl Store {
    pub fn open(data_dir: &Path) -> Result<Self, String> {
        fs::create_dir_all(data_dir).map_err(|e| format!("Gagal membuat folder data: {e}"))?;
        let path = data_dir.join("store.json");
        let data = if path.exists() {
            let raw = fs::read_to_string(&path)
                .map_err(|e| format!("Gagal membaca store.json: {e}"))?;
            let mut parsed: StoreData = serde_json::from_str(&raw)
                .map_err(|e| format!("Format store.json tidak valid: {e}"))?;
            parsed.remotes = parsed.remotes.into_iter().map(normalize_remote).collect();
            parsed
        } else {
            let empty = StoreData::default();
            Self::write_atomic(&path, &empty)?;
            empty
        };
        Ok(Self {
            path,
            inner: Arc::new(RwLock::new(data)),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn write_atomic(path: &Path, data: &StoreData) -> Result<(), String> {
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let tmp = dir.join(format!(".store-{}.tmp", Uuid::new_v4().simple()));
        let bytes = serde_json::to_vec_pretty(data).map_err(|e| e.to_string())?;
        {
            let mut f = fs::File::create(&tmp).map_err(|e| e.to_string())?;
            f.write_all(&bytes).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
        }
        fs::rename(&tmp, path).map_err(|e| {
            let _ = fs::remove_file(&tmp);
            e.to_string()
        })
    }

    pub fn snapshot(&self) -> StoreData {
        self.inner.read().expect("store lock").clone()
    }

    pub fn get_device(&self, dev_id: &str) -> Option<Device> {
        self.inner
            .read()
            .expect("store lock")
            .devices
            .iter()
            .find(|d| d.id == dev_id)
            .cloned()
    }

    pub fn upsert_device(&self, payload: &Value) -> Result<Device, String> {
        let mut guard = self.inner.write().expect("store lock");
        let dev_id = payload
            .get("id")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        if dev_id.is_empty() {
            return Err("Device ID wajib diisi.".to_string());
        }

        let out = if let Some(existing) = guard.devices.iter_mut().find(|d| d.id == dev_id) {
            if let Some(v) = payload.get("name").and_then(Value::as_str) {
                existing.name = v.trim().to_string();
            }
            if let Some(v) = payload.get("ip").and_then(Value::as_str) {
                existing.ip = v.trim().to_string();
            }
            if let Some(v) = payload.get("version").and_then(Value::as_str) {
                existing.version = v.trim().to_string();
            }
            if let Some(v) = payload.get("product_key").and_then(Value::as_str) {
                existing.product_key = v.trim().to_string();
            }
            if let Some(v) = payload.get("category").and_then(Value::as_str) {
                existing.category = v.trim().to_string();
            }
            if let Some(v) = payload.get("local_key").and_then(Value::as_str) {
                existing.local_key = v.trim().to_string();
            }
            if let Some(ct) = payload.get("control_type").and_then(Value::as_u64) {
                existing.control_type = if ct <= 2 { ct as u8 } else { 0 };
            }
            existing.last_seen = now_iso();
            existing.clone()
        } else {
            let ip = payload
                .get("ip")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string();
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| {
                    let short = if ip.is_empty() {
                        &dev_id[..dev_id.len().min(6)]
                    } else {
                        &ip
                    };
                    format!("Tuya Device ({short})")
                });
            let ct = payload
                .get("control_type")
                .and_then(Value::as_u64)
                .filter(|&c| c <= 2)
                .unwrap_or(0) as u8;
            let dev = Device {
                id: dev_id,
                name,
                ip,
                local_key: payload
                    .get("local_key")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string(),
                version: payload
                    .get("version")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or("3.3")
                    .to_string(),
                product_key: payload
                    .get("product_key")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string(),
                control_type: ct,
                category: payload
                    .get("category")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .to_string(),
                last_seen: now_iso(),
            };
            guard.devices.push(dev.clone());
            dev
        };

        Self::write_atomic(&self.path, &guard)?;
        Ok(out)
    }

    pub fn delete_device(&self, dev_id: &str) -> Result<bool, String> {
        let mut guard = self.inner.write().expect("store lock");
        let before = guard.devices.len();
        guard.devices.retain(|d| d.id != dev_id);
        if guard.devices.len() == before {
            return Ok(false);
        }
        Self::write_atomic(&self.path, &guard)?;
        Ok(true)
    }

    pub fn merge_scanned_devices(&self, scanned: &[ScannedDevice]) -> Result<Vec<Device>, String> {
        let mut guard = self.inner.write().expect("store lock");
        let now = now_iso();
        for item in scanned {
            if let Some(existing) = guard.devices.iter_mut().find(|d| d.id == item.id) {
                if !item.ip.is_empty() {
                    existing.ip = item.ip.clone();
                }
                if !item.version.is_empty() {
                    existing.version = item.version.clone();
                }
                if !item.product_key.is_empty() && existing.product_key.is_empty() {
                    existing.product_key = item.product_key.clone();
                }
                existing.last_seen = now.clone();
            } else {
                guard.devices.push(Device {
                    id: item.id.clone(),
                    name: format!("Tuya Device ({})", item.ip),
                    ip: item.ip.clone(),
                    local_key: String::new(),
                    version: item.version.clone(),
                    product_key: item.product_key.clone(),
                    control_type: 0,
                    category: String::new(),
                    last_seen: now.clone(),
                });
            }
        }
        Self::write_atomic(&self.path, &guard)?;
        Ok(guard.devices.clone())
    }

    pub fn merge_cloud_devices(&self, cloud: &[CloudDevice]) -> Result<Vec<Device>, String> {
        let mut guard = self.inner.write().expect("store lock");
        let now = now_iso();
        for item in cloud {
            if let Some(existing) = guard.devices.iter_mut().find(|d| d.id == item.id) {
                if !item.local_key.is_empty() {
                    existing.local_key = item.local_key.clone();
                }
                if !item.name.is_empty() {
                    existing.name = item.name.clone();
                }
                if !item.product_key.is_empty() {
                    existing.product_key = item.product_key.clone();
                }
                if !item.category.is_empty() {
                    existing.category = item.category.clone();
                }
                if !item.ip.is_empty() && existing.ip.is_empty() {
                    existing.ip = item.ip.clone();
                }
                existing.last_seen = now.clone();
            } else {
                guard.devices.push(Device {
                    id: item.id.clone(),
                    name: item.name.clone(),
                    ip: item.ip.clone(),
                    local_key: item.local_key.clone(),
                    version: "3.3".to_string(),
                    product_key: item.product_key.clone(),
                    control_type: 0,
                    category: item.category.clone(),
                    last_seen: now.clone(),
                });
            }
        }
        Self::write_atomic(&self.path, &guard)?;
        Ok(guard.devices.clone())
    }

    pub fn get_remote(&self, rem_id: &str) -> Option<Remote> {
        self.inner
            .read()
            .expect("store lock")
            .remotes
            .iter()
            .find(|r| r.id == rem_id)
            .cloned()
    }

    pub fn create_remote(&self, payload: &Value) -> Result<Remote, String> {
        let mut guard = self.inner.write().expect("store lock");
        let tpl_key = payload
            .get("template")
            .and_then(Value::as_str)
            .unwrap_or("empty");
        let (tpl_cols, tpl_label, _, tpl_icon, tpl_ac, tpl_buttons) = template_buttons(tpl_key);

        let name = payload
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(tpl_label)
            .to_string();
        let icon = payload
            .get("icon")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(tpl_icon)
            .to_string();
        let device_id = payload
            .get("device_id")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or_else(|| guard.devices.first().map(|d| d.id.clone()))
            .unwrap_or_default();
        let columns = payload
            .get("columns")
            .and_then(Value::as_u64)
            .map(|c| (c as u8).clamp(1, 6))
            .unwrap_or(tpl_cols);
        let ac_protocol = payload
            .get("ac_protocol")
            .and_then(Value::as_str)
            .unwrap_or(tpl_ac)
            .trim()
            .to_ascii_lowercase();
        let remote = normalize_remote(Remote {
            id: new_id("rem"),
            name,
            icon,
            device_id,
            columns,
            ac_protocol,
            notes: payload
                .get("notes")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .to_string(),
            buttons: tpl_buttons,
            state: RemoteState::default(),
            created_at: now_iso(),
        });
        guard.remotes.push(remote.clone());
        Self::write_atomic(&self.path, &guard)?;
        Ok(remote)
    }

    pub fn update_remote(&self, rem_id: &str, payload: &Value) -> Result<Option<Remote>, String> {
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(None);
        };
        if let Some(v) = payload.get("name").and_then(Value::as_str) {
            let t = v.trim();
            if !t.is_empty() {
                rem.name = t.to_string();
            }
        }
        if let Some(v) = payload.get("icon").and_then(Value::as_str) {
            rem.icon = v.trim().to_string();
        }
        if let Some(v) = payload.get("device_id").and_then(Value::as_str) {
            rem.device_id = v.trim().to_string();
        }
        if let Some(v) = payload.get("notes").and_then(Value::as_str) {
            rem.notes = v.trim().to_string();
        }
        if let Some(v) = payload.get("ac_protocol").and_then(Value::as_str) {
            let acp = v.trim().to_ascii_lowercase();
            rem.ac_protocol = if acp == "midea" {
                "midea".to_string()
            } else {
                String::new()
            };
        }
        if let Some(c) = payload.get("columns").and_then(Value::as_u64) {
            rem.columns = (c as u8).clamp(1, 6);
        }
        let cloned = rem.clone();
        Self::write_atomic(&self.path, &guard)?;
        Ok(Some(cloned))
    }

    pub fn delete_remote(&self, rem_id: &str) -> Result<bool, String> {
        let mut guard = self.inner.write().expect("store lock");
        let before = guard.remotes.len();
        guard.remotes.retain(|r| r.id != rem_id);
        if guard.remotes.len() == before {
            return Ok(false);
        }
        Self::write_atomic(&self.path, &guard)?;
        Ok(true)
    }

    pub fn upsert_button(
        &self,
        rem_id: &str,
        payload: &Value,
        btn_id: Option<&str>,
    ) -> Result<Option<Button>, String> {
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(None);
        };
        let target_id = btn_id
            .map(str::to_string)
            .or_else(|| {
                payload
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            });

        let saved = if let Some(tid) = target_id.clone() {
            if let Some(existing) = rem.buttons.iter_mut().find(|b| b.id == tid) {
                let mut merged = serde_json::to_value(&*existing).unwrap_or_else(|_| json!({}));
                if let (Some(base), Some(patch)) = (merged.as_object_mut(), payload.as_object()) {
                    for (k, v) in patch {
                        if !v.is_null() {
                            base.insert(k.clone(), v.clone());
                        }
                    }
                    base.insert("id".to_string(), Value::String(tid));
                }
                let updated = normalize_button(
                    serde_json::from_value(merged).map_err(|e| format!("Tombol tidak valid: {e}"))?,
                );
                *existing = updated.clone();
                updated
            } else {
                let mut obj = payload.clone();
                if let Some(m) = obj.as_object_mut() {
                    m.insert("id".to_string(), Value::String(tid));
                }
                let created = normalize_button(
                    serde_json::from_value(obj).map_err(|e| format!("Tombol tidak valid: {e}"))?,
                );
                rem.buttons.push(created.clone());
                created
            }
        } else {
            let created = normalize_button(
                serde_json::from_value(payload.clone())
                    .map_err(|e| format!("Tombol tidak valid: {e}"))?,
            );
            rem.buttons.push(created.clone());
            created
        };

        Self::write_atomic(&self.path, &guard)?;
        Ok(Some(saved))
    }

    pub fn delete_button(&self, rem_id: &str, btn_id: &str) -> Result<bool, String> {
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(false);
        };
        let before = rem.buttons.len();
        rem.buttons.retain(|b| b.id != btn_id);
        if rem.buttons.len() == before {
            return Ok(false);
        }
        Self::write_atomic(&self.path, &guard)?;
        Ok(true)
    }

    pub fn record_remote_press(
        &self,
        rem_id: &str,
        btn_id: &str,
    ) -> Result<Option<RemoteState>, String> {
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(None);
        };
        let Some(btn) = rem.buttons.iter().find(|b| b.id == btn_id).cloned() else {
            return Ok(None);
        };
        let now = now_iso();
        rem.state.last_button_id = btn.id;
        rem.state.last_label = btn.label;
        rem.state.last_icon = btn.icon;
        match btn.state_power.as_str() {
            "ON" => rem.state.power = "ON".to_string(),
            "OFF" => rem.state.power = "OFF".to_string(),
            "TOGGLE" => {
                rem.state.power = if rem.state.power == "ON" {
                    "OFF".to_string()
                } else {
                    "ON".to_string()
                }
            }
            _ => {}
        }
        if !btn.state_mode.is_empty() {
            rem.state.mode = btn.state_mode;
        }
        rem.state.updated_at = now.clone();
        rem.state.source = "press".to_string();
        rem.state.history.insert(
            0,
            HistoryEntry {
                label: rem.state.last_label.clone(),
                icon: rem.state.last_icon.clone(),
                power: rem.state.power.clone(),
                mode: rem.state.mode.clone(),
                source: "press".to_string(),
                at: now,
            },
        );
        rem.state.history.truncate(8);
        let cloned = rem.state.clone();
        Self::write_atomic(&self.path, &guard)?;
        Ok(Some(cloned))
    }

    pub fn sync_remote_state(
        &self,
        rem_id: &str,
        payload: &Value,
    ) -> Result<Option<RemoteState>, String> {
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(None);
        };
        if payload.get("clear").and_then(Value::as_bool) == Some(true) {
            rem.state = RemoteState::default();
            let cloned = rem.state.clone();
            Self::write_atomic(&self.path, &guard)?;
            return Ok(Some(cloned));
        }
        if let Some(p) = payload.get("power").and_then(Value::as_str) {
            let up = p.trim().to_ascii_uppercase();
            rem.state.power = match up.as_str() {
                "ON" => "ON".to_string(),
                "OFF" => "OFF".to_string(),
                _ => String::new(),
            };
        }
        if let Some(m) = payload.get("mode").and_then(Value::as_str) {
            rem.state.mode = m.trim().to_string();
        }
        if let Some(btn_id) = payload.get("button_id").and_then(Value::as_str) {
            let tid = btn_id.trim();
            if tid.is_empty() {
                rem.state.last_button_id.clear();
            } else if let Some(b) = rem.buttons.iter().find(|b| b.id == tid) {
                rem.state.last_button_id = b.id.clone();
                rem.state.last_label = b.label.clone();
                rem.state.last_icon = b.icon.clone();
            }
        }
        let now = now_iso();
        rem.state.updated_at = now.clone();
        rem.state.source = "sync".to_string();
        rem.state.history.insert(
            0,
            HistoryEntry {
                label: if rem.state.last_label.is_empty() {
                    "Sync manual".to_string()
                } else {
                    rem.state.last_label.clone()
                },
                icon: if rem.state.last_icon.is_empty() {
                    "🔄".to_string()
                } else {
                    rem.state.last_icon.clone()
                },
                power: rem.state.power.clone(),
                mode: rem.state.mode.clone(),
                source: "sync".to_string(),
                at: now,
            },
        );
        rem.state.history.truncate(8);
        let cloned = rem.state.clone();
        Self::write_atomic(&self.path, &guard)?;
        Ok(Some(cloned))
    }

    pub fn record_ac_state(
        &self,
        rem_id: &str,
        power: bool,
        temp: i32,
        mode: &str,
        fan: &str,
    ) -> Result<Option<RemoteState>, String> {
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(None);
        };
        let ac = normalize_ac(AcState {
            temp,
            mode: mode.to_string(),
            fan: fan.to_string(),
        });
        let now = now_iso();
        if power {
            let cap = |s: &str| {
                let mut ch = s.chars();
                match ch.next() {
                    None => String::new(),
                    Some(c) => c.to_uppercase().collect::<String>() + ch.as_str(),
                }
            };
            let label = if ac.mode == "fan" {
                format!("Fan • {}", cap(&ac.fan))
            } else {
                format!("{} {}°C • {}", cap(&ac.mode), ac.temp, cap(&ac.fan))
            };
            rem.state.power = "ON".to_string();
            rem.state.mode = label.clone();
            rem.state.last_label = label;
            rem.state.last_icon = "❄️".to_string();
        } else {
            rem.state.power = "OFF".to_string();
            rem.state.mode = "OFF".to_string();
            rem.state.last_label = "AC OFF".to_string();
            rem.state.last_icon = "⏻".to_string();
        }
        rem.state.last_button_id.clear();
        rem.state.ac = Some(ac);
        rem.state.updated_at = now.clone();
        rem.state.source = "press".to_string();
        rem.state.history.insert(
            0,
            HistoryEntry {
                label: rem.state.last_label.clone(),
                icon: rem.state.last_icon.clone(),
                power: rem.state.power.clone(),
                mode: rem.state.mode.clone(),
                source: "press".to_string(),
                at: now,
            },
        );
        rem.state.history.truncate(8);
        let cloned = rem.state.clone();
        Self::write_atomic(&self.path, &guard)?;
        Ok(Some(cloned))
    }

    pub fn export_remotes(&self) -> Value {
        let guard = self.inner.read().expect("store lock");
        json!({
            "app": "ExaHome",
            "version": 2,
            "exported_at": now_iso(),
            "remotes": guard.remotes,
        })
    }

    pub fn import_remotes(&self, payload: &Value, replace: bool) -> Result<Vec<Remote>, String> {
        let raw_remotes = payload
            .get("remotes")
            .and_then(Value::as_array)
            .ok_or_else(|| "Format JSON tidak valid: field 'remotes' harus berupa array.".to_string())?;
        let mut guard = self.inner.write().expect("store lock");
        let default_dev = guard
            .devices
            .first()
            .map(|d| d.id.clone())
            .unwrap_or_default();
        if replace {
            guard.remotes.clear();
        }
        let mut existing_ids: HashMap<String, ()> = guard
            .remotes
            .iter()
            .map(|r| (r.id.clone(), ()))
            .collect();
        for item in raw_remotes {
            let Ok(mut rem) = serde_json::from_value::<Remote>(item.clone()) else {
                continue;
            };
            if rem.id.trim().is_empty() || existing_ids.contains_key(&rem.id) {
                rem.id = new_id("rem");
            }
            existing_ids.insert(rem.id.clone(), ());
            if rem.device_id.trim().is_empty() {
                rem.device_id = default_dev.clone();
            }
            if rem.created_at.trim().is_empty() {
                rem.created_at = now_iso();
            }
            guard.remotes.push(normalize_remote(rem));
        }
        Self::write_atomic(&self.path, &guard)?;
        Ok(guard.remotes.clone())
    }
}
