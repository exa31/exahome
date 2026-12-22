//! Midea 48-bit AC IR encoder and decoder (compatible with Tuya IR blasters).

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};

const HEADER_MARK: u16 = 4400;
const HEADER_SPACE: u16 = 4400;
const BIT_MARK: u16 = 560;
const ZERO_SPACE: u16 = 560;
const ONE_SPACE: u16 = 1680;
const FRAME_GAP: u16 = 5220;
const TRAIL_SPACE: u16 = 30000;

const OFF_FRAME: [u8; 6] = [0xB2, 0x4D, 0x7B, 0x84, 0xE0, 0x1F];

fn temp_to_nibble(temp: i32) -> u8 {
    match temp.clamp(17, 30) {
        17 => 0x0,
        18 => 0x1,
        19 => 0x3,
        20 => 0x2,
        21 => 0x6,
        22 => 0x7,
        23 => 0x5,
        24 => 0x4,
        25 => 0xC,
        26 => 0xD,
        27 => 0x9,
        28 => 0x8,
        29 => 0xA,
        30 => 0xB,
        _ => 0xC,
    }
}

fn mode_to_bits(mode: &str) -> u8 {
    match mode {
        "cool" => 0x00,
        "dry" | "fan" => 0x04,
        "auto" => 0x08,
        "heat" => 0x0C,
        _ => 0x00,
    }
}

fn fan_to_byte2(fan: &str) -> u8 {
    match fan {
        "auto" => 0xBF,
        "low" => 0x9F,
        "med" => 0x5F,
        "high" => 0x3F,
        _ => 0xBF,
    }
}

fn frame_to_pulses(frame: &[u8; 6]) -> Vec<u16> {
    let mut pulses = Vec::with_capacity(98);
    pulses.push(HEADER_MARK);
    pulses.push(HEADER_SPACE);
    for &byte in frame {
        for bit in (0..8).rev() {
            pulses.push(BIT_MARK);
            pulses.push(if (byte >> bit) & 1 == 1 {
                ONE_SPACE
            } else {
                ZERO_SPACE
            });
        }
    }
    pulses
}

pub fn pulses_to_base64(pulses: &[u16]) -> String {
    let mut raw = Vec::with_capacity(pulses.len() * 2);
    for &p in pulses {
        raw.extend_from_slice(&p.to_le_bytes());
    }
    BASE64.encode(raw)
}

pub fn base64_to_pulses(code_b64: &str) -> Result<Vec<u16>, String> {
    let mut trimmed = code_b64.trim();
    if trimmed.len() % 4 == 1 && trimmed.starts_with('1') {
        trimmed = &trimmed[1..];
    }
    let raw = BASE64
        .decode(trimmed)
        .map_err(|e| format!("Invalid Base64 IR code: {e}"))?;
    let mut pulses = Vec::with_capacity(raw.len() / 2);
    for chunk in raw.chunks_exact(2) {
        pulses.push(u16::from_le_bytes([chunk[0], chunk[1]]));
    }
    Ok(pulses)
}

pub fn encode_midea_frame(power: bool, temp: i32, mode: &str, fan: &str) -> [u8; 6] {
    if !power {
        return OFF_FRAME;
    }
    let mode_norm = match mode.trim().to_ascii_lowercase().as_str() {
        m @ ("cool" | "dry" | "fan" | "auto" | "heat") => m,
        _ => "cool",
    }
    .to_string();
    let fan_norm = match fan.trim().to_ascii_lowercase().as_str() {
        f @ ("auto" | "low" | "med" | "high") => f,
        _ => "auto",
    }
    .to_string();

    let byte0 = 0xB2;
    let byte1 = 0x4D;
    let byte2 = if mode_norm == "dry" || mode_norm == "auto" {
        0x1F
    } else {
        fan_to_byte2(&fan_norm)
    };
    let byte3 = !byte2;

    let temp_nib = if mode_norm == "fan" {
        0xE
    } else {
        temp_to_nibble(temp)
    };
    let byte4 = (temp_nib << 4) | mode_to_bits(&mode_norm);
    let byte5 = !byte4;

    [byte0, byte1, byte2, byte3, byte4, byte5]
}

pub fn encode_midea_ac(power: bool, temp: i32, mode: &str, fan: &str) -> String {
    let frame = encode_midea_frame(power, temp, mode, fan);
    let single = frame_to_pulses(&frame);
    let mut pulses = Vec::with_capacity(200);
    pulses.extend_from_slice(&single);
    pulses.push(BIT_MARK);
    pulses.push(FRAME_GAP);
    pulses.extend_from_slice(&single);
    pulses.push(BIT_MARK);
    pulses.push(TRAIL_SPACE);
    pulses_to_base64(&pulses)
}

pub fn decode_midea_frames(code_b64: &str) -> Result<Vec<[u8; 6]>, String> {
    let pulses = base64_to_pulses(code_b64)?;
    let mut frames = Vec::new();
    let mut start = 0;
    while start < pulses.len() {
        let end = (start + 100).min(pulses.len());
        let chunk = &pulses[start..end];
        if chunk.len() < 98 {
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
        frames.push(frame);
        start += 100;
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_real_captured_midea_frames() {
        let cases: &[((bool, i32, &str, &str), [u8; 6])] = &[
            ((false, 25, "cool", "auto"), [0xB2, 0x4D, 0x7B, 0x84, 0xE0, 0x1F]),
            ((true, 27, "cool", "auto"), [0xB2, 0x4D, 0xBF, 0x40, 0x90, 0x6F]),
            ((true, 25, "cool", "auto"), [0xB2, 0x4D, 0xBF, 0x40, 0xC0, 0x3F]),
            ((true, 26, "dry", "auto"), [0xB2, 0x4D, 0x1F, 0xE0, 0xD4, 0x2B]),
            ((true, 26, "cool", "med"), [0xB2, 0x4D, 0x5F, 0xA0, 0xD0, 0x2F]),
            ((true, 24, "cool", "low"), [0xB2, 0x4D, 0x9F, 0x60, 0x40, 0xBF]),
        ];
        for &(args, expected) in cases {
            let b64 = encode_midea_ac(args.0, args.1, args.2, args.3);
            let frames = decode_midea_frames(&b64).expect("decode");
            assert_eq!(frames.len(), 2);
            assert_eq!(frames[0], expected);
            assert_eq!(frames[1], expected);
        }
    }
}
