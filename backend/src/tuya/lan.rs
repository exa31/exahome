//! Tuya LAN UDP broadcast scanner (ports 6666 v3.1, 6667 v3.3/3.4, 7000 v3.5).

use std::collections::BTreeMap;
use std::net::{SocketAddr, UdpSocket as StdUdpSocket};
use std::time::{Duration, Instant};

use aes::Aes128;
use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes128Gcm, Nonce,
};
use cipher::{block_padding::Pkcs7, BlockDecryptMut};
use md5::{Digest, Md5};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::net::UdpSocket;

type Aes128EcbDec = ecb::Decryptor<Aes128>;

pub const TUYA_UDP_PORTS: [u16; 3] = [6666, 6667, 7000];

pub fn udp_key() -> [u8; 16] {
    let mut hasher = Md5::new();
    hasher.update(b"yGAdlopoPVldABfn");
    let res = hasher.finalize();
    let mut out = [0u8; 16];
    out.copy_from_slice(&res);
    out
}

pub fn decrypt_udp_packet(port: u16, data: &[u8]) -> Option<Value> {
    let key = udp_key();
    if data.starts_with(&[0x00, 0x00, 0x55, 0xAA]) && data.len() > 28 {
        let payload = &data[20..data.len() - 8];
        let raw_bytes = if port == 6666 {
            payload.to_vec()
        } else {
            let mut buf = payload.to_vec();
            let pt = Aes128EcbDec::new((&key).into())
                .decrypt_padded_mut::<Pkcs7>(&mut buf)
                .ok()?;
            pt.to_vec()
        };
        let v: Value = serde_json::from_slice(&raw_bytes).ok()?;
        return v.is_object().then_some(v);
    }

    if data.starts_with(&[0x00, 0x00, 0x66, 0x99]) && data.len() > 46 {
        let aad = &data[4..18];
        let body = &data[18..data.len() - 4];
        if body.len() < 12 + 16 {
            return None;
        }
        let nonce = Nonce::from_slice(&body[..12]);
        let ct = &body[12..];
        let cipher = Aes128Gcm::new((&key).into());
        let mut pt = cipher
            .decrypt(nonce, Payload { msg: ct, aad })
            .ok()?;
        if !pt.starts_with(b"{") {
            if let Some(pos) = pt.iter().position(|&b| b == b'{') {
                pt.drain(..pos);
            }
        }
        let v: Value = serde_json::from_slice(&pt).ok()?;
        return v.is_object().then_some(v);
    }

    None
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannedDevice {
    pub id: String,
    pub ip: String,
    pub version: String,
    pub product_key: String,
    pub active: Option<Value>,
    pub encrypt: Option<Value>,
    pub udp_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScannedApp {
    pub ip: String,
    pub udp_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanResult {
    pub devices: Vec<ScannedDevice>,
    pub apps: Vec<ScannedApp>,
    pub errors: Vec<String>,
    pub duration_s: f64,
}

pub async fn scan_lan(timeout_secs: f64) -> ScanResult {
    let clamped = timeout_secs.clamp(2.0, 20.0);
    let mut errors = Vec::new();
    let mut sockets = Vec::new();

    for port in TUYA_UDP_PORTS {
        match StdUdpSocket::bind(SocketAddr::from(([0, 0, 0, 0], port))) {
            Ok(std_sock) => {
                let _ = std_sock.set_nonblocking(true);
                match UdpSocket::from_std(std_sock) {
                    Ok(sock) => sockets.push((port, sock)),
                    Err(e) => errors.push(format!("UDP {port}: {e}")),
                }
            }
            Err(e) => errors.push(format!("UDP {port}: {e}")),
        }
    }

    let mut devices: BTreeMap<String, ScannedDevice> = BTreeMap::new();
    let mut apps: BTreeMap<String, ScannedApp> = BTreeMap::new();
    let (tx, mut rx) = tokio::sync::mpsc::channel::<(u16, String, Vec<u8>)>(128);
    let deadline = Instant::now() + Duration::from_secs_f64(clamped);

    let mut handles = Vec::new();
    for (port, sock) in sockets {
        let tx = tx.clone();
        handles.push(tokio::spawn(async move {
            let mut buf = [0u8; 4096];
            loop {
                let now = Instant::now();
                if now >= deadline {
                    break;
                }
                let rem = (deadline - now).min(Duration::from_millis(300));
                match tokio::time::timeout(rem, sock.recv_from(&mut buf)).await {
                    Ok(Ok((n, addr))) => {
                        let _ = tx.send((port, addr.ip().to_string(), buf[..n].to_vec())).await;
                    }
                    Ok(Err(_)) => break,
                    Err(_) => continue,
                }
            }
        }));
    }
    drop(tx);

    while let Some((port, ip, data)) = rx.recv().await {
        let Some(payload) = decrypt_udp_packet(port, &data) else {
            continue;
        };
        if let Some(gw_id) = payload.get("gwId").and_then(Value::as_str) {
            devices.insert(
                gw_id.to_string(),
                ScannedDevice {
                    id: gw_id.to_string(),
                    ip: payload
                        .get("ip")
                        .and_then(Value::as_str)
                        .unwrap_or(&ip)
                        .to_string(),
                    version: payload
                        .get("version")
                        .and_then(Value::as_str)
                        .unwrap_or("3.3")
                        .to_string(),
                    product_key: payload
                        .get("productKey")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                    active: payload.get("active").cloned(),
                    encrypt: payload.get("encrypt").cloned(),
                    udp_port: port,
                },
            );
        } else if payload.get("from").and_then(Value::as_str) == Some("app") {
            let app_ip = payload
                .get("ip")
                .and_then(Value::as_str)
                .unwrap_or(&ip)
                .to_string();
            apps.insert(
                app_ip.clone(),
                ScannedApp {
                    ip: app_ip,
                    udp_port: port,
                },
            );
        }
    }

    for h in handles {
        let _ = h.await;
    }

    ScanResult {
        devices: devices.into_values().collect(),
        apps: apps.into_values().collect(),
        errors,
        duration_s: (clamped * 10.0).round() / 10.0,
    }
}

pub fn get_lan_ip() -> String {
    let sock = match StdUdpSocket::bind("0.0.0.0:0") {
        Ok(s) => s,
        Err(_) => return "127.0.0.1".to_string(),
    };
    if sock.connect("8.8.8.8:80").is_ok() {
        if let Ok(addr) = sock.local_addr() {
            return addr.ip().to_string();
        }
    }
    "127.0.0.1".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use cipher::BlockEncryptMut;

    type Aes128EcbEnc = ecb::Encryptor<Aes128>;

    fn make_55aa(payload: &[u8]) -> Vec<u8> {
        let mut out = vec![0x00, 0x00, 0x55, 0xAA];
        out.extend_from_slice(&[0u8; 16]);
        out.extend_from_slice(payload);
        out.extend_from_slice(&[0u8; 8]);
        out
    }

    #[test]
    fn decrypts_v31_v33_v35() {
        let v31 = serde_json::json!({"gwId":"dev1","ip":"192.168.1.20","version":"3.1"});
        let pkt31 = make_55aa(v31.to_string().as_bytes());
        assert_eq!(decrypt_udp_packet(6666, &pkt31), Some(v31));

        let v33 = serde_json::json!({"gwId":"dev33","ip":"192.168.1.11","version":"3.3","productKey":"pk"});
        let raw33 = v33.to_string();
        let key = udp_key();
        let mut buf = vec![0u8; raw33.len() + 16];
        buf[..raw33.len()].copy_from_slice(raw33.as_bytes());
        let ct = Aes128EcbEnc::new((&key).into())
            .encrypt_padded_mut::<Pkcs7>(&mut buf, raw33.len())
            .unwrap();
        assert_eq!(decrypt_udp_packet(6667, &make_55aa(ct)), Some(v33));

        let v35 = serde_json::json!({"from":"app","ip":"192.168.1.5"});
        let mut aad = [0u8; 14];
        aad[5] = 1;
        aad[9] = 0x25;
        let iv = [1u8; 12];
        let mut pt = vec![0u8; 4];
        pt.extend_from_slice(v35.to_string().as_bytes());
        let ct35 = Aes128Gcm::new((&key).into())
            .encrypt(Nonce::from_slice(&iv), Payload { msg: &pt, aad: &aad })
            .unwrap();
        let mut pkt35 = vec![0x00, 0x00, 0x66, 0x99];
        pkt35.extend_from_slice(&aad);
        pkt35.extend_from_slice(&iv);
        pkt35.extend_from_slice(&ct35);
        pkt35.extend_from_slice(&[0x00, 0x00, 0x99, 0x66]);
        assert_eq!(decrypt_udp_packet(7000, &pkt35), Some(v35));

        assert_eq!(decrypt_udp_packet(6667, b"garbage"), None);
    }
}
