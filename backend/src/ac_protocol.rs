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
}
