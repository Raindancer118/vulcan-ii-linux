//! Report-IDs und einfache Reports auf dem Steuer-Interface (Interface 1, Usage-Page 0xFF01).

use crate::layout::Layout;

pub const VID: u16 = 0x1e7d;
pub const PID: u16 = 0x2f4e;
/// Feature-Reports für Status, Einstellungen und Beleuchtungsmodus
pub const CTRL_INTERFACE: i32 = 1;
/// 64-Byte-Output-Reports für Direct-Mode-Farben
pub const LED_INTERFACE: i32 = 3;
/// Die Tastatur hat fünf Profile (0–4).
pub const PROFILES: u8 = 5;

/// Codes für Report 0x04, die festlegen, was als Nächstes gelesen wird
pub mod select {
    pub const STANDARD_KEYS: u8 = 0xa0;
    pub const GAME_KEYS: u8 = 0xa1;
    pub const CAPS_LOCK: u8 = 0xa2;
    pub const FN: u8 = 0xa3;
    pub const MZONE: u8 = 0xa4;
    pub const EASY_SHIFT: u8 = 0xa5;
    pub const LIGHTING: u8 = 0xb0;
    pub const CHECK_CODE: u8 = 0xb1;
}

pub mod report {
    /// `[04, status, ..]`, status 1 = bereit für den nächsten Befehl
    pub const STATUS: u8 = 0x04;
    /// `[05 04 aktiv anzahl]`
    pub const PROFILE: u8 = 0x05;
    pub const INFO: u8 = 0x09;
    pub const INFO_LEN: usize = 9;
    /// `[0e, 05, an, 00, 00]` schaltet den Direct-Mode
    pub const DIRECT: u8 = 0x0e;
    pub const MODE: u8 = 0x11;
}

/// Summe aller Bytes, so hängt die Tastatur sie (little-endian) an lange Feature-Reports an.
pub fn checksum(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0u16, |s, &b| s.wrapping_add(b as u16))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    /// z. B. 109 für 1.09
    pub firmware: u8,
    pub layout: Layout,
}

impl Info {
    pub fn parse(raw: &[u8]) -> Option<Info> {
        if raw.len() < 7 || raw[0] != report::INFO {
            return None;
        }
        Some(Info {
            firmware: raw[2],
            layout: Layout::from_code(raw[6]),
        })
    }

    pub fn firmware_string(&self) -> String {
        format!("{}.{:02}", self.firmware / 100, self.firmware % 100)
    }

    /// Ab Firmware 1.16 steht die Länge im Direct-Mode big-endian (laut OpenRGB).
    pub fn big_endian_direct(&self) -> bool {
        self.firmware >= 116
    }
}
