//! Beleuchtung: gespeicherter Effekt (Feature-Report 0x11) und Direct-Mode (Interface 3).

use crate::layout::LED_COUNT;
use crate::protocol::{checksum, report};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rgb {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Rgb {
    pub const BLACK: Rgb = Rgb { r: 0, g: 0, b: 0 };

    pub const fn new(r: u8, g: u8, b: u8) -> Rgb {
        Rgb { r, g, b }
    }

    /// `#rrggbb` oder `rrggbb`
    pub fn parse_hex(s: &str) -> Option<Rgb> {
        let h = s.strip_prefix('#').unwrap_or(s);
        if h.len() != 6 || !h.is_ascii() {
            return None;
        }
        let c = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
        Some(Rgb::new(c(0)?, c(2)?, c(4)?))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    Static,
    Default,
    Wave,
    Direct,
}

impl Effect {
    pub fn code(self) -> u8 {
        match self {
            Effect::Static => 0x01,
            Effect::Default => 0x02,
            Effect::Wave => 0x0a,
            Effect::Direct => 0x0b,
        }
    }
}

pub const SPEED_MAX: u8 = 0x0b;
pub const BRIGHTNESS_MAX: u8 = 0x45;

const MODE_LEN: usize = 377;
const MODE_HEADER: usize = 9;
const DIRECT_LEN: u16 = 396;
const DIRECT_HEADER: usize = 4;
const DIRECT_DATA: usize = 64 - DIRECT_HEADER;

/// Feature-Report 0x11. Farben liegen ab Byte 9 als R, G, B je LED, am Ende die Prüfsumme.
pub fn mode_report(effect: Effect, speed: u8, brightness: u8, colors: &[Rgb]) -> Vec<u8> {
    let mut r = vec![0u8; MODE_LEN];
    r[0] = report::MODE;
    r[1] = MODE_LEN as u8;
    r[2] = (MODE_LEN >> 8) as u8;
    r[4] = effect.code();
    r[5] = speed.clamp(1, SPEED_MAX);
    r[6] = brightness.clamp(1, BRIGHTNESS_MAX);
    for (i, c) in colors.iter().take(LED_COUNT).enumerate() {
        r[MODE_HEADER + 3 * i..MODE_HEADER + 3 * i + 3].copy_from_slice(&[c.r, c.g, c.b]);
    }
    let sum = checksum(&r[..MODE_LEN - 2]);
    r[MODE_LEN - 2] = sum as u8;
    r[MODE_LEN - 1] = (sum >> 8) as u8;
    r
}

/// Output-Reports für Interface 3 (je 65 Byte inklusive Report-ID 0).
pub fn direct_packets(colors: &[Rgb], big_endian_len: bool) -> Vec<[u8; 65]> {
    let n = (DIRECT_LEN as usize).div_ceil(64);
    let mut p = vec![[0u8; 65]; n];
    for (i, f) in p.iter_mut().enumerate() {
        f[1] = 0xa1;
        f[2] = i as u8 + 1;
    }
    let len = if big_endian_len { DIRECT_LEN.to_be_bytes() } else { DIRECT_LEN.to_le_bytes() };
    p[0][3..5].copy_from_slice(&len);
    for (i, c) in colors.iter().take(LED_COUNT).enumerate() {
        for (k, v) in [c.r, c.g, c.b].into_iter().enumerate() {
            let off = 3 * i + k;
            p[off / DIRECT_DATA][off % DIRECT_DATA + DIRECT_HEADER + 1] = v;
        }
    }
    p
}
