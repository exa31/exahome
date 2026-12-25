//! Pluggable multi-brand AC IR protocol registry and auto-detector.
//! Supports: Midea (48-bit), LG (28-bit), and Gree YAW1F (67-bit).

use serde::Serialize;

use crate::midea;

#[derive(Debug, Clone, Serialize)]
pub struct AcProtocolMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub temp_min: i32,
    pub temp_max: i32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DetectedProtocol {
    pub protocol: String,
    pub name: String,
    pub power: bool,
    pub temp: i32,
    pub mode: String,
    pub fan: String,
    pub summary: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct IrInspection {
    pub pulse_count: usize,
    pub header_us: Option<(u16, u16)>,
    pub frames_hex: Vec<String>,
    pub preview: String,
    pub detected_protocol: Option<DetectedProtocol>,
}

#[derive(Debug, Clone, Serialize)]
pub struct IrComparison {
    pub identical: bool,
    pub verdict: &'static str,
    pub reason: String,
    pub first_preview: String,
    pub second_preview: String,
    pub diff_summary: String,
}

const PROTOCOLS: &[AcProtocolMeta] = &[
    AcProtocolMeta {
        id: "midea",
        name: "Midea / Comfee / Polytron OEM",
        temp_min: 17,
        temp_max: 30,
    },
    AcProtocolMeta {
        id: "lg",
        name: "LG AC (28-bit)",
        temp_min: 18,
        temp_max: 30,
    },
    AcProtocolMeta {
        id: "gree",
        name: "Gree / Changhong / Coocaa OEM",
        temp_min: 16,
        temp_max: 30,
    },
];

pub fn list_protocols() -> Vec<AcProtocolMeta> {
    PROTOCOLS.to_vec()
}

pub fn is_known_protocol(proto: &str) -> bool {
    let norm = proto.trim().to_ascii_lowercase();
    PROTOCOLS.iter().any(|p| p.id == norm)
}

pub fn protocol_meta(proto: &str) -> Option<&'static AcProtocolMeta> {
    let norm = proto.trim().to_ascii_lowercase();
    PROTOCOLS.iter().find(|p| p.id == norm)
}

pub fn protocol_temp_bounds(proto: &str) -> (i32, i32) {
    protocol_meta(proto)
        .map(|m| (m.temp_min, m.temp_max))
        .unwrap_or((16, 30))
}

fn cap(s: &str) -> String {
    let mut ch = s.chars();
    match ch.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + ch.as_str(),
    }
}

fn build_summary(name: &str, power: bool, temp: i32, mode: &str, fan: &str) -> String {
    if power {
        format!("{name} • ON {}°C {} Fan {}", temp, cap(mode), cap(fan))
    } else {
        format!("{name} • OFF")
    }
}

pub fn encode_ac(
    proto: &str,
    power: bool,
    temp: i32,
    mode: &str,
    fan: &str,
) -> Result<String, String> {
    match proto.trim().to_ascii_lowercase().as_str() {
        "midea" => Ok(midea::encode_midea_ac(power, temp, mode, fan)),
        "lg" => Ok(encode_lg_ac(power, temp, mode, fan)),
        "gree" => Ok(encode_gree_ac(power, temp, mode, fan)),
        other => Err(format!("Protokol AC tidak didukung: '{other}'.")),
    }
}

pub fn detect_ir_protocol(code_b64: &str) -> Option<DetectedProtocol> {
    let pulses = midea::base64_to_pulses(code_b64).ok()?;
    if pulses.len() < 50 {
        return None;
    }
    detect_midea(code_b64, &pulses)
        .or_else(|| detect_lg(&pulses))
        .or_else(|| detect_gree(&pulses))
}

// ---------------------------------------------------------------------------
// Midea 48-bit (delegates frame encode/decode to crate::midea)
// ---------------------------------------------------------------------------

fn midea_nibble_to_temp(nib: u8) -> Option<i32> {
    match nib & 0x0F {
        0x0 => Some(17),
        0x1 => Some(18),
        0x3 => Some(19),
        0x2 => Some(20),
        0x6 => Some(21),
        0x7 => Some(22),
        0x5 => Some(23),
        0x4 => Some(24),
        0xC => Some(25),
        0xD => Some(26),
        0x9 => Some(27),
        0x8 => Some(28),
        0xA => Some(29),
        0xB => Some(30),
        0xE => Some(25), // fan-only sentinel
        _ => None,
    }
}

fn detect_midea(code_b64: &str, pulses: &[u16]) -> Option<DetectedProtocol> {
    let hm = pulses.first().copied()?;
    let hs = pulses.get(1).copied()?;
    if !(3500..=5300).contains(&hm) || !(3500..=5300).contains(&hs) {
        return None;
    }
    let frames = midea::decode_midea_frames(code_b64).ok()?;
    let frame = frames.first().copied()?;
    if frame[0] != 0xB2 || frame[1] != 0x4D || frame[2] != !frame[3] || frame[4] != !frame[5] {
        return None;
    }
    let meta = protocol_meta("midea")?;
    if frame == [0xB2, 0x4D, 0x7B, 0x84, 0xE0, 0x1F] {
        return Some(DetectedProtocol {
            protocol: meta.id.to_string(),
            name: meta.name.to_string(),
            power: false,
            temp: 25,
            mode: "cool".to_string(),
            fan: "auto".to_string(),
            summary: build_summary(meta.name, false, 25, "cool", "auto"),
        });
    }
    let temp_nib = (frame[4] >> 4) & 0x0F;
    let mode_bits = frame[4] & 0x0C;
    let mode = match mode_bits {
        0x00 => "cool",
        0x04 => {
            if temp_nib == 0xE {
                "fan"
            } else {
                "dry"
            }
        }
        0x08 => "auto",
        0x0C => "heat",
        _ => "cool",
    };
    let temp = midea_nibble_to_temp(temp_nib).unwrap_or(25);
    let fan = match frame[2] {
        0x9F => "low",
        0x5F => "med",
        0x3F => "high",
        _ => "auto",
    };
    Some(DetectedProtocol {
        protocol: meta.id.to_string(),
        name: meta.name.to_string(),
        power: true,
        temp,
        mode: mode.to_string(),
        fan: fan.to_string(),
        summary: build_summary(meta.name, true, temp, mode, fan),
    })
}

// ---------------------------------------------------------------------------
// LG AC 28-bit
// ---------------------------------------------------------------------------

const LG_HEADER_MARK: u16 = 8500;
const LG_HEADER_SPACE: u16 = 4250;
const LG_BIT_MARK: u16 = 550;
const LG_ZERO_SPACE: u16 = 550;
const LG_ONE_SPACE: u16 = 1600;
const LG_TRAIL_SPACE: u16 = 30000;
const LG_OFF_CODE: u32 = 0x88C0051;

pub fn encode_lg_ac(power: bool, temp: i32, mode: &str, fan: &str) -> String {
    let raw: u32 = if !power {
        LG_OFF_CODE
    } else {
        let mode_nib: u32 = match mode.trim().to_ascii_lowercase().as_str() {
            "cool" => 0,
            "dry" => 1,
            "fan" => 2,
            "auto" => 3,
            "heat" => 4,
            _ => 0,
        };
        let temp_nib: u32 = (temp.clamp(18, 30) - 15) as u32;
        let fan_nib: u32 = match fan.trim().to_ascii_lowercase().as_str() {
            "low" => 0,
            "med" => 2,
            "high" => 4,
            "auto" => 5,
            _ => 5,
        };
        let n6 = 0x8u32;
        let n5 = 0x8u32;
        let n4 = 0x0u32;
        let n3 = mode_nib & 0xF;
        let n2 = temp_nib & 0xF;
        let n1 = fan_nib & 0xF;
        let n0 = (n4 + n3 + n2 + n1) & 0xF;
        (n6 << 24) | (n5 << 20) | (n4 << 16) | (n3 << 12) | (n2 << 8) | (n1 << 4) | n0
    };

    let mut pulses = Vec::with_capacity(60);
    pulses.push(LG_HEADER_MARK);
    pulses.push(LG_HEADER_SPACE);
    for bit in (0..28).rev() {
        pulses.push(LG_BIT_MARK);
        pulses.push(if (raw >> bit) & 1 == 1 {
            LG_ONE_SPACE
        } else {
            LG_ZERO_SPACE
        });
    }
    pulses.push(LG_BIT_MARK);
    pulses.push(LG_TRAIL_SPACE);
    midea::pulses_to_base64(&pulses)
}

fn detect_lg(pulses: &[u16]) -> Option<DetectedProtocol> {
    if pulses.len() < 58 {
        return None;
    }
    let hm = pulses[0];
    let hs = pulses[1];
    let standard_hdr = (7300..=9700).contains(&hm) && (3450..=5050).contains(&hs);
    let alt_hdr = (2600..=3800).contains(&hm) && (8600..=11000).contains(&hs);
    if !standard_hdr && !alt_hdr {
        return None;
    }
    let mut raw: u32 = 0;
    for i in 0..28 {
        let gap = pulses.get(2 + i * 2 + 1).copied()?;
        raw = (raw << 1) | if gap > 1000 { 1 } else { 0 };
    }
    let n6 = (raw >> 24) & 0xF;
    let n5 = (raw >> 20) & 0xF;
    let n4 = (raw >> 16) & 0xF;
    let n3 = (raw >> 12) & 0xF;
    let n2 = (raw >> 8) & 0xF;
    let n1 = (raw >> 4) & 0xF;
    let n0 = raw & 0xF;
    if n6 != 0x8 || n5 != 0x8 {
        return None;
    }
    let expected_sum = (n4 + n3 + n2 + n1) & 0xF;
    if n0 != expected_sum {
        return None;
    }
    let meta = protocol_meta("lg")?;
    if raw == LG_OFF_CODE || n4 == 0xC {
        return Some(DetectedProtocol {
            protocol: meta.id.to_string(),
            name: meta.name.to_string(),
            power: false,
            temp: 25,
            mode: "cool".to_string(),
            fan: "auto".to_string(),
            summary: build_summary(meta.name, false, 25, "cool", "auto"),
        });
    }
    let mode = match n3 {
        0 => "cool",
        1 => "dry",
        2 => "fan",
        3 => "auto",
        4 => "heat",
        _ => "cool",
    };
    let temp = (n2 as i32 + 15).clamp(18, 30);
    let fan = match n1 {
        0 => "low",
        2 => "med",
        4 => "high",
        _ => "auto",
    };
    Some(DetectedProtocol {
        protocol: meta.id.to_string(),
        name: meta.name.to_string(),
        power: true,
        temp,
        mode: mode.to_string(),
        fan: fan.to_string(),
        summary: build_summary(meta.name, true, temp, mode, fan),
    })
}

// ---------------------------------------------------------------------------
// Gree YAW1F 67-bit
// ---------------------------------------------------------------------------

const GREE_HEADER_MARK: u16 = 9000;
const GREE_HEADER_SPACE: u16 = 4500;
const GREE_BIT_MARK: u16 = 620;
const GREE_ZERO_SPACE: u16 = 540;
const GREE_ONE_SPACE: u16 = 1660;
const GREE_GAP_SPACE: u16 = 20000;
const GREE_TRAIL_SPACE: u16 = 30000;

fn gree_checksum(b: &[u8; 8]) -> u8 {
    let sum = (b[0] & 0x0F)
        .wrapping_add(b[1] & 0x0F)
        .wrapping_add(b[2] & 0x0F)
        .wrapping_add(b[3] & 0x0F)
        .wrapping_add((b[4] & 0xF0) >> 4)
        .wrapping_add((b[5] & 0xF0) >> 4)
        .wrapping_add((b[6] & 0xF0) >> 4)
        .wrapping_add(10);
    sum & 0x0F
}

pub fn encode_gree_ac(power: bool, temp: i32, mode: &str, fan: &str) -> String {
    let mode_bits: u8 = match mode.trim().to_ascii_lowercase().as_str() {
        "auto" => 0,
        "cool" => 1,
        "dry" => 2,
        "fan" => 3,
        "heat" => 4,
        _ => 1,
    };
    let fan_bits: u8 = match fan.trim().to_ascii_lowercase().as_str() {
        "auto" => 0,
        "low" => 1,
        "med" => 2,
        "high" => 3,
        _ => 0,
    };
    let mut b = [0u8; 8];
    b[0] = mode_bits | if power { 0x08 } else { 0x00 } | (fan_bits << 4);
    b[1] = (temp.clamp(16, 30) - 16) as u8;
    b[2] = 0x00;
    b[3] = 0x50;
    b[4] = 0x00;
    b[5] = 0x00;
    b[6] = 0x00;
    b[7] = gree_checksum(&b) << 4;

    let mut pulses = Vec::with_capacity(142);
    pulses.push(GREE_HEADER_MARK);
    pulses.push(GREE_HEADER_SPACE);
    // First 32 data bits (bytes 0..4, LSB-first)
    for &byte in &b[0..4] {
        for bit in 0..8 {
            pulses.push(GREE_BIT_MARK);
            pulses.push(if (byte >> bit) & 1 == 1 {
                GREE_ONE_SPACE
            } else {
                GREE_ZERO_SPACE
            });
        }
    }
    // 3 footer bits: 0, 1, 0
    for fbit in [0u8, 1u8, 0u8] {
        pulses.push(GREE_BIT_MARK);
        pulses.push(if fbit == 1 {
            GREE_ONE_SPACE
        } else {
            GREE_ZERO_SPACE
        });
    }
    // Gap
    pulses.push(GREE_BIT_MARK);
    pulses.push(GREE_GAP_SPACE);
    // Second 32 data bits (bytes 4..8, LSB-first)
    for &byte in &b[4..8] {
        for bit in 0..8 {
            pulses.push(GREE_BIT_MARK);
            pulses.push(if (byte >> bit) & 1 == 1 {
                GREE_ONE_SPACE
            } else {
                GREE_ZERO_SPACE
            });
        }
    }
    pulses.push(GREE_BIT_MARK);
    pulses.push(GREE_TRAIL_SPACE);
    midea::pulses_to_base64(&pulses)
}

fn detect_gree(pulses: &[u16]) -> Option<DetectedProtocol> {
    if pulses.len() < 138 {
        return None;
    }
    let hm = pulses[0];
    let hs = pulses[1];
    if !(7800..=10200).contains(&hm) || !(3700..=5300).contains(&hs) {
        return None;
    }
    let gap_space = pulses.get(2 + 35 * 2 + 1).copied()?;
    if gap_space < 10000 {
        return None;
    }
    let mut b = [0u8; 8];
    // First 32 bits LSB-first -> bytes 0..4
    for byte_idx in 0..4 {
        let mut val = 0u8;
        for bit in 0..8 {
            let i = byte_idx * 8 + bit;
            let sp = pulses.get(2 + i * 2 + 1).copied()?;
            if sp > 1100 {
                val |= 1 << bit;
            }
        }
        b[byte_idx] = val;
    }
    // Check 3 footer bits == 0, 1, 0
    let f0 = pulses.get(2 + 32 * 2 + 1).copied()?;
    let f1 = pulses.get(2 + 33 * 2 + 1).copied()?;
    let f2 = pulses.get(2 + 34 * 2 + 1).copied()?;
    if f0 > 1100 || f1 <= 1100 || f2 > 1100 {
        return None;
    }
    // Second 32 bits LSB-first -> bytes 4..8
    let offset2 = 2 + 35 * 2 + 2;
    for byte_idx in 0..4 {
        let mut val = 0u8;
        for bit in 0..8 {
            let i = byte_idx * 8 + bit;
            let sp = pulses.get(offset2 + i * 2 + 1).copied()?;
            if sp > 1100 {
                val |= 1 << bit;
            }
        }
        b[4 + byte_idx] = val;
    }
    let expected = gree_checksum(&b);
    if (b[7] >> 4) != expected {
        return None;
    }
    let meta = protocol_meta("gree")?;
    let power = (b[0] & 0x08) != 0;
    let mode = match b[0] & 0x07 {
        0 => "auto",
        1 => "cool",
        2 => "dry",
        3 => "fan",
        4 => "heat",
        _ => "cool",
    };
    let fan = match (b[0] >> 4) & 0x03 {
        0 => "auto",
        1 => "low",
        2 => "med",
        3 => "high",
        _ => "auto",
    };
    let temp = (16 + (b[1] & 0x0F) as i32).clamp(16, 30);
    Some(DetectedProtocol {
        protocol: meta.id.to_string(),
        name: meta.name.to_string(),
        power,
        temp,
        mode: mode.to_string(),
        fan: fan.to_string(),
        summary: build_summary(meta.name, power, temp, mode, fan),
    })
}

// ---------------------------------------------------------------------------
// IR Frame Inspector & Jitter-Tolerant 2-Tap Comparator
// ---------------------------------------------------------------------------

fn format_bytes_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect::<Vec<_>>()
        .join(" ")
}

fn extract_frames_hex(pulses: &[u16]) -> Vec<String> {
    if pulses.len() < 4 {
        return Vec::new();
    }
    // 1. Midea-family 48-bit frames (handles B2 4D, B9 46, D5 xx, AI 3-frame bursts)
    if (3500..=5500).contains(&pulses[0]) && (3500..=5500).contains(&pulses[1]) {
        let mut out = Vec::new();
        for start in (0..pulses.len()).step_by(100) {
            let chunk = &pulses[start..pulses.len().min(start + 100)];
            if chunk.len() < 98 {
                break;
            }
            if !(3500..=5500).contains(&chunk[0]) || !(3500..=5500).contains(&chunk[1]) {
                break;
            }
            let mut frame = [0u8; 6];
            for byte_idx in 0..6 {
                let mut val = 0u8;
                for bit_idx in 0..8 {
                    let gap = chunk[2 + (byte_idx * 8 + bit_idx) * 2 + 1];
                    val = (val << 1) | if gap > 1000 { 1 } else { 0 };
                }
                frame[byte_idx] = val;
            }
            out.push(format_bytes_hex(&frame));
        }
        if !out.is_empty() {
            return out;
        }
    }

    // 2. Generic pulse-distance framing (split on gaps > 3000µs, threshold 1000µs)
    let mut frames = Vec::new();
    let mut cur_bits: Vec<u8> = Vec::new();
    let flush_bits = |bits: &mut Vec<u8>, out: &mut Vec<String>| {
        if bits.len() >= 8 {
            let mut bytes = Vec::with_capacity((bits.len() + 7) / 8);
            for chunk in bits.chunks(8) {
                let mut val = 0u8;
                for &b in chunk {
                    val = (val << 1) | b;
                }
                if chunk.len() < 8 {
                    val <<= 8 - chunk.len();
                }
                bytes.push(val);
            }
            out.push(format_bytes_hex(&bytes));
        }
        bits.clear();
    };

    let mut i = 2; // skip leading header mark/space
    while i + 1 < pulses.len() {
        let mark = pulses[i];
        let space = pulses[i + 1];
        if mark > 2500 {
            flush_bits(&mut cur_bits, &mut frames);
            i += 2;
            continue;
        }
        if space > 3000 {
            flush_bits(&mut cur_bits, &mut frames);
            i += 2;
            continue;
        }
        cur_bits.push(if space > 1000 { 1 } else { 0 });
        i += 2;
    }
    flush_bits(&mut cur_bits, &mut frames);
    frames
}

pub fn inspect_ir_code(code_b64: &str) -> Option<IrInspection> {
    let clean = crate::tuya::ir_rf::normalize_ir_base64(code_b64);
    let pulses = midea::base64_to_pulses(clean).ok()?;
    let header_us = if pulses.len() >= 2 {
        Some((pulses[0], pulses[1]))
    } else {
        None
    };
    let frames_hex = extract_frames_hex(&pulses);
    let mut unique: Vec<String> = Vec::new();
    for f in &frames_hex {
        if !unique.contains(f) {
            unique.push(f.clone());
        }
    }
    let preview = if !unique.is_empty() {
        unique.into_iter().take(2).collect::<Vec<_>>().join(" | ")
    } else {
        format!("{} pulses", pulses.len())
    };
    Some(IrInspection {
        pulse_count: pulses.len(),
        header_us,
        frames_hex,
        preview,
        detected_protocol: detect_ir_protocol(clean),
    })
}

pub fn compare_ir_codes(code_a: &str, code_b: &str) -> Result<IrComparison, String> {
    let clean_a = crate::tuya::ir_rf::normalize_ir_base64(code_a);
    let clean_b = crate::tuya::ir_rf::normalize_ir_base64(code_b);
    let pulses_a = midea::base64_to_pulses(clean_a)?;
    let pulses_b = midea::base64_to_pulses(clean_b)?;
    let info_a = inspect_ir_code(clean_a).ok_or_else(|| "Gagal membaca kode IR pertama.".to_string())?;
    let info_b = inspect_ir_code(clean_b).ok_or_else(|| "Gagal membaca kode IR kedua.".to_string())?;

    let identical = if !info_a.frames_hex.is_empty() && !info_b.frames_hex.is_empty() {
        info_a.frames_hex == info_b.frames_hex
    } else if pulses_a.len().abs_diff(pulses_b.len()) > 2 {
        false
    } else {
        let pairs = pulses_a.len().min(pulses_b.len());
        if pairs == 0 {
            false
        } else {
            let matched = pulses_a
                .iter()
                .zip(pulses_b.iter())
                .filter(|(&x, &y)| x.abs_diff(y) <= 250)
                .count();
            matched * 100 >= pairs * 95
        }
    };

    if identical {
        Ok(IrComparison {
            identical: true,
            verdict: "pure",
            reason: "Tekan ke-1 dan ke-2 menghasilkan sinyal identik (Pure / Stateless). Cukup 1 kode untuk tombol ini.".to_string(),
            first_preview: info_a.preview,
            second_preview: info_b.preview,
            diff_summary: "Identik".to_string(),
        })
    } else {
        let diff_summary = format!("{} → {}", info_a.preview, info_b.preview);
        Ok(IrComparison {
            identical: false,
            verdict: "stateful",
            reason: "Sinyal berubah setiap ditekan (Stateful). Gunakan Protocol Engine (jika AC terdeteksi) atau Slot Per-State.".to_string(),
            first_preview: info_a.preview,
            second_preview: info_b.preview,
            diff_summary,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_midea_lg_gree_encode_and_detect() {
        // Midea ON & OFF
        let m_on = encode_ac("midea", true, 27, "cool", "auto").unwrap();
        let d_m_on = detect_ir_protocol(&m_on).expect("detect midea on");
        assert_eq!(d_m_on.protocol, "midea");
        assert!(d_m_on.power);
        assert_eq!(d_m_on.temp, 27);
        assert_eq!(d_m_on.mode, "cool");
        assert_eq!(d_m_on.fan, "auto");

        let m_off = encode_ac("midea", false, 25, "cool", "auto").unwrap();
        let d_m_off = detect_ir_protocol(&m_off).expect("detect midea off");
        assert_eq!(d_m_off.protocol, "midea");
        assert!(!d_m_off.power);

        // LG ON & OFF
        let lg_on = encode_ac("lg", true, 24, "cool", "low").unwrap();
        let d_lg_on = detect_ir_protocol(&lg_on).expect("detect lg on");
        assert_eq!(d_lg_on.protocol, "lg");
        assert!(d_lg_on.power);
        assert_eq!(d_lg_on.temp, 24);
        assert_eq!(d_lg_on.mode, "cool");
        assert_eq!(d_lg_on.fan, "low");

        let lg_off = encode_ac("lg", false, 24, "cool", "low").unwrap();
        let d_lg_off = detect_ir_protocol(&lg_off).expect("detect lg off");
        assert_eq!(d_lg_off.protocol, "lg");
        assert!(!d_lg_off.power);

        // Gree ON & OFF
        let g_on = encode_ac("gree", true, 22, "dry", "high").unwrap();
        let d_g_on = detect_ir_protocol(&g_on).expect("detect gree on");
        assert_eq!(d_g_on.protocol, "gree");
        assert!(d_g_on.power);
        assert_eq!(d_g_on.temp, 22);
        assert_eq!(d_g_on.mode, "dry");
        assert_eq!(d_g_on.fan, "high");

        let g_off = encode_ac("gree", false, 22, "cool", "auto").unwrap();
        let d_g_off = detect_ir_protocol(&g_off).expect("detect gree off");
        assert_eq!(d_g_off.protocol, "gree");
        assert!(!d_g_off.power);
    }

    #[test]
    fn midea_0xb9_extension_frames_are_not_detected_as_ac_state() {
        // Real 0xB9 Swing frame from user's Midea backup JSON
        let swing_b64 = "IxEjESACawYgAiACIAJrBiACawYgAmsGIAIgAiACIAIgAmsGIALhASACawYgAiACIAIgAiACIAIgAmsGIAJrBiACIAIgAmsGIAJrBiACawYgAmsGIAIgAiACawYgAiACIAJrBuEBIAIgAiACIAIgAiACIAIgAmsGIAIgAiACawYgAiACIAIgAiACIAIgAiACIAIgAiAC4QEgAmsGIAIgAiACIAIgAmsGIAJrBuEBawYgAmsGIAJrBiACIAIgAmsGIAJrBiACZRQjESMR4QFrBuEBIALhAWsGIAJrBiACawYgAuEBIAIgAiACawYgAiACIAJrBuEBIALhASACIAIgAiACawbhAWsG4QEgAiACawYgAmsGIAJrBuEBawbhASACIAJrBiACIAIgAmsGIAIgAuEBIALhASAC4QEgAuEBawbhASAC4QFrBuEBIALhASAC4QEgAuEBIALhASAC4QEgAuEBawbhASAC4QEgAuEBawbhAWsG4QFrBuEBawbhAWsG4QEgAuEBawbhAWsG4QEwdQ==";
        assert!(detect_ir_protocol(swing_b64).is_none());

        // Real 0xB9 LED frame
        let led_b64 = "uRG5ET4CLAY+AvUBPgIsBj4CLAY+AiwGPgL1AT4C9QE+AiwGPgL1AT4CLAY+AvUBPgL1AT4C9QE+AiwGPgIsBj4C9QE+AiwGPgIsBj4CLAY+AiwGPgL1AT4CLAY+AvUBPgIsBj4C9QE+AvUBPgL1AT4C9QE+AiwGPgL1AT4CLAY+AvUBPgL1AT4C9QE+AvUBPgL1AT4CLAY+AvUBPgL1AT4CLAY+AiwGPgIsBj4CLAY+AiwGPgL1AT4CLAY+AiwGPgL1AT4CuRG5EbkRPgIsBj4C9QE+AiwGPgIsBj4CLAY+AvUBPgL1AT4CLAY+AvUBPgIsBj4C9QE+AvUBPgL1AT4CLAY+AiwGPgL1AT4CLAY+AiwGPgIsBj4CLAY+AvUBPgIsBj4C9QE+AiwGPgL1AT4C9QE+AvUBPgL1AT4CLAY+AvUBPgIsBj4C9QE+AvUBPgL1AT4C9QE+AvUBPgIsBj4C9QE+AvUBPgIsBj4CLAY+AiwGPgIsBj4CLAY+AvUBPgIsBj4CLAY+AvUB9QEwdQ==";
        assert!(detect_ir_protocol(led_b64).is_none());

        // Real 0xB9 AI frame
        let ai_b64 = "KhEqERMCXAYTAhMCEwJcBhMCXAYTAlwGEwITAhMCEwITAlwGEwITAj8CEwITAhMCEwITAhMCEwITAhMCEwITAhMCEwI/AhMCEwITAhMCXAYTAhMCEwITAj8CEwI/AhMCEwITAhMCEwITAhMCEwJcBhMCXAYTAhMCEwJcBhMCEwITAhMCEwITAhMCXAYTAlwGEwITAhMCEwITAlwGEwJcBhMCEwITAhMCEwJcBhMCXAYTAlwGEwJcBhMCXAYTAlwGEwJcBhMCYRQqESoREwITAhMCXAYTAlwGEwJcBhMCXAYTAlwGEwJcBhMCXAYTAhMCEwITAhMCEwI/AhMCEwJcBhMCEwITAhMCEwJcBhMCEwITAhMCEwITAhMCEwITAhMCEwITAhMCEwITAhMCEwJcBhMCEwITAlwGEwITAhMCXAYTAhMCEwJcBhMCXAYTAhMCEwITAhMCEwITAhMCEwITAhMCEwITAlwGEwITAhMCEwITAhMCPwITAhMCEwITAhMCPwITAhMCEwITAhMCEwJhFCoRKhETAj8CEwITAhMCEwITAhMCEwITAhMCEwITAj8CEwITAhMCEwITAhMCEwITAhMCEwI/AhMCEwITAhMCEwITAhMCEwITAhMCEwITAhMCEwITAhMCEwITAhMCEwI/AhMCEwITAhMCEwITAhMCEwITAhMCEwITAhMCEwITAhMCEwI/AhMCPwITAhMCEwI/AhMCPwITAj8CEwI/AhMCPwITAj8CEwJcBhMCPwITAj8CEwJcBhMCPwITAj8CEwJcBhMCPwITAjB1";
        assert!(detect_ir_protocol(ai_b64).is_none());
    }

    #[test]
    fn inspect_and_compare_midea_swing_with_jitter_is_pure() {
        let swing_b64 = "IxEjESACawYgAiACIAJrBiACawYgAmsGIAIgAiACIAIgAmsGIALhASACawYgAiACIAIgAiACIAIgAmsGIAJrBiACIAIgAmsGIAJrBiACawYgAmsGIAIgAiACawYgAiACIAJrBuEBIAIgAiACIAIgAiACIAIgAmsGIAIgAiACawYgAiACIAIgAiACIAIgAiACIAIgAiAC4QEgAmsGIAIgAiACIAIgAmsGIAJrBuEBawYgAmsGIAJrBiACIAIgAmsGIAJrBiACZRQjESMR4QFrBuEBIALhAWsGIAJrBiACawYgAuEBIAIgAiACawYgAiACIAJrBuEBIALhASACIAIgAiACawbhAWsG4QEgAiACawYgAmsGIAJrBuEBawbhASACIAJrBiACIAIgAmsGIAIgAuEBIALhASAC4QEgAuEBawbhASAC4QFrBuEBIALhASAC4QEgAuEBIALhASAC4QEgAuEBawbhASAC4QEgAuEBawbhAWsG4QFrBuEBawbhAWsG4QEgAuEBawbhAWsG4QEwdQ==";
        let info = inspect_ir_code(swing_b64).expect("inspect swing");
        assert_eq!(info.pulse_count, 200);
        assert_eq!(info.preview, "B9 46 F5 0A 04 FB");
        assert!(info.detected_protocol.is_none());

        // Perturb every pulse by up to ±80us (simulating Tuya IR receiver jitter)
        let mut pulses = midea::base64_to_pulses(swing_b64).unwrap();
        for (i, p) in pulses.iter_mut().enumerate() {
            if i % 2 == 0 {
                *p = p.saturating_add(60);
            } else if *p > 200 {
                *p = p.saturating_sub(50);
            }
        }
        let jittered_b64 = midea::pulses_to_base64(&pulses);
        let cmp = compare_ir_codes(swing_b64, &jittered_b64).expect("compare");
        assert!(cmp.identical);
        assert_eq!(cmp.verdict, "pure");
        assert_eq!(cmp.diff_summary, "Identik");
    }

    #[test]
    fn compare_midea_27c_and_28c_is_stateful() {
        let t27 = encode_ac("midea", true, 27, "cool", "auto").unwrap();
        let t28 = encode_ac("midea", true, 28, "cool", "auto").unwrap();
        let cmp = compare_ir_codes(&t27, &t28).expect("compare");
        assert!(!cmp.identical);
        assert_eq!(cmp.verdict, "stateful");
        assert!(cmp.diff_summary.contains("→"));
    }
}
