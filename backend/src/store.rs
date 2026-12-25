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

fn default_span() -> u8 {
    1
}

pub const DEFAULT_LAYOUT: &[&str] = &["status", "ac", "buttons", "history"];

fn default_layout() -> Vec<String> {
    DEFAULT_LAYOUT.iter().map(|s| s.to_string()).collect()
}

fn default_version() -> String {
    "3.3".to_string()
}

fn slugify_key(raw: &str) -> String {
    let mut out = String::new();
    let mut prev_us = false;
    for ch in raw.trim().to_ascii_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_us = false;
        } else if !prev_us && !out.is_empty() {
            out.push('_');
            prev_us = true;
        }
    }
    out.trim_matches('_').to_string()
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
    pub signal_mode: String,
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
    pub state_type: String,
    #[serde(default)]
    pub state_key: String,
    #[serde(default)]
    pub state_label: String,
    #[serde(default)]
    pub state_value: String,
    #[serde(default)]
    pub state_default: String,
    #[serde(default)]
    pub state_options: Vec<String>,
    #[serde(default)]
    pub state_min: i32,
    #[serde(default)]
    pub state_max: i32,
    #[serde(default)]
    pub state_step: i32,
    #[serde(default)]
    pub state_unit: String,
    #[serde(default = "default_span")]
    pub span: u8,
    #[serde(default)]
    pub require_state_key: String,
    #[serde(default)]
    pub require_state_value: String,
    #[serde(default)]
    pub require_state_always: bool,
    #[serde(default)]
    pub reset_on_power_off: Option<bool>,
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
    pub values: HashMap<String, String>,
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
    pub state_codes: HashMap<String, HashMap<String, String>>,
    #[serde(default = "default_layout")]
    pub layout: Vec<String>,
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

fn infer_button_state_defaults(b: &mut Button) {
    let lbl = b.label.trim().to_ascii_lowercase();
    let set_toggle = |b: &mut Button, key: &str, label: &str, def: &str| {
        b.state_type = "toggle".to_string();
        if b.state_key.is_empty() {
            b.state_key = key.to_string();
        }
        if b.state_label.is_empty() {
            b.state_label = label.to_string();
        }
        if b.state_default.is_empty() {
            b.state_default = def.to_string();
        }
    };
    let set_step = |b: &mut Button, key: &str, label: &str, min: i32, max: i32, step: i32, unit: &str, def: &str| {
        b.state_type = "step".to_string();
        if b.state_key.is_empty() {
            b.state_key = key.to_string();
        }
        if b.state_label.is_empty() {
            b.state_label = label.to_string();
        }
        if b.state_max <= b.state_min {
            b.state_min = min;
            b.state_max = max;
        }
        if b.state_step == 0 {
            b.state_step = step;
        }
        if b.state_unit.is_empty() {
            b.state_unit = unit.to_string();
        }
        if b.state_default.is_empty() {
            b.state_default = def.to_string();
        }
    };
    let set_value = |b: &mut Button, key: &str, label: &str, val: &str, def: &str| {
        b.state_type = "value".to_string();
        if b.state_key.is_empty() {
            b.state_key = key.to_string();
        }
        if b.state_label.is_empty() {
            b.state_label = label.to_string();
        }
        if b.state_value.is_empty() {
            b.state_value = val.to_string();
        }
        if b.state_default.is_empty() {
            b.state_default = def.to_string();
        }
    };
    let set_cycle = |b: &mut Button, key: &str, label: &str, opts: &[&str], def: &str| {
        b.state_type = "cycle".to_string();
        if b.state_key.is_empty() {
            b.state_key = key.to_string();
        }
        if b.state_label.is_empty() {
            b.state_label = label.to_string();
        }
        if b.state_options.is_empty() {
            b.state_options = opts.iter().map(|s| s.to_string()).collect();
        }
        if b.state_default.is_empty() {
            b.state_default = def.to_string();
        }
    };

    if matches!(lbl.as_str(), "on / off" | "on/off" | "power" | "play/pause") {
        if lbl == "play/pause" {
            set_toggle(b, "playback", "Playback", "Pause");
        } else {
            set_toggle(b, "power", "Power", "OFF");
            if b.state_power.is_empty() {
                b.state_power = "TOGGLE".to_string();
            }
        }
        return;
    }
    if lbl == "on" {
        set_value(b, "power", "Power", "ON", "OFF");
        if b.state_power.is_empty() {
            b.state_power = "ON".to_string();
        }
        return;
    }
    if lbl == "off" {
        set_value(b, "power", "Power", "OFF", "OFF");
        if b.state_power.is_empty() {
            b.state_power = "OFF".to_string();
        }
        return;
    }
    if matches!(
        lbl.as_str(),
        "ai" | "led" | "swing" | "sleep" | "turbo" | "mute" | "ionizer" | "child lock" | "eco"
    ) {
        let key = slugify_key(&lbl);
        let def = if lbl == "led" { "ON" } else { "OFF" };
        set_toggle(b, &key, &b.label.clone(), def);
        return;
    }
    if matches!(lbl.as_str(), "suhu +" | "temp +") {
        set_step(b, "temp", "Suhu", 17, 30, 1, "°C", "25");
        return;
    }
    if matches!(lbl.as_str(), "suhu -" | "temp -") {
        set_step(b, "temp", "Suhu", 17, 30, -1, "°C", "25");
        return;
    }
    if matches!(lbl.as_str(), "terang +" | "bright +") {
        set_step(b, "brightness", "Kecerahan", 0, 100, 20, "%", "80");
        return;
    }
    if matches!(lbl.as_str(), "redup -" | "bright -") {
        set_step(b, "brightness", "Kecerahan", 0, 100, -20, "%", "80");
        return;
    }
    if lbl == "speed +" {
        set_step(b, "speed", "Speed", 1, 5, 1, "Lvl", "1");
        return;
    }
    if lbl == "speed -" {
        set_step(b, "speed", "Speed", 1, 5, -1, "Lvl", "1");
        return;
    }
    if lbl == "vol +" {
        set_step(b, "volume", "Volume", 0, 100, 5, "%", "30");
        return;
    }
    if lbl == "vol -" {
        set_step(b, "volume", "Volume", 0, 100, -5, "%", "30");
        return;
    }
    if matches!(
        lbl.as_str(),
        "warm" | "cool" | "merah" | "hijau" | "biru" | "ungu" | "putih" | "kuning" | "cyan" | "red" | "green" | "blue"
    ) {
        set_value(b, "color", "Warna", &b.label.clone(), "Warm");
        return;
    }
    if lbl == "fan" {
        set_cycle(b, "fan", "Fan", &["Auto", "Low", "Med", "High"], "Auto");
        return;
    }
    if matches!(lbl.as_str(), "mode" | "speed / mode" | "mode lampu" | "mode angin") {
        set_cycle(b, "mode", "Mode", &["Auto", "Normal", "Eco", "Turbo"], "Auto");
        return;
    }
    if lbl == "timer" {
        set_cycle(b, "timer", "Timer", &["OFF", "1 Jam", "2 Jam", "4 Jam", "8 Jam"], "OFF");
        return;
    }
    if matches!(lbl.as_str(), "source" | "input") {
        set_cycle(b, "source", "Source", &["HDMI 1", "HDMI 2", "AV", "BT"], "HDMI 1");
        return;
    }
    if lbl == "eq" {
        set_cycle(b, "eq", "EQ", &["Flat", "Bass", "Movie", "Music"], "Flat");
        return;
    }
    if lbl == "buka" {
        set_value(b, "curtain", "Gorden", "Terbuka", "Tertutup");
        return;
    }
    if lbl == "tutup" {
        set_value(b, "curtain", "Gorden", "Tertutup", "Tertutup");
        return;
    }
    if lbl == "stop" {
        set_value(b, "curtain", "Gorden", "Berhenti", "Tertutup");
        return;
    }

    b.state_type = "none".to_string();
}

fn should_default_reset_on_power_off(key: &str) -> bool {
    matches!(key, "ai" | "sleep" | "turbo" | "eco" | "timer")
}

fn apply_power_off_resets(rem: &mut Remote, skip_keys: Option<&serde_json::Map<String, Value>>) {
    let resets: Vec<(String, String)> = rem
        .buttons
        .iter()
        .filter(|b| {
            b.reset_on_power_off == Some(true)
                && b.state_type != "none"
                && !b.state_key.is_empty()
                && !b.state_key.eq_ignore_ascii_case("power")
        })
        .map(|b| {
            let def = b.state_default.trim();
            (
                b.state_key.clone(),
                if def.is_empty() {
                    "OFF".to_string()
                } else {
                    def.to_string()
                },
            )
        })
        .collect();

    for (key, default_val) in resets {
        if let Some(skips) = skip_keys {
            if skips.keys().any(|k| slugify_key(k) == key) {
                continue;
            }
        }
        rem.state.values.insert(key, default_val);
    }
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
    b.signal_mode = match b.signal_mode.trim().to_ascii_lowercase().as_str() {
        sm @ ("pure" | "per_state" | "protocol") => sm.to_string(),
        _ => String::new(),
    };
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
    b.span = b.span.clamp(1, 2);
    b.require_state_key = slugify_key(&b.require_state_key);
    b.require_state_value = b.require_state_value.trim().to_string();
    if b.require_state_always {
        b.require_state_key.clear();
        b.require_state_value.clear();
    } else if !b.require_state_key.is_empty() && b.require_state_value.is_empty() {
        b.require_state_value = "ON".to_string();
    }
    b.state_type = b.state_type.trim().to_ascii_lowercase();
    if b.state_type.is_empty() {
        infer_button_state_defaults(&mut b);
    } else if !matches!(
        b.state_type.as_str(),
        "none" | "toggle" | "cycle" | "value" | "step"
    ) {
        b.state_type = "none".to_string();
    }
    b.state_options = b
        .state_options
        .into_iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if b.state_type != "none" {
        if b.state_key.trim().is_empty() {
            let slug = slugify_key(&b.label);
            b.state_key = if slug.is_empty() { b.id.clone() } else { slug };
        } else {
            b.state_key = slugify_key(&b.state_key);
        }
        if b.state_label.trim().is_empty() {
            b.state_label = b.label.clone();
        }
        if b.state_type == "toggle" && b.state_default.trim().is_empty() {
            b.state_default = "OFF".to_string();
        }
        if b.state_type == "cycle" && b.state_default.trim().is_empty() {
            b.state_default = b.state_options.first().cloned().unwrap_or_default();
        }
        if b.state_type == "step" {
            if b.state_max <= b.state_min {
                b.state_min = 0;
                b.state_max = 100;
            }
            if b.state_step == 0 {
                b.state_step = 1;
            }
        }
    }
    if !b.state_key.is_empty()
        && !b.state_key.eq_ignore_ascii_case("power")
        && b.state_power == "TOGGLE"
    {
        b.state_power.clear();
    }
    if b.reset_on_power_off.is_none() {
        b.reset_on_power_off = Some(
            b.state_type != "none" && should_default_reset_on_power_off(&b.state_key),
        );
    }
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
        temp: ac.temp.clamp(16, 30),
        mode,
        fan,
    }
}

fn sanitize_layout(raw: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for item in raw {
        let key = item.trim().to_ascii_lowercase();
        if DEFAULT_LAYOUT.contains(&key.as_str()) && !out.contains(&key) {
            out.push(key);
        }
    }
    for &sec in DEFAULT_LAYOUT {
        if !out.iter().any(|x| x == sec) {
            out.push(sec.to_string());
        }
    }
    out
}

pub fn is_power_button(b: &Button) -> bool {
    let key = b.state_key.trim();
    key.eq_ignore_ascii_case("power")
        || (key.is_empty() && matches!(b.state_power.as_str(), "ON" | "OFF" | "TOGGLE"))
}

pub fn is_protocol_capable_button(rem: &Remote, btn: &Button) -> bool {
    crate::ac_protocol::is_known_protocol(&rem.ac_protocol)
        && btn.kind == "ir"
        && (is_power_button(btn)
            || matches!(
                btn.state_key.trim().to_ascii_lowercase().as_str(),
                "temp" | "mode" | "fan"
            ))
}

pub fn effective_signal_mode(rem: &Remote, btn: &Button) -> &'static str {
    if !matches!(btn.kind.as_str(), "ir" | "rf") {
        return "pure";
    }
    match btn.signal_mode.trim().to_ascii_lowercase().as_str() {
        "pure" => "pure",
        "per_state" => "per_state",
        "protocol" => {
            if is_protocol_capable_button(rem, btn) {
                "protocol"
            } else {
                "pure"
            }
        }
        _ => {
            let key = if is_power_button(btn) {
                "power".to_string()
            } else {
                btn.state_key.trim().to_ascii_lowercase()
            };
            if !key.is_empty()
                && rem
                    .state_codes
                    .iter()
                    .any(|(k, m)| k.eq_ignore_ascii_case(&key) && !m.is_empty())
            {
                "per_state"
            } else if is_protocol_capable_button(rem, btn) {
                "protocol"
            } else {
                "pure"
            }
        }
    }
}

pub fn is_midea_dynamic_button(rem: &Remote, btn: &Button) -> bool {
    effective_signal_mode(rem, btn) == "protocol"
}

pub fn recorded_numeric_slots(rem: &Remote, state_key: &str) -> Vec<i32> {
    let mut nums: Vec<i32> = rem
        .state_codes
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(state_key))
        .map(|(_, m)| {
            m.iter()
                .filter(|(_, code)| !code.trim().is_empty())
                .filter_map(|(val, _)| val.trim().parse::<i32>().ok())
                .collect()
        })
        .unwrap_or_default();
    nums.sort_unstable();
    nums.dedup();
    nums
}

pub fn lookup_state_code<'a>(rem: &'a Remote, state_key: &str, value_key: &str) -> Option<&'a str> {
    let map = rem
        .state_codes
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(state_key))
        .map(|(_, m)| m)?;
    map.iter()
        .find(|(vk, code)| vk.eq_ignore_ascii_case(value_key.trim()) && !code.trim().is_empty())
        .map(|(_, code)| code.trim())
}

pub fn compute_next_per_state_target(rem: &Remote, btn: &Button) -> Result<String, String> {
    let key = if is_power_button(btn) {
        "power".to_string()
    } else {
        btn.state_key.trim().to_ascii_lowercase()
    };
    if key.is_empty() {
        return Err(format!(
            "Tombol '{}' mode Per-State belum punya State Key.",
            btn.label
        ));
    }
    let cur = resolve_state_value(rem, &key);
    match btn.state_type.as_str() {
        "toggle" => {
            if key == "power" {
                if btn.state_power == "ON" {
                    Ok("ON".to_string())
                } else if btn.state_power == "OFF" {
                    Ok("OFF".to_string())
                } else if cur.eq_ignore_ascii_case("ON") {
                    Ok("OFF".to_string())
                } else {
                    Ok("ON".to_string())
                }
            } else if cur.eq_ignore_ascii_case("ON") {
                Ok("OFF".to_string())
            } else if cur.eq_ignore_ascii_case("Play") {
                Ok("Pause".to_string())
            } else if cur.eq_ignore_ascii_case("Pause") {
                Ok("Play".to_string())
            } else {
                Ok("ON".to_string())
            }
        }
        "value" => {
            if btn.state_value.trim().is_empty() {
                Ok(btn.label.clone())
            } else {
                Ok(btn.state_value.trim().to_string())
            }
        }
        "cycle" => {
            let mut candidates: Vec<String> = btn
                .state_options
                .iter()
                .filter(|opt| lookup_state_code(rem, &key, opt).is_some())
                .cloned()
                .collect();
            if candidates.is_empty() {
                if !btn.state_options.is_empty() {
                    candidates = btn.state_options.clone();
                } else if let Some(map) = rem
                    .state_codes
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(&key))
                    .map(|(_, m)| m)
                {
                    let mut keys: Vec<String> = map
                        .iter()
                        .filter(|(_, c)| !c.trim().is_empty())
                        .map(|(k, _)| k.clone())
                        .collect();
                    keys.sort();
                    candidates = keys;
                }
            }
            if candidates.is_empty() {
                return Err(format!(
                    "Tombol '{}' mode Per-State belum punya slot terekam. Buka Atur & Rekam → Slot Per-State atau ubah ke Pure (1 Kode).",
                    btn.label
                ));
            }
            if let Some(idx) = candidates.iter().position(|o| o.eq_ignore_ascii_case(&cur)) {
                Ok(candidates[(idx + 1) % candidates.len()].clone())
            } else {
                Ok(candidates[0].clone())
            }
        }
        "step" => {
            let step = if btn.state_step == 0 { 1 } else { btn.state_step };
            let cur_num = cur
                .parse::<i32>()
                .or_else(|_| btn.state_default.parse::<i32>())
                .unwrap_or(btn.state_min);
            let slots = recorded_numeric_slots(rem, &key);
            if !slots.is_empty() {
                if step >= 0 {
                    if let Some(next) = slots.iter().copied().find(|&s| s > cur_num) {
                        Ok(next.to_string())
                    } else {
                        Err(format!(
                            "Sudah di batas maksimum terekam ({}{}).",
                            slots.last().unwrap(),
                            btn.state_unit
                        ))
                    }
                } else if let Some(prev) = slots.iter().copied().rev().find(|&s| s < cur_num) {
                    Ok(prev.to_string())
                } else {
                    Err(format!(
                        "Sudah di batas minimum terekam ({}{}).",
                        slots.first().unwrap(),
                        btn.state_unit
                    ))
                }
            } else {
                let min_v = btn.state_min;
                let max_v = if btn.state_max > min_v {
                    btn.state_max
                } else {
                    min_v + 100
                };
                Ok((cur_num + step).clamp(min_v, max_v).to_string())
            }
        }
        _ => {
            if !cur.trim().is_empty() {
                Ok(cur)
            } else {
                Ok(btn.label.clone())
            }
        }
    }
}

pub fn resolve_ac_state(rem: &Remote) -> AcState {
    if let Some(ac) = &rem.state.ac {
        let (min_t, max_t) = crate::ac_protocol::protocol_temp_bounds(&rem.ac_protocol);
        let mut out = normalize_ac(ac.clone());
        out.temp = out.temp.clamp(min_t, max_t);
        return out;
    }
    let (min_t, max_t) = crate::ac_protocol::protocol_temp_bounds(&rem.ac_protocol);
    let temp = rem
        .state
        .values
        .get("temp")
        .and_then(|s| s.parse::<i32>().ok())
        .unwrap_or(25)
        .clamp(min_t, max_t);
    let mode = rem
        .state
        .values
        .get("mode")
        .cloned()
        .unwrap_or_else(|| "cool".to_string());
    let fan = rem
        .state
        .values
        .get("fan")
        .cloned()
        .unwrap_or_else(|| "auto".to_string());
    normalize_ac(AcState { temp, mode, fan })
}

pub fn resolve_midea_ac_state(rem: &Remote) -> AcState {
    resolve_ac_state(rem)
}

pub fn compute_next_ac_for_button(rem: &Remote, btn: &Button) -> (bool, AcState) {
    let (min_proto, max_proto) = crate::ac_protocol::protocol_temp_bounds(&rem.ac_protocol);
    let mut ac = resolve_ac_state(rem);
    let cur_on = resolve_state_value(rem, "power").eq_ignore_ascii_case("ON");

    if is_power_button(btn) {
        let next_power = if btn.state_power == "ON"
            || (btn.state_type == "value" && btn.state_value.eq_ignore_ascii_case("ON"))
        {
            true
        } else if btn.state_power == "OFF"
            || (btn.state_type == "value" && btn.state_value.eq_ignore_ascii_case("OFF"))
        {
            false
        } else {
            !cur_on
        };
        return (next_power, ac);
    }

    match btn.state_key.trim().to_ascii_lowercase().as_str() {
        "temp" => {
            if btn.state_type == "value" {
                if let Ok(t) = btn.state_value.trim().parse::<i32>() {
                    ac.temp = t.clamp(min_proto, max_proto);
                }
            } else {
                let step = if btn.state_step == 0 { 1 } else { btn.state_step };
                let min_t = if (min_proto..=max_proto).contains(&btn.state_min) {
                    btn.state_min
                } else {
                    min_proto
                };
                let max_t = if (min_t..=max_proto).contains(&btn.state_max) {
                    btn.state_max
                } else {
                    max_proto
                };
                ac.temp = (ac.temp + step).clamp(min_t, max_t);
            }
            if ac.mode == "fan" {
                ac.mode = "cool".to_string();
            }
            (true, normalize_ac(ac))
        }
        "mode" => {
            let val_lower = btn.state_value.trim().to_ascii_lowercase();
            if btn.state_type == "value"
                && matches!(val_lower.as_str(), "cool" | "auto" | "dry" | "fan" | "heat")
            {
                ac.mode = val_lower;
            } else {
                let mut modes: Vec<String> = Vec::new();
                for opt in &btn.state_options {
                    let norm = opt.trim().to_ascii_lowercase();
                    if matches!(norm.as_str(), "cool" | "auto" | "dry" | "fan" | "heat")
                        && !modes.contains(&norm)
                    {
                        modes.push(norm);
                    }
                }
                if modes.len() < 2 {
                    modes = vec![
                        "cool".to_string(),
                        "auto".to_string(),
                        "dry".to_string(),
                        "fan".to_string(),
                    ];
                }
                ac.mode = if let Some(idx) = modes.iter().position(|m| m == &ac.mode) {
                    modes[(idx + 1) % modes.len()].clone()
                } else {
                    modes[0].clone()
                };
            }
            (true, normalize_ac(ac))
        }
        "fan" => {
            let val_lower = btn.state_value.trim().to_ascii_lowercase();
            if btn.state_type == "value"
                && matches!(val_lower.as_str(), "auto" | "low" | "med" | "high")
            {
                ac.fan = val_lower;
            } else {
                let mut fans: Vec<String> = Vec::new();
                for opt in &btn.state_options {
                    let norm = opt.trim().to_ascii_lowercase();
                    if matches!(norm.as_str(), "auto" | "low" | "med" | "high")
                        && !fans.contains(&norm)
                    {
                        fans.push(norm);
                    }
                }
                if fans.len() < 2 {
                    fans = vec![
                        "auto".to_string(),
                        "low".to_string(),
                        "med".to_string(),
                        "high".to_string(),
                    ];
                }
                ac.fan = if let Some(idx) = fans.iter().position(|f| f == &ac.fan) {
                    fans[(idx + 1) % fans.len()].clone()
                } else {
                    fans[0].clone()
                };
            }
            (true, normalize_ac(ac))
        }
        _ => (cur_on, ac),
    }
}

pub fn compute_next_midea_for_button(rem: &Remote, btn: &Button) -> (bool, AcState) {
    compute_next_ac_for_button(rem, btn)
}

pub fn resolve_state_value(rem: &Remote, key: &str) -> String {
    if key.eq_ignore_ascii_case("power") {
        if !rem.state.power.trim().is_empty() {
            return rem.state.power.trim().to_ascii_uppercase();
        }
        if let Some(v) = rem.state.values.get("power").filter(|s| !s.trim().is_empty()) {
            return v.trim().to_ascii_uppercase();
        }
        if let Some(def) = rem
            .buttons
            .iter()
            .find(|b| b.state_key.eq_ignore_ascii_case("power") && !b.state_default.trim().is_empty())
            .map(|b| b.state_default.trim().to_ascii_uppercase())
        {
            return def;
        }
        return "OFF".to_string();
    }

    if let Some(v) = rem
        .state
        .values
        .iter()
        .find(|(k, v)| k.eq_ignore_ascii_case(key) && !v.trim().is_empty())
        .map(|(_, v)| v.trim().to_string())
    {
        return v;
    }
    if key.eq_ignore_ascii_case("temp") && crate::ac_protocol::is_known_protocol(&rem.ac_protocol) {
        if let Some(ac) = &rem.state.ac {
            return ac.temp.to_string();
        }
    }
    if let Some(def) = rem
        .buttons
        .iter()
        .find(|b| b.state_key.eq_ignore_ascii_case(key) && !b.state_default.trim().is_empty())
        .map(|b| b.state_default.trim().to_string())
    {
        return def;
    }
    "OFF".to_string()
}

pub fn resolve_state_label(rem: &Remote, key: &str) -> String {
    if key.eq_ignore_ascii_case("power") {
        return "Power".to_string();
    }
    if let Some(b) = rem
        .buttons
        .iter()
        .find(|b| b.state_key.eq_ignore_ascii_case(key))
    {
        if !b.state_label.trim().is_empty() {
            return b.state_label.trim().to_string();
        }
        if !b.label.trim().is_empty() {
            return b.label.trim().to_string();
        }
    }
    key.to_string()
}

pub fn evaluate_button_condition(rem: &Remote, btn: &Button) -> Result<(), (String, String, String)> {
    if !btn.require_state_always && !btn.require_state_key.trim().is_empty() {
        let key = btn.require_state_key.trim();
        let expected = if btn.require_state_value.trim().is_empty() {
            "ON"
        } else {
            btn.require_state_value.trim()
        };
        let current = resolve_state_value(rem, key);
        if !current.eq_ignore_ascii_case(expected) {
            return Err((
                resolve_state_label(rem, key),
                expected.to_string(),
                current,
            ));
        }
    }
    if effective_signal_mode(rem, btn) == "per_state" && btn.state_type == "step" {
        let slots = recorded_numeric_slots(rem, &btn.state_key);
        if !slots.is_empty() {
            let cur = resolve_state_value(rem, &btn.state_key)
                .parse::<i32>()
                .unwrap_or(slots[0]);
            let step = if btn.state_step == 0 { 1 } else { btn.state_step };
            let min_s = *slots.first().unwrap();
            let max_s = *slots.last().unwrap();
            if step > 0 && cur >= max_s {
                return Err((
                    resolve_state_label(rem, &btn.state_key),
                    format!("Mentok {max_s}{}", btn.state_unit),
                    format!("{cur}{}", btn.state_unit),
                ));
            }
            if step < 0 && cur <= min_s {
                return Err((
                    resolve_state_label(rem, &btn.state_key),
                    format!("Mentok {min_s}{}", btn.state_unit),
                    format!("{cur}{}", btn.state_unit),
                ));
            }
        }
    }
    Ok(())
}

fn normalize_remote(mut r: Remote) -> Remote {
    r.columns = r.columns.clamp(1, 6);
    let acp = r.ac_protocol.trim().to_ascii_lowercase();
    r.ac_protocol = if crate::ac_protocol::is_known_protocol(&acp) {
        acp
    } else {
        String::new()
    };
    let mut clean_codes: HashMap<String, HashMap<String, String>> = HashMap::new();
    for (raw_sk, inner) in r.state_codes.drain() {
        let sk = slugify_key(&raw_sk);
        if sk.is_empty() {
            continue;
        }
        let mut clean_inner: HashMap<String, String> = HashMap::new();
        for (vk, code) in inner {
            let tk = vk.trim().to_string();
            let tc = code.trim().to_string();
            if !tk.is_empty() && !tc.is_empty() {
                clean_inner.insert(tk, tc);
            }
        }
        if !clean_inner.is_empty() {
            clean_codes.entry(sk).or_default().extend(clean_inner);
        }
    }
    r.state_codes = clean_codes;
    r.buttons = r.buttons.into_iter().map(normalize_button).collect();
    if crate::ac_protocol::is_known_protocol(&r.ac_protocol) {
        for b in &mut r.buttons {
            if b.state_key == "mode" && b.state_type == "cycle" {
                let generic = ["auto", "normal", "eco", "turbo"];
                let is_generic = b.state_options.len() == generic.len()
                    && b.state_options
                        .iter()
                        .zip(generic.iter())
                        .all(|(a, g)| a.eq_ignore_ascii_case(g));
                if is_generic {
                    b.state_options = vec![
                        "Cool".to_string(),
                        "Auto".to_string(),
                        "Dry".to_string(),
                        "Fan".to_string(),
                    ];
                    if b.state_default.is_empty() || b.state_default.eq_ignore_ascii_case("auto") {
                        b.state_default = "Cool".to_string();
                    }
                }
            }
        }
    }
    let has_power = r.buttons.iter().any(is_power_button);
    if has_power {
        for b in &mut r.buttons {
            if !is_power_button(b) && !b.require_state_always && b.require_state_key.is_empty() {
                b.require_state_key = "power".to_string();
                b.require_state_value = "ON".to_string();
            }
        }
    }
    r.layout = sanitize_layout(r.layout);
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

fn mk_btn(label: &str, icon: &str, color: &str, kind: &str, sp: &str, sm: &str) -> Button {
    Button {
        id: new_id("btn"),
        label: label.to_string(),
        icon: icon.to_string(),
        color: color.to_string(),
        kind: kind.to_string(),
        signal_mode: String::new(),
        code: String::new(),
        repeat: 1,
        rf_freq: "0".to_string(),
        rf_times: 6,
        dp_id: String::new(),
        dp_value: String::new(),
        steps: Vec::new(),
        state_power: sp.to_string(),
        state_mode: sm.to_string(),
        state_type: String::new(),
        state_key: String::new(),
        state_label: String::new(),
        state_value: String::new(),
        state_default: String::new(),
        state_options: Vec::new(),
        state_min: 0,
        state_max: 0,
        state_step: 0,
        state_unit: String::new(),
        span: 1,
        require_state_key: String::new(),
        require_state_value: String::new(),
        require_state_always: false,
        reset_on_power_off: None,
        notes: String::new(),
    }
}

fn template_buttons(key: &str) -> (u8, &'static str, &'static str, &'static str, &'static str, Vec<Button>) {
    match key {
        "fan" => {
            let mut pwr = mk_btn("Power", "⏻", "red", "ir", "TOGGLE", "");
            pwr.span = 2;
            (
                3,
                "Kipas Angin",
                "Power, Speed 1–5, Swing, Mode Angin, dan Timer otomatis.",
                "🌀",
                "",
                vec![
                    pwr,
                    mk_btn("Timer", "⏱", "amber", "ir", "", ""),
                    mk_btn("Speed +", "▲", "blue", "ir", "", ""),
                    mk_btn("Speed -", "▼", "blue", "ir", "", ""),
                    mk_btn("Swing", "↔", "default", "ir", "", ""),
                    mk_btn("Mode Angin", "✦", "purple", "ir", "", ""),
                ],
            )
        }
        "led" => (
            3,
            "Lampu / LED Strip RGB",
            "ON/OFF, Kecerahan ±20%, Mode Lampu, dan preset warna lengkap.",
            "💡",
            "",
            vec![
                mk_btn("ON", "☀", "green", "ir", "ON", ""),
                mk_btn("OFF", "⏻", "red", "ir", "OFF", ""),
                mk_btn("Mode Lampu", "✦", "purple", "ir", "", ""),
                mk_btn("Terang +", "+", "amber", "ir", "", ""),
                mk_btn("Redup -", "−", "default", "ir", "", ""),
                mk_btn("Putih", "●", "default", "ir", "", "Putih"),
                mk_btn("Warm", "●", "amber", "ir", "", "Warm"),
                mk_btn("Cool", "●", "blue", "ir", "", "Cool"),
                mk_btn("Merah", "●", "red", "ir", "", "Merah"),
                mk_btn("Hijau", "●", "green", "ir", "", "Hijau"),
                mk_btn("Biru", "●", "blue", "ir", "", "Biru"),
                mk_btn("Ungu", "●", "purple", "ir", "", "Ungu"),
            ],
        ),
        "tv" => (
            3,
            "TV / STB / Projector",
            "Power, Source HDMI, Mute, Volume ±5%, Channel & navigasi arah.",
            "📺",
            "",
            vec![
                mk_btn("Power", "⏻", "red", "ir", "TOGGLE", ""),
                mk_btn("Source", "⇄", "default", "ir", "", ""),
                mk_btn("Mute", "🔇", "amber", "ir", "", ""),
                mk_btn("Vol +", "🔊", "blue", "ir", "", ""),
                mk_btn("Up", "▲", "default", "ir", "", ""),
                mk_btn("CH +", "＋", "default", "ir", "", ""),
                mk_btn("Left", "◀", "default", "ir", "", ""),
                mk_btn("OK", "●", "green", "ir", "", ""),
                mk_btn("Right", "▶", "default", "ir", "", ""),
                mk_btn("Vol -", "🔉", "blue", "ir", "", ""),
                mk_btn("Down", "▼", "default", "ir", "", ""),
                mk_btn("CH -", "−", "default", "ir", "", ""),
                mk_btn("Back", "↩", "default", "ir", "", ""),
                mk_btn("Home", "⌂", "default", "ir", "", ""),
                mk_btn("Menu", "☰", "default", "ir", "", ""),
            ],
        ),
        "audio" => (
            3,
            "Speaker / Soundbar / Audio",
            "Power, Source, EQ preset, Mute, Play/Pause, dan Volume ±5%.",
            "🔊",
            "",
            vec![
                mk_btn("Power", "⏻", "red", "ir", "TOGGLE", ""),
                mk_btn("Source", "⇄", "blue", "ir", "", ""),
                mk_btn("EQ", "🎚", "purple", "ir", "", ""),
                mk_btn("Vol +", "🔊", "blue", "ir", "", ""),
                mk_btn("Play/Pause", "⏯", "green", "ir", "", ""),
                mk_btn("Vol -", "🔉", "blue", "ir", "", ""),
                mk_btn("Mute", "🔇", "amber", "ir", "", ""),
            ],
        ),
        "ac" => (
            3,
            "AC (Smart Midea)",
            "Smart AC Midea (17°C–30°C ±1°C otomatis) + toggle Swing, LED, AI, Sleep, Turbo.",
            "❄️",
            "midea",
            vec![
                mk_btn("Swing", "↕", "default", "ir", "", ""),
                mk_btn("LED", "💡", "amber", "ir", "", ""),
                mk_btn("AI", "✦", "purple", "ir", "", ""),
                mk_btn("Sleep", "🌙", "blue", "ir", "", ""),
                mk_btn("Turbo", "⚡", "red", "ir", "", ""),
            ],
        ),
        "air_purifier" => (
            3,
            "Air Purifier / Humidifier",
            "Power, Mode, Ionizer, Child Lock, LED indikator, dan Timer.",
            "🍃",
            "",
            vec![
                mk_btn("Power", "⏻", "red", "ir", "TOGGLE", ""),
                mk_btn("Mode", "✦", "blue", "ir", "", ""),
                mk_btn("Timer", "⏱", "amber", "ir", "", ""),
                mk_btn("Ionizer", "🫧", "green", "ir", "", ""),
                mk_btn("Child Lock", "🔒", "purple", "ir", "", ""),
                mk_btn("LED", "💡", "default", "ir", "", ""),
            ],
        ),
        "curtain" => (
            3,
            "Gorden / Tirai Motorized RF",
            "Kontrol Buka, Stop, Tutup dengan pelacakan posisi gorden.",
            "🪟",
            "",
            vec![
                mk_btn("Buka", "◀▶", "green", "rf", "", "Terbuka"),
                mk_btn("Stop", "■", "amber", "rf", "", "Berhenti"),
                mk_btn("Tutup", "▶◀", "blue", "rf", "", "Tertutup"),
            ],
        ),
        "rf_switch" => {
            let mk_ch = |name: &str, key: &str, color: &str| {
                let mut b = mk_btn(name, key, color, "rf", "", "");
                b.state_type = "toggle".to_string();
                b.state_key = format!("ch_{}", key.to_ascii_lowercase());
                b.state_label = name.to_string();
                b.state_default = "OFF".to_string();
                b
            };
            (
                3,
                "Saklar / Relay RF 433/315MHz",
                "Master ON/OFF + 4 toggle channel (A–D) independen.",
                "📻",
                "",
                vec![
                    mk_btn("ON", "☀", "green", "rf", "ON", ""),
                    mk_btn("OFF", "⏻", "red", "rf", "OFF", ""),
                    mk_ch("Channel A", "A", "blue"),
                    mk_ch("Channel B", "B", "blue"),
                    mk_ch("Channel C", "C", "amber"),
                    mk_ch("Channel D", "D", "purple"),
                ],
            )
        }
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
    let keys = [
        "empty",
        "ac",
        "led",
        "fan",
        "tv",
        "audio",
        "air_purifier",
        "curtain",
        "rf_switch",
    ];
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
            state_codes: HashMap::new(),
            layout: default_layout(),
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
            rem.ac_protocol = if crate::ac_protocol::is_known_protocol(&acp) {
                acp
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

    pub fn update_remote_layout(
        &self,
        rem_id: &str,
        layout: Option<Vec<String>>,
        button_order: Option<Vec<String>>,
    ) -> Result<Option<Remote>, String> {
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(None);
        };
        if let Some(raw_layout) = layout {
            rem.layout = sanitize_layout(raw_layout);
        }
        if let Some(order) = button_order {
            let mut reordered: Vec<Button> = Vec::with_capacity(rem.buttons.len());
            let mut remaining: Vec<Button> = rem.buttons.clone();
            for bid in order {
                if let Some(pos) = remaining.iter().position(|b| b.id == bid) {
                    reordered.push(remaining.remove(pos));
                }
            }
            reordered.extend(remaining);
            rem.buttons = reordered;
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

        let rem_has_power = rem.buttons.iter().any(is_power_button);
        let apply_auto_guard = |b: &mut Button, has_power: bool| {
            if has_power
                && !is_power_button(b)
                && !b.require_state_always
                && b.require_state_key.is_empty()
            {
                b.require_state_key = "power".to_string();
                b.require_state_value = "ON".to_string();
            }
        };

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
                let mut updated = normalize_button(
                    serde_json::from_value(merged).map_err(|e| format!("Tombol tidak valid: {e}"))?,
                );
                let has_power = rem_has_power || is_power_button(&updated);
                apply_auto_guard(&mut updated, has_power);
                *existing = updated.clone();
                updated
            } else {
                let mut obj = payload.clone();
                if let Some(m) = obj.as_object_mut() {
                    m.insert("id".to_string(), Value::String(tid));
                }
                let mut created = normalize_button(
                    serde_json::from_value(obj).map_err(|e| format!("Tombol tidak valid: {e}"))?,
                );
                apply_auto_guard(&mut created, rem_has_power);
                rem.buttons.push(created.clone());
                created
            }
        } else {
            let mut created = normalize_button(
                serde_json::from_value(payload.clone())
                    .map_err(|e| format!("Tombol tidak valid: {e}"))?,
            );
            apply_auto_guard(&mut created, rem_has_power);
            rem.buttons.push(created.clone());
            created
        };

        if rem.buttons.iter().any(is_power_button) {
            for b in &mut rem.buttons {
                if !is_power_button(b) && !b.require_state_always && b.require_state_key.is_empty() {
                    b.require_state_key = "power".to_string();
                    b.require_state_value = "ON".to_string();
                }
            }
        }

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

    pub fn set_remote_state_code(
        &self,
        rem_id: &str,
        state_key: &str,
        value_key: &str,
        code: &str,
    ) -> Result<Option<Remote>, String> {
        let sk = slugify_key(state_key);
        let vk = value_key.trim().to_string();
        let trimmed_code = code.trim().to_string();
        if sk.is_empty() || vk.is_empty() || trimmed_code.is_empty() {
            return Err("state_key, value_key, dan code wajib diisi.".to_string());
        }
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(None);
        };
        let entry = rem.state_codes.entry(sk).or_default();
        if let Some(old_key) = entry
            .keys()
            .find(|k| k.eq_ignore_ascii_case(&vk))
            .cloned()
        {
            if old_key != vk {
                entry.remove(&old_key);
            }
        }
        entry.insert(vk, trimmed_code);
        let cloned = rem.clone();
        Self::write_atomic(&self.path, &guard)?;
        Ok(Some(cloned))
    }

    pub fn delete_remote_state_code(
        &self,
        rem_id: &str,
        state_key: &str,
        value_key: &str,
    ) -> Result<Option<Remote>, String> {
        let sk = slugify_key(state_key);
        let vk = value_key.trim();
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(None);
        };
        if let Some(map) = rem.state_codes.get_mut(&sk) {
            map.retain(|k, _| !k.eq_ignore_ascii_case(vk));
            if map.is_empty() {
                rem.state_codes.remove(&sk);
            }
        }
        let cloned = rem.clone();
        Self::write_atomic(&self.path, &guard)?;
        Ok(Some(cloned))
    }

    pub fn record_remote_press(
        &self,
        rem_id: &str,
        btn_id: &str,
    ) -> Result<Option<RemoteState>, String> {
        self.record_remote_press_with_value(rem_id, btn_id, None)
    }

    pub fn record_remote_press_with_value(
        &self,
        rem_id: &str,
        btn_id: &str,
        forced_value: Option<&str>,
    ) -> Result<Option<RemoteState>, String> {
        let mut guard = self.inner.write().expect("store lock");
        let Some(rem) = guard.remotes.iter_mut().find(|r| r.id == rem_id) else {
            return Ok(None);
        };
        let Some(btn) = rem.buttons.iter().find(|b| b.id == btn_id).cloned() else {
            return Ok(None);
        };
        let now = now_iso();
        rem.state.last_button_id = btn.id.clone();
        rem.state.last_label = btn.label.clone();
        rem.state.last_icon = btn.icon.clone();
        let power_already_updated = if let Some(fv) = forced_value {
            if is_power_button(&btn) {
                let up = fv.trim().to_ascii_uppercase();
                if matches!(up.as_str(), "ON" | "OFF") {
                    rem.state.power = up.clone();
                    rem.state.values.insert("power".to_string(), up);
                    true
                } else {
                    false
                }
            } else {
                false
            }
        } else {
            match btn.state_power.as_str() {
                "ON" => {
                    rem.state.power = "ON".to_string();
                    rem.state.values.insert("power".to_string(), "ON".to_string());
                    true
                }
                "OFF" => {
                    rem.state.power = "OFF".to_string();
                    rem.state.values.insert("power".to_string(), "OFF".to_string());
                    true
                }
                "TOGGLE" => {
                    if is_power_button(&btn) {
                        let next = if rem.state.power == "ON" { "OFF" } else { "ON" };
                        rem.state.power = next.to_string();
                        rem.state.values.insert("power".to_string(), next.to_string());
                        true
                    } else {
                        false
                    }
                }
                _ => false,
            }
        };
        if !btn.state_mode.is_empty() {
            rem.state.mode = btn.state_mode.clone();
        }
        let mut derived_label: Option<String> = None;
        if btn.state_type != "none" && !btn.state_key.is_empty() {
            let cur = rem
                .state
                .values
                .get(&btn.state_key)
                .cloned()
                .unwrap_or_else(|| btn.state_default.clone());
            let next_val = if let Some(fv) = forced_value {
                let v = fv.trim().to_string();
                if btn.state_key == "temp" && crate::ac_protocol::is_known_protocol(&rem.ac_protocol) {
                    if let Ok(t) = v.parse::<i32>() {
                        let ac = rem.state.ac.get_or_insert(AcState {
                            temp: t,
                            mode: "cool".to_string(),
                            fan: "auto".to_string(),
                        });
                        ac.temp = t;
                    }
                }
                v
            } else {
                match btn.state_type.as_str() {
                    "toggle" => {
                        if btn.state_key == "power" {
                            if power_already_updated && !rem.state.power.is_empty() {
                                rem.state.power.clone()
                            } else if rem.state.power.eq_ignore_ascii_case("ON")
                                || (rem.state.power.is_empty() && cur.eq_ignore_ascii_case("ON"))
                            {
                                "OFF".to_string()
                            } else {
                                "ON".to_string()
                            }
                        } else if cur.eq_ignore_ascii_case("ON") {
                            "OFF".to_string()
                        } else if cur.eq_ignore_ascii_case("Play") {
                            "Pause".to_string()
                        } else if cur.eq_ignore_ascii_case("Pause") {
                            "Play".to_string()
                        } else {
                            "ON".to_string()
                        }
                    }
                    "value" => {
                        if btn.state_value.is_empty() {
                            btn.label.clone()
                        } else {
                            btn.state_value.clone()
                        }
                    }
                    "cycle" => {
                        if btn.state_options.is_empty() {
                            cur.clone()
                        } else if let Some(idx) = btn
                            .state_options
                            .iter()
                            .position(|o| o.eq_ignore_ascii_case(&cur))
                        {
                            btn.state_options[(idx + 1) % btn.state_options.len()].clone()
                        } else {
                            btn.state_options[0].clone()
                        }
                    }
                    "step" => {
                        let base: i32 = if btn.state_key == "temp"
                            && crate::ac_protocol::is_known_protocol(&rem.ac_protocol)
                        {
                            rem.state
                                .ac
                                .as_ref()
                                .map(|a| a.temp)
                                .or_else(|| cur.parse::<i32>().ok())
                                .unwrap_or(25)
                        } else {
                            cur.parse::<i32>()
                                .or_else(|_| btn.state_default.parse::<i32>())
                                .unwrap_or(btn.state_min)
                        };
                        let step = if btn.state_step == 0 { 1 } else { btn.state_step };
                        let next_num = (base + step).clamp(btn.state_min, btn.state_max);
                        if btn.state_key == "temp"
                            && crate::ac_protocol::is_known_protocol(&rem.ac_protocol)
                        {
                            let ac = rem.state.ac.get_or_insert(AcState {
                                temp: next_num,
                                mode: "cool".to_string(),
                                fan: "auto".to_string(),
                            });
                            ac.temp = next_num;
                        }
                        next_num.to_string()
                    }
                    _ => cur,
                }
            };
            rem.state.values.insert(btn.state_key.clone(), next_val.clone());
            if btn.state_key == "power" && matches!(next_val.as_str(), "ON" | "OFF") {
                rem.state.power = next_val.clone();
            }
            let unit_suffix = if btn.state_unit.is_empty() {
                String::new()
            } else {
                btn.state_unit.to_string()
            };
            if btn.state_mode.is_empty()
                && matches!(btn.state_key.as_str(), "temp" | "mode")
            {
                rem.state.mode = format!("{next_val}{unit_suffix}");
            }
            derived_label = Some(format!("{}: {next_val}{unit_suffix}", btn.state_label));
        }
        if is_power_button(&btn) && rem.state.power == "OFF" {
            apply_power_off_resets(rem, None);
        }
        rem.state.updated_at = now.clone();
        rem.state.source = "press".to_string();
        rem.state.history.insert(
            0,
            HistoryEntry {
                label: derived_label.unwrap_or_else(|| rem.state.last_label.clone()),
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
        if payload.get("reset_defaults").and_then(Value::as_bool) == Some(true) {
            let mut next_vals: HashMap<String, String> = HashMap::new();
            for b in &rem.buttons {
                if b.state_type != "none" && !b.state_key.is_empty() && !b.state_default.is_empty() {
                    next_vals
                        .entry(b.state_key.clone())
                        .or_insert_with(|| b.state_default.clone());
                }
            }
            if let Some(p) = next_vals.get("power") {
                if matches!(p.as_str(), "ON" | "OFF") {
                    rem.state.power = p.clone();
                }
            } else {
                rem.state.power = "OFF".to_string();
            }
            rem.state.values = next_vals;
            if crate::ac_protocol::is_known_protocol(&rem.ac_protocol) {
                let def_temp = rem
                    .state
                    .values
                    .get("temp")
                    .and_then(|v| v.parse::<i32>().ok())
                    .unwrap_or(25);
                let ac = normalize_ac(AcState {
                    temp: def_temp,
                    mode: "cool".to_string(),
                    fan: "auto".to_string(),
                });
                rem.state.values.insert("temp".to_string(), ac.temp.to_string());
                rem.state.values.insert("mode".to_string(), ac.mode.clone());
                rem.state.values.insert("fan".to_string(), ac.fan.clone());
                rem.state.ac = Some(ac);
            }
            rem.state.mode = "Default".to_string();
            rem.state.last_label = "Reset ke Default".to_string();
            rem.state.last_icon = "🔄".to_string();
            rem.state.last_button_id.clear();
            let now = now_iso();
            rem.state.updated_at = now.clone();
            rem.state.source = "sync".to_string();
            rem.state.history.insert(
                0,
                HistoryEntry {
                    label: "Reset ke Default".to_string(),
                    icon: "🔄".to_string(),
                    power: rem.state.power.clone(),
                    mode: rem.state.mode.clone(),
                    source: "sync".to_string(),
                    at: now,
                },
            );
            rem.state.history.truncate(8);
            let cloned = rem.state.clone();
            Self::write_atomic(&self.path, &guard)?;
            return Ok(Some(cloned));
        }
        if let Some(vals_obj) = payload.get("values").and_then(Value::as_object) {
            for (k, v) in vals_obj {
                let key = slugify_key(k);
                if key.is_empty() {
                    continue;
                }
                let val_str = v
                    .as_str()
                    .map(|s| s.trim().to_string())
                    .unwrap_or_else(|| v.to_string());
                rem.state.values.insert(key.clone(), val_str.clone());
                if key == "power" {
                    let up = val_str.to_ascii_uppercase();
                    if matches!(up.as_str(), "ON" | "OFF") {
                        rem.state.power = up;
                    }
                }
                if key == "temp" && crate::ac_protocol::is_known_protocol(&rem.ac_protocol) {
                    if let Ok(t) = val_str.parse::<i32>() {
                        let (min_t, max_t) = crate::ac_protocol::protocol_temp_bounds(&rem.ac_protocol);
                        let clamped = t.clamp(min_t, max_t);
                        let ac = rem.state.ac.get_or_insert(AcState {
                            temp: clamped,
                            mode: "cool".to_string(),
                            fan: "auto".to_string(),
                        });
                        ac.temp = clamped;
                    }
                }
            }
        }
        if let Some(p) = payload.get("power").and_then(Value::as_str) {
            let up = p.trim().to_ascii_uppercase();
            rem.state.power = match up.as_str() {
                "ON" => "ON".to_string(),
                "OFF" => "OFF".to_string(),
                _ => String::new(),
            };
            if !rem.state.power.is_empty() {
                rem.state
                    .values
                    .insert("power".to_string(), rem.state.power.clone());
            }
            if rem.state.power == "OFF" {
                apply_power_off_resets(rem, payload.get("values").and_then(Value::as_object));
            }
        }
        if let Some(m) = payload.get("mode").and_then(Value::as_str) {
            rem.state.mode = m.trim().to_string();
        }
        if let Some(ac_val) = payload.get("ac") {
            if let Ok(ac_raw) = serde_json::from_value::<AcState>(ac_val.clone()) {
                let ac = normalize_ac(ac_raw);
                rem.state.values.insert("temp".to_string(), ac.temp.to_string());
                rem.state.values.insert("mode".to_string(), ac.mode.clone());
                rem.state.values.insert("fan".to_string(), ac.fan.clone());
                rem.state.ac = Some(ac);
            }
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
        self.record_ac_state_with_button(rem_id, power, temp, mode, fan, None)
    }

    pub fn record_ac_state_with_button(
        &self,
        rem_id: &str,
        power: bool,
        temp: i32,
        mode: &str,
        fan: &str,
        btn_id: Option<&str>,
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
            rem.state.values.insert("power".to_string(), "ON".to_string());
        } else {
            rem.state.power = "OFF".to_string();
            rem.state.mode = "OFF".to_string();
            rem.state.last_label = "AC OFF".to_string();
            rem.state.last_icon = "⏻".to_string();
            rem.state.values.insert("power".to_string(), "OFF".to_string());
            apply_power_off_resets(rem, None);
        }
        rem.state.values.insert("temp".to_string(), ac.temp.to_string());
        rem.state.values.insert("mode".to_string(), ac.mode.clone());
        rem.state.values.insert("fan".to_string(), ac.fan.clone());
        rem.state.last_button_id = btn_id.unwrap_or("").to_string();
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
