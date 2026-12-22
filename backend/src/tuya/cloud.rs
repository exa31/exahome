//! Optional one-time Tuya Cloud OpenAPI device & local_key fetcher.

use std::time::{SystemTime, UNIX_EPOCH};

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloudDevice {
    pub id: String,
    pub name: String,
    pub local_key: String,
    pub product_key: String,
    pub category: String,
    pub ip: String,
}

fn region_host(region: &str) -> &'static str {
    match region.trim().to_ascii_lowercase().as_str() {
        "us" => "https://openapi.tuyaus.com",
        "eu" => "https://openapi.tuyaeu.com",
        "in" => "https://openapi.tuyain.com",
        "cn" => "https://openapi.tuyacn.com",
        _ => "https://openapi-sg.iotbing.com",
    }
}

fn timestamp_ms() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis().to_string())
        .unwrap_or_else(|_| "0".to_string())
}

fn sign(
    api_key: &str,
    api_secret: &str,
    token: Option<&str>,
    ts: &str,
    method: &str,
    path_and_query: &str,
    body: &str,
) -> String {
    let body_hash = hex::encode(Sha256::digest(body.as_bytes()));
    let string_to_sign = format!("{method}\n{body_hash}\n\n{path_and_query}");
    let payload = match token {
        Some(tok) => format!("{api_key}{tok}{ts}{string_to_sign}"),
        None => format!("{api_key}{ts}{string_to_sign}"),
    };
    let mut mac = HmacSha256::new_from_slice(api_secret.as_bytes()).expect("hmac key");
    mac.update(payload.as_bytes());
    hex::encode_upper(mac.finalize().into_bytes())
}

pub async fn fetch_cloud_devices(region: &str, api_key: &str, api_secret: &str) -> Value {
    let api_key = api_key.trim();
    let api_secret = api_secret.trim();
    if api_key.is_empty() || api_secret.is_empty() {
        return json!({ "ok": false, "error": "API Key (Access ID) dan API Secret wajib diisi." });
    }

    let host = region_host(region);
    let client = match reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .build()
    {
        Ok(c) => c,
        Err(e) => return json!({ "ok": false, "error": format!("HTTP client error: {e}") }),
    };

    // 1. Fetch token
    let ts = timestamp_ms();
    let token_path = "/v1.0/token?grant_type=1";
    let token_sig = sign(api_key, api_secret, None, &ts, "GET", token_path, "");
    let token_resp: Value = match client
        .get(format!("{host}{token_path}"))
        .header("client_id", api_key)
        .header("sign", token_sig)
        .header("t", &ts)
        .header("sign_method", "HMAC-SHA256")
        .send()
        .await
    {
        Ok(r) => match r.json().await {
            Ok(v) => v,
            Err(e) => return json!({ "ok": false, "error": format!("Gagal membaca respon token: {e}") }),
        },
        Err(e) => return json!({ "ok": false, "error": format!("Gagal menghubungi Tuya Cloud: {e}") }),
    };

    if token_resp.get("success").and_then(Value::as_bool) != Some(true) {
        return json!({
            "ok": false,
            "error": format!("Tuya Cloud menolak kredensial: {token_resp}"),
        });
    }

    let access_token = match token_resp
        .get("result")
        .and_then(|r| r.get("access_token"))
        .and_then(Value::as_str)
    {
        Some(t) => t.to_string(),
        None => return json!({ "ok": false, "error": "access_token tidak ditemukan di respon." }),
    };

    let uid = token_resp
        .get("result")
        .and_then(|r| r.get("uid"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    // 2. Fetch devices via user endpoint (fallback to iot-01 list)
    let dev_path = if !uid.is_empty() {
        format!("/v1.0/users/{uid}/devices")
    } else {
        "/v1.0/iot-01/associated-users/devices?size=100".to_string()
    };

    let ts2 = timestamp_ms();
    let dev_sig = sign(api_key, api_secret, Some(&access_token), &ts2, "GET", &dev_path, "");
    let dev_resp: Value = match client
        .get(format!("{host}{dev_path}"))
        .header("client_id", api_key)
        .header("access_token", &access_token)
        .header("sign", dev_sig)
        .header("t", &ts2)
        .header("sign_method", "HMAC-SHA256")
        .send()
        .await
    {
        Ok(r) => match r.json().await {
            Ok(v) => v,
            Err(e) => return json!({ "ok": false, "error": format!("Gagal membaca daftar device: {e}") }),
        },
        Err(e) => return json!({ "ok": false, "error": format!("Gagal menarik device: {e}") }),
    };

    if dev_resp.get("success").and_then(Value::as_bool) != Some(true) {
        return json!({
            "ok": false,
            "error": format!("Gagal menarik device dari Tuya Cloud: {dev_resp}"),
        });
    }

    let arr = dev_resp
        .get("result")
        .and_then(|r| {
            if r.is_array() {
                r.as_array()
            } else {
                r.get("devices").and_then(Value::as_array)
            }
        })
        .cloned()
        .unwrap_or_default();

    let mut devices = Vec::new();
    for item in arr {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            continue;
        };
        devices.push(CloudDevice {
            id: id.to_string(),
            name: item
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(id)
                .to_string(),
            local_key: item
                .get("local_key")
                .or_else(|| item.get("key"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            product_key: item
                .get("product_id")
                .or_else(|| item.get("product_key"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            category: item
                .get("category")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
            ip: item
                .get("ip")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string(),
        });
    }

    json!({ "ok": true, "devices": devices })
}
