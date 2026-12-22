//! Pure-Rust Tuya local TCP 6668 protocol client (v3.1 / v3.3).

use std::net::Shutdown;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use aes::Aes128;
use cipher::{block_padding::Pkcs7, BlockDecryptMut, BlockEncryptMut, KeyInit};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

type Aes128EcbEnc = ecb::Encryptor<Aes128>;
type Aes128EcbDec = ecb::Decryptor<Aes128>;

pub const CMD_CONTROL: u32 = 0x07;
pub const CMD_STATUS: u32 = 0x08;
pub const CMD_HEART_BEAT: u32 = 0x09;
pub const CMD_DP_QUERY: u32 = 0x0A;

const PREFIX_55AA: [u8; 4] = [0x00, 0x00, 0x55, 0xAA];
const SUFFIX_AA55: [u8; 4] = [0x00, 0x00, 0xAA, 0x55];
const VERSION_33_HEADER: [u8; 15] = *b"3.3\0\0\0\0\0\0\0\0\0\0\0\0";

#[derive(Debug)]
pub struct TuyaFrame {
    pub seq: u32,
    pub cmd: u32,
    pub retcode: u32,
    pub payload: Value,
}

pub struct TuyaClient {
    stream: TcpStream,
    dev_id: String,
    key: [u8; 16],
    version: f64,
    seq: u32,
    read_buf: Vec<u8>,
}

impl TuyaClient {
    pub async fn connect(
        dev_id: &str,
        ip: &str,
        local_key: &str,
        version: f64,
        timeout: Duration,
    ) -> Result<Self, String> {
        let key_bytes = local_key.as_bytes();
        if key_bytes.len() != 16 {
            return Err(format!(
                "local_key harus tepat 16 karakter (saat ini {} karakter).",
                key_bytes.len()
            ));
        }
        let mut key = [0u8; 16];
        key.copy_from_slice(key_bytes);

        let addr = format!("{ip}:6668");
        let stream = tokio::time::timeout(timeout, TcpStream::connect(&addr))
            .await
            .map_err(|_| format!("Koneksi ke {addr} timeout."))?
            .map_err(|e| format!("Gagal konek ke {addr}: {e}"))?;
        let _ = stream.set_nodelay(true);

        Ok(Self {
            stream,
            dev_id: dev_id.to_string(),
            key,
            version,
            seq: 1,
            read_buf: Vec::with_capacity(4096),
        })
    }

    fn encrypt_ecb(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        let mut buf = vec![0u8; plain.len() + 16];
        buf[..plain.len()].copy_from_slice(plain);
        let ct = Aes128EcbEnc::new((&self.key).into())
            .encrypt_padded_mut::<Pkcs7>(&mut buf, plain.len())
            .map_err(|e| format!("AES encrypt error: {e}"))?;
        Ok(ct.to_vec())
    }

    fn decrypt_ecb(&self, ct: &[u8]) -> Result<Vec<u8>, String> {
        let mut buf = ct.to_vec();
        let pt = Aes128EcbDec::new((&self.key).into())
            .decrypt_padded_mut::<Pkcs7>(&mut buf)
            .map_err(|e| format!("AES decrypt error: {e}"))?;
        Ok(pt.to_vec())
    }

    fn pack_message(&mut self, cmd: u32, payload: &[u8]) -> Vec<u8> {
        let seq = self.seq;
        self.seq = self.seq.wrapping_add(1);
        let length = (payload.len() + 8) as u32;
        let mut msg = Vec::with_capacity(16 + payload.len() + 8);
        msg.extend_from_slice(&PREFIX_55AA);
        msg.extend_from_slice(&seq.to_be_bytes());
        msg.extend_from_slice(&cmd.to_be_bytes());
        msg.extend_from_slice(&length.to_be_bytes());
        msg.extend_from_slice(payload);
        let crc = crc32fast::hash(&msg);
        msg.extend_from_slice(&crc.to_be_bytes());
        msg.extend_from_slice(&SUFFIX_AA55);
        msg
    }

    fn build_payload(&self, cmd: u32, json_body: &Value) -> Result<Vec<u8>, String> {
        let raw = serde_json::to_vec(json_body).map_err(|e| e.to_string())?;
        if self.version >= 3.2 {
            let enc = self.encrypt_ecb(&raw)?;
            if cmd == CMD_CONTROL {
                let mut out = Vec::with_capacity(VERSION_33_HEADER.len() + enc.len());
                out.extend_from_slice(&VERSION_33_HEADER);
                out.extend_from_slice(&enc);
                Ok(out)
            } else {
                Ok(enc)
            }
        } else {
            Ok(raw)
        }
    }

    async fn send_cmd(&mut self, cmd: u32, body: Option<&Value>, timeout: Duration) -> Result<(), String> {
        let payload = match body {
            Some(v) => self.build_payload(cmd, v)?,
            None => Vec::new(),
        };
        let frame = self.pack_message(cmd, &payload);
        tokio::time::timeout(timeout, self.stream.write_all(&frame))
            .await
            .map_err(|_| "Timeout mengirim data ke perangkat.".to_string())?
            .map_err(|e| format!("Gagal mengirim data: {e}"))
    }

    fn try_pop_frame(&mut self) -> Option<TuyaFrame> {
        loop {
            let start = self
                .read_buf
                .windows(4)
                .position(|w| w == PREFIX_55AA)?;
            if start > 0 {
                self.read_buf.drain(..start);
            }
            if self.read_buf.len() < 16 {
                return None;
            }
            let seq = u32::from_be_bytes(self.read_buf[4..8].try_into().ok()?);
            let cmd = u32::from_be_bytes(self.read_buf[8..12].try_into().ok()?);
            let length = u32::from_be_bytes(self.read_buf[12..16].try_into().ok()?) as usize;
            let total = 16 + length;
            if self.read_buf.len() < total {
                return None;
            }
            let raw_frame = self.read_buf.drain(..total).collect::<Vec<u8>>();
            if length < 8 || !raw_frame.ends_with(&SUFFIX_AA55) {
                continue;
            }
            let body = &raw_frame[16..total - 8];
            let (retcode, mut data) = if body.len() >= 4 {
                (u32::from_be_bytes(body[..4].try_into().unwrap()), &body[4..])
            } else {
                (0, body)
            };

            if data.is_empty() {
                return Some(TuyaFrame {
                    seq,
                    cmd,
                    retcode,
                    payload: json!({}),
                });
            }

            // Strip optional 15-byte "3.3\0..." header
            if data.len() >= 15 && (&data[..3] == b"3.3" || &data[..3] == b"3.1") {
                data = &data[15..];
            }

            let decoded = if self.version >= 3.2 {
                if data.starts_with(b"{") {
                    data.to_vec()
                } else {
                    self.decrypt_ecb(data).unwrap_or_else(|_| data.to_vec())
                }
            } else {
                data.to_vec()
            };

            let payload = serde_json::from_slice::<Value>(&decoded).unwrap_or_else(|_| {
                let txt = String::from_utf8_lossy(&decoded).to_string();
                json!({ "raw": txt })
            });

            return Some(TuyaFrame {
                seq,
                cmd,
                retcode,
                payload,
            });
        }
    }

    pub async fn recv_frame(&mut self, timeout: Duration) -> Result<Option<TuyaFrame>, String> {
        if let Some(frame) = self.try_pop_frame() {
            return Ok(Some(frame));
        }
        let deadline = Instant::now() + timeout;
        let mut chunk = [0u8; 4096];
        while Instant::now() < deadline {
            let rem = deadline - Instant::now();
            match tokio::time::timeout(rem, self.stream.read(&mut chunk)).await {
                Ok(Ok(0)) => return Err("Koneksi ditutup oleh perangkat Tuya.".to_string()),
                Ok(Ok(n)) => {
                    self.read_buf.extend_from_slice(&chunk[..n]);
                    if let Some(frame) = self.try_pop_frame() {
                        return Ok(Some(frame));
                    }
                }
                Ok(Err(e)) => return Err(format!("Gagal membaca socket: {e}")),
                Err(_) => return Ok(None),
            }
        }
        Ok(None)
    }

    fn now_ts() -> String {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs().to_string())
            .unwrap_or_else(|_| "0".to_string())
    }

    pub async fn status(&mut self, timeout: Duration) -> Result<Value, String> {
        let body = json!({
            "gwId": self.dev_id,
            "devId": self.dev_id,
            "uid": self.dev_id,
            "t": Self::now_ts(),
        });
        self.send_cmd(CMD_DP_QUERY, Some(&body), timeout).await?;
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let rem = deadline - Instant::now();
            match self.recv_frame(rem).await? {
                Some(f) if f.cmd == CMD_DP_QUERY || f.cmd == CMD_STATUS => return Ok(f.payload),
                Some(_) => continue,
                None => break,
            }
        }
        Err("Timeout menunggu respon status dari perangkat Tuya.".to_string())
    }

    pub async fn set_dps(&mut self, dps: Value, timeout: Duration) -> Result<(), String> {
        let body = json!({
            "devId": self.dev_id,
            "uid": self.dev_id,
            "t": Self::now_ts(),
            "dps": dps,
        });
        self.send_cmd(CMD_CONTROL, Some(&body), timeout).await
    }

    pub async fn set_dps_wait(&mut self, dps: Value, timeout: Duration) -> Result<Value, String> {
        self.set_dps(dps, timeout).await?;
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            let rem = deadline - Instant::now();
            match self.recv_frame(rem).await? {
                Some(f) if f.cmd == CMD_STATUS || f.cmd == CMD_CONTROL => return Ok(f.payload),
                Some(_) => continue,
                None => break,
            }
        }
        Ok(json!({ "ok": true }))
    }

    pub async fn heartbeat(&mut self) -> Result<(), String> {
        self.send_cmd(CMD_HEART_BEAT, None, Duration::from_secs(2)).await
    }

    pub async fn close(mut self) {
        let _ = self.stream.shutdown().await;
    }

    pub fn close_sync(&mut self) {
        let _ = self.stream.try_write(&[]);
        let _ = Shutdown::Both;
    }
}
