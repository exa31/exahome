//! High-level Tuya IR, RF (433/315MHz), and DP local operations.

use std::time::{Duration, Instant};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use serde_json::{json, Value};

use crate::midea;
use crate::store::Device;
use crate::tuya::protocol::{TuyaClient, CMD_STATUS};
use crate::tuya::APP_CLOSE_HINT;

const DP_SEND_IR: &str = "201";
const DP_LEARNED_ID: &str = "202";
const DP_MODE: &str = "1";
const DP_LEARNED_REPORT: &str = "2";
const DP_KEY_STUDY: &str = "7";
const DP_CODE_TYPE: &str = "13";

fn parse_version(v: &str) -> f64 {
    v.trim().parse::<f64>().unwrap_or(3.3)
}

fn validate_creds(dev: &Device) -> Result<(), String> {
    if dev.id.trim().is_empty() {
        return Err("Device ID kosong.".to_string());
    }
    if dev.ip.trim().is_empty() {
        return Err("IP address perangkat kosong.".to_string());
    }
    if dev.local_key.trim().is_empty() {
        return Err(
            "Local Key belum diisi. Buka halaman Devices untuk mengisi 16 karakter local_key \
             atau tarik otomatis dari Tuya Cloud."
                .to_string(),
        );
    }
    Ok(())
}

fn detect_ct_from_dps(dps: &Value) -> u8 {
    if let Some(obj) = dps.as_object() {
        if obj.contains_key(DP_SEND_IR) || obj.contains_key(DP_LEARNED_ID) {
            return 1;
        }
        if obj.contains_key(DP_MODE) || obj.contains_key(DP_LEARNED_REPORT) {
            return 2;
        }
    }
    0
}

fn coerce_dp_value(raw: &Value) -> Value {
    let Some(s) = raw.as_str() else {
        return raw.clone();
    };
    let t = s.trim();
    if t.eq_ignore_ascii_case("true") {
        return Value::Bool(true);
    }
    if t.eq_ignore_ascii_case("false") {
        return Value::Bool(false);
    }
    if (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']')) {
        if let Ok(parsed) = serde_json::from_str::<Value>(t) {
            return parsed;
        }
    }
    if let Ok(iv) = t.parse::<i64>() {
        return json!(iv);
    }
    if t.contains('.') {
        if let Ok(fv) = t.parse::<f64>() {
            return json!(fv);
        }
    }
    Value::String(s.to_string())
}

fn normalize_rf_freq(freq: &str) -> String {
    match freq.trim() {
        "433" | "433.92" | "315" | "0" => freq.trim().to_string(),
        _ => "0".to_string(),
    }
}

fn decode_rf_info(code_b64: &str) -> Option<Value> {
    let raw = BASE64.decode(code_b64.trim()).ok()?;
    serde_json::from_slice::<Value>(&raw).ok()
}

async fn resolve_control_type(
    client: &mut TuyaClient,
    dev: &Device,
    override_ct: Option<u8>,
) -> u8 {
    if let Some(ct) = override_ct {
        if ct == 1 || ct == 2 {
            return ct;
        }
    }
    if dev.control_type == 1 || dev.control_type == 2 {
        return dev.control_type;
    }
    if let Ok(status) = client.status(Duration::from_secs(3)).await {
        if let Some(dps) = status.get("dps") {
            let ct = detect_ct_from_dps(dps);
            if ct == 1 || ct == 2 {
                return ct;
            }
        }
    }
    1
}

async fn send_ir_mode(client: &mut TuyaClient, ct: u8, mode: &str) -> Result<(), String> {
    if ct == 2 {
        client
            .set_dps(json!({ DP_MODE: mode }), Duration::from_secs(3))
            .await
    } else {
        let cmd = serde_json::to_string(&json!({ "control": mode })).unwrap();
        client
            .set_dps(json!({ DP_SEND_IR: cmd }), Duration::from_secs(3))
            .await
    }
}

async fn send_rf_study_mode(
    client: &mut TuyaClient,
    mode: &str,
    freq: &str,
) -> Result<(), String> {
    let cmd = serde_json::to_string(&json!({
        "control": mode,
        "rf_type": "sub_2g",
        "study_feq": freq,
        "ver": "2",
    }))
    .unwrap();
    client
        .set_dps(json!({ DP_SEND_IR: cmd }), Duration::from_secs(3))
        .await
}

pub async fn test_device(dev: &Device) -> Value {
    if let Err(err) = validate_creds(dev) {
        return json!({ "ok": false, "error": err });
    }
    let t0 = Instant::now();
    let mut client = match TuyaClient::connect(
        &dev.id,
        &dev.ip,
        &dev.local_key,
        parse_version(&dev.version),
        Duration::from_secs(5),
    )
    .await
    {
        Ok(c) => c,
        Err(e) => {
            return json!({
                "ok": false,
                "error": format!("{e} {APP_CLOSE_HINT}"),
                "latency_ms": t0.elapsed().as_millis() as u64,
            });
        }
    };

    let res = client.status(Duration::from_secs(5)).await;
    let latency_ms = t0.elapsed().as_millis() as u64;
    client.close().await;

    match res {
        Ok(raw) => {
            let dps = raw.get("dps").cloned().unwrap_or_else(|| json!({}));
            let ct = detect_ct_from_dps(&dps);
            json!({
                "ok": true,
                "dps": dps,
                "detected_control_type": ct,
                "raw": raw,
                "latency_ms": latency_ms,
            })
        }
        Err(e) => json!({
            "ok": false,
            "error": format!("{e} {APP_CLOSE_HINT}"),
            "latency_ms": latency_ms,
        }),
    }
}

pub async fn learn_ir(dev: &Device, timeout_secs: u64, override_ct: Option<u8>) -> Value {
    if let Err(err) = validate_creds(dev) {
        return json!({ "ok": false, "error": err });
    }
    let timeout_secs = timeout_secs.clamp(5, 60);
    let mut client = match TuyaClient::connect(
        &dev.id,
        &dev.ip,
        &dev.local_key,
        parse_version(&dev.version),
        Duration::from_secs(5),
    )
    .await
    {
        Ok(c) => c,
        Err(e) => return json!({ "ok": false, "error": format!("{e} {APP_CLOSE_HINT}") }),
    };

    let ct = resolve_control_type(&mut client, dev, override_ct).await;
    let _ = send_ir_mode(&mut client, ct, "study_exit").await;
    if let Err(e) = send_ir_mode(&mut client, ct, "study").await {
        client.close().await;
        return json!({ "ok": false, "error": format!("Gagal masuk mode rekam IR: {e} {APP_CLOSE_HINT}") });
    }

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let mut captured: Option<String> = None;
    let mut last_hb = Instant::now();
    let mut err_msg: Option<String> = None;

    while Instant::now() < deadline {
        if last_hb.elapsed() >= Duration::from_secs(6) {
            let _ = client.heartbeat().await;
            last_hb = Instant::now();
        }
        let rem = (deadline - Instant::now()).min(Duration::from_secs(1));
        match client.recv_frame(rem).await {
            Ok(Some(f)) if f.cmd == CMD_STATUS => {
                if let Some(dps) = f.payload.get("dps").and_then(Value::as_object) {
                    if let Some(code) = dps
                        .get(DP_LEARNED_ID)
                        .or_else(|| dps.get(DP_LEARNED_REPORT))
                        .and_then(Value::as_str)
                    {
                        if !code.trim().is_empty() {
                            captured = Some(code.trim().to_string());
                            break;
                        }
                    }
                }
            }
            Ok(Some(_)) | Ok(None) => continue,
            Err(e) => {
                err_msg = Some(e);
                break;
            }
        }
    }

    let _ = send_ir_mode(&mut client, ct, "study_exit").await;
    client.close().await;

    if let Some(code) = captured {
        let pulse_count = midea::base64_to_pulses(&code).ok().map(|p| p.len());
        return json!({
            "ok": true,
            "code": code,
            "pulse_count": pulse_count,
            "control_type": ct,
        });
    }
    if let Some(e) = err_msg {
        return json!({
            "ok": false,
            "error": format!("Gagal merekam IR: {e} {APP_CLOSE_HINT}"),
            "control_type": ct,
        });
    }
    json!({
        "ok": false,
        "error": format!(
            "Timeout ({timeout_secs} dtk): belum ada sinyal IR yang tertangkap. \
             Arahkan remote asli lebih dekat ke Tuya IR+RF Blaster dan tekan tombol sekali lagi."
        ),
        "control_type": ct,
    })
}

pub fn normalize_ir_base64(code: &str) -> &str {
    let trimmed = code.trim();
    if trimmed.len() % 4 == 1 && trimmed.starts_with('1') {
        &trimmed[1..]
    } else {
        trimmed
    }
}

pub async fn send_ir(
    dev: &Device,
    code: &str,
    repeat: u32,
    delay_ms: u64,
    override_ct: Option<u8>,
) -> Value {
    if let Err(err) = validate_creds(dev) {
        return json!({ "ok": false, "error": err });
    }
    let clean_code = normalize_ir_base64(code);
    if clean_code.is_empty() {
        return json!({ "ok": false, "error": "Kode IR Base64 kosong. Rekam tombol ini terlebih dahulu." });
    }
    let repeat = repeat.clamp(1, 10);
    let delay_ms = delay_ms.clamp(0, 2000);
    let t0 = Instant::now();

    let mut client = match TuyaClient::connect(
        &dev.id,
        &dev.ip,
        &dev.local_key,
        parse_version(&dev.version),
        Duration::from_secs(5),
    )
    .await
    {
        Ok(c) => c,
        Err(e) => {
            return json!({
                "ok": false,
                "error": format!("Gagal mengirim IR: {e} {APP_CLOSE_HINT}"),
                "latency_ms": t0.elapsed().as_millis() as u64,
            });
        }
    };

    let ct = resolve_control_type(&mut client, dev, override_ct).await;
    for i in 0..repeat {
        let res = if ct == 2 {
            client
                .set_dps(
                    json!({
                        DP_MODE: "study_key",
                        DP_CODE_TYPE: 0,
                        DP_KEY_STUDY: clean_code,
                    }),
                    Duration::from_secs(3),
                )
                .await
        } else {
            let cmd = serde_json::to_string(&json!({
                "control": "send_ir",
                "type": 0,
                "head": "",
                "key1": format!("1{clean_code}"),
            }))
            .unwrap();
            client
                .set_dps(json!({ DP_SEND_IR: cmd }), Duration::from_secs(3))
                .await
        };
        if let Err(e) = res {
            client.close().await;
            return json!({
                "ok": false,
                "error": format!("Gagal mengirim IR: {e} {APP_CLOSE_HINT}"),
                "latency_ms": t0.elapsed().as_millis() as u64,
            });
        }
        if i + 1 < repeat && delay_ms > 0 {
            tokio::time::sleep(Duration::from_millis(delay_ms)).await;
        }
    }

    let latency_ms = t0.elapsed().as_millis() as u64;
    client.close().await;
    json!({
        "ok": true,
        "repeat": repeat,
        "control_type": ct,
        "latency_ms": latency_ms,
    })
}

pub async fn learn_rf(
    dev: &Device,
    timeout_secs: u64,
    freq: &str,
    short: bool,
    override_ct: Option<u8>,
) -> Value {
    if let Err(err) = validate_creds(dev) {
        return json!({ "ok": false, "error": err });
    }
    let timeout_secs = timeout_secs.clamp(5, 60);
    let freq_str = normalize_rf_freq(freq);
    let start_cmd = if short { "rf_shortstudy" } else { "rf_study" };
    let exit_cmd = if short { "rfshortstudy_exit" } else { "rfstudy_exit" };

    let mut client = match TuyaClient::connect(
        &dev.id,
        &dev.ip,
        &dev.local_key,
        parse_version(&dev.version),
        Duration::from_secs(5),
    )
    .await
    {
        Ok(c) => c,
        Err(e) => return json!({ "ok": false, "error": format!("{e} {APP_CLOSE_HINT}") }),
    };

    let ct = resolve_control_type(&mut client, dev, override_ct).await;
    let _ = send_rf_study_mode(&mut client, exit_cmd, &freq_str).await;
    if let Err(e) = send_rf_study_mode(&mut client, start_cmd, &freq_str).await {
        client.close().await;
        return json!({ "ok": false, "error": format!("Gagal masuk mode rekam RF: {e} {APP_CLOSE_HINT}") });
    }

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let mut captured: Option<String> = None;
    let mut last_hb = Instant::now();
    let mut err_msg: Option<String> = None;

    while Instant::now() < deadline {
        if last_hb.elapsed() >= Duration::from_secs(6) {
            let _ = client.heartbeat().await;
            last_hb = Instant::now();
        }
        let rem = (deadline - Instant::now()).min(Duration::from_secs(1));
        match client.recv_frame(rem).await {
            Ok(Some(f)) if f.cmd == CMD_STATUS => {
                if let Some(dps) = f.payload.get("dps").and_then(Value::as_object) {
                    if let Some(code) = dps
                        .get(DP_LEARNED_ID)
                        .or_else(|| dps.get(DP_LEARNED_REPORT))
                        .and_then(Value::as_str)
                    {
                        if !code.trim().is_empty() {
                            captured = Some(code.trim().to_string());
                            break;
                        }
                    }
                }
            }
            Ok(Some(_)) | Ok(None) => continue,
            Err(e) => {
                err_msg = Some(e);
                break;
            }
        }
    }

    let _ = send_rf_study_mode(&mut client, exit_cmd, &freq_str).await;
    client.close().await;

    if let Some(code) = captured {
        let rf_info = decode_rf_info(&code);
        return json!({
            "ok": true,
            "code": code,
            "rf_info": rf_info,
            "freq": freq_str,
            "control_type": ct,
        });
    }
    if let Some(e) = err_msg {
        return json!({
            "ok": false,
            "error": format!("Gagal merekam RF: {e} {APP_CLOSE_HINT}"),
            "control_type": ct,
        });
    }
    json!({
        "ok": false,
        "error": format!(
            "Timeout ({timeout_secs} dtk): belum ada sinyal RF yang tertangkap. \
             Pastikan remote benar-benar RF 433/315MHz (fixed code, bukan 2.4GHz/Bluetooth), \
             dan tahan/tekan tombol dekat perangkat Tuya."
        ),
        "control_type": ct,
    })
}

pub async fn send_rf(
    dev: &Device,
    code: &str,
    times: u32,
    override_ct: Option<u8>,
) -> Value {
    if let Err(err) = validate_creds(dev) {
        return json!({ "ok": false, "error": err });
    }
    let code = code.trim();
    if code.is_empty() {
        return json!({ "ok": false, "error": "Kode RF Base64 kosong. Rekam tombol RF ini terlebih dahulu." });
    }
    let times = times.clamp(1, 20);
    let t0 = Instant::now();

    let mut client = match TuyaClient::connect(
        &dev.id,
        &dev.ip,
        &dev.local_key,
        parse_version(&dev.version),
        Duration::from_secs(5),
    )
    .await
    {
        Ok(c) => c,
        Err(e) => {
            return json!({
                "ok": false,
                "error": format!("Gagal mengirim RF: {e} {APP_CLOSE_HINT}"),
                "latency_ms": t0.elapsed().as_millis() as u64,
            });
        }
    };

    let ct = resolve_control_type(&mut client, dev, override_ct).await;
    let ver = decode_rf_info(code)
        .and_then(|v| v.get("ver").and_then(Value::as_str).map(str::to_string))
        .unwrap_or_else(|| "2".to_string());

    let cmd = serde_json::to_string(&json!({
        "control": "rfstudy_send",
        "rf_type": "sub_2g",
        "feq": 0,
        "mode": 0,
        "rate": 0,
        "ver": ver,
        "key1": {
            "code": code,
            "times": times,
            "delay": 0,
            "intervals": 0,
            "ver": ver,
        }
    }))
    .unwrap();

    let res = client
        .set_dps(json!({ DP_SEND_IR: cmd }), Duration::from_secs(3))
        .await;
    let latency_ms = t0.elapsed().as_millis() as u64;
    client.close().await;

    match res {
        Ok(()) => json!({
            "ok": true,
            "times": times,
            "control_type": ct,
            "latency_ms": latency_ms,
        }),
        Err(e) => json!({
            "ok": false,
            "error": format!("Gagal mengirim RF: {e} {APP_CLOSE_HINT}"),
            "latency_ms": latency_ms,
        }),
    }
}

pub async fn send_dp(dev: &Device, dp_id: &str, raw_value: &Value) -> Value {
    if let Err(err) = validate_creds(dev) {
        return json!({ "ok": false, "error": err });
    }
    let dp_num: u32 = match dp_id.trim().parse() {
        Ok(n) => n,
        Err(_) => return json!({ "ok": false, "error": format!("DP ID tidak valid: {dp_id}") }),
    };
    let parsed_val = coerce_dp_value(raw_value);
    let t0 = Instant::now();

    let mut client = match TuyaClient::connect(
        &dev.id,
        &dev.ip,
        &dev.local_key,
        parse_version(&dev.version),
        Duration::from_secs(5),
    )
    .await
    {
        Ok(c) => c,
        Err(e) => {
            return json!({
                "ok": false,
                "error": format!("Gagal mengirim DP: {e} {APP_CLOSE_HINT}"),
                "latency_ms": t0.elapsed().as_millis() as u64,
            });
        }
    };

    let res = client
        .set_dps_wait(json!({ dp_num.to_string(): parsed_val }), Duration::from_secs(4))
        .await;
    let latency_ms = t0.elapsed().as_millis() as u64;
    client.close().await;

    match res {
        Ok(raw) => json!({
            "ok": true,
            "dp_id": dp_num,
            "value": parsed_val,
            "raw": raw,
            "latency_ms": latency_ms,
        }),
        Err(e) => json!({
            "ok": false,
            "error": format!("Gagal mengirim DP: {e} {APP_CLOSE_HINT}"),
            "latency_ms": latency_ms,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_leading_one_prefix_without_double_prefixing() {
        assert_eq!(normalize_ir_base64("1AAAA"), "AAAA");
        assert_eq!(normalize_ir_base64("  1AAAA  "), "AAAA");
        assert_eq!(normalize_ir_base64("AAAA"), "AAAA");
        assert_eq!(normalize_ir_base64("1234"), "1234");
        assert_eq!(normalize_ir_base64(""), "");
    }
}
