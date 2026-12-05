//! Beleuchtung: gespeicherter Effekt je Profil (Feature-Report 0x11) und Direct-Mode (Interface 3).

use crate::layout::LED_COUNT;
use crate::report::{self, ReportError};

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

    pub fn hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
    }
}

/// Effekte mit den Codes aus Swarms Gerätemodul
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    FullyLit,
    Snake,
    Breath,
    Heartbeat,
    Aimo,
    Colorwave,
    Custom,
    FadeFx,
    Ripple,
    Other(u8),
}

impl Effect {
    pub const ALL: [Effect; 9] = [
        Effect::Aimo,
        Effect::Colorwave,
        Effect::FullyLit,
        Effect::Snake,
        Effect::Heartbeat,
        Effect::Breath,
        Effect::FadeFx,
        Effect::Ripple,
        Effect::Custom,
    ];

    pub fn code(self) -> u8 {
        match self {
            Effect::FullyLit => 0x01,
            Effect::Snake => 0x06,
            Effect::Breath => 0x07,
            Effect::Heartbeat => 0x08,
            Effect::Aimo => 0x09,
            Effect::Colorwave => 0x0a,
            Effect::Custom => 0x0b,
            Effect::FadeFx => 0x11,
            Effect::Ripple => 0x12,
            Effect::Other(c) => c,
        }
    }

    pub fn from_code(c: u8) -> Effect {
        Effect::ALL
            .into_iter()
            .find(|e| e.code() == c)
            .unwrap_or(Effect::Other(c))
    }

    pub fn name(self) -> String {
        match self {
            Effect::FullyLit => "FULLY LIT".into(),
            Effect::Snake => "SNAKE".into(),
            Effect::Breath => "BREATHE".into(),
            Effect::Heartbeat => "HEARTBEAT".into(),
            Effect::Aimo => "AIMO".into(),
            Effect::Colorwave => "COLORWAVE".into(),
            Effect::Custom => "CUSTOM".into(),
            Effect::FadeFx => "FADE FX".into(),
            Effect::Ripple => "RIPPLE".into(),
            Effect::Other(c) => format!("EFFEKT {c:02x}"),
        }
    }

    pub fn parse(s: &str) -> Option<Effect> {
        let n: String = s
            .to_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        Effect::ALL.into_iter().find(|e| {
            e.name().to_lowercase().replace(' ', "") == n || (n == "breath" && *e == Effect::Breath)
        })
    }

    /// Effekte mit einstellbarem Tempo
    pub fn has_speed(self) -> bool {
        !matches!(self, Effect::FullyLit | Effect::Custom)
    }
}

pub const SPEED_MAX: u8 = 0x0b;
pub const BRIGHTNESS_MAX: u8 = 0x45;

pub const MODE_LEN: usize = 377;
const MODE_HEADER: usize = 9;
const DIRECT_LEN: u16 = 396;
const DIRECT_HEADER: usize = 4;
const DIRECT_DATA: usize = 64 - DIRECT_HEADER;

/// Report 0x11: `[11 79 01 profil effekt tempo helligkeit x7 x8]`, ab Byte 9 je LED R,G,B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lighting {
    pub profile: u8,
    pub effect: Effect,
    pub speed: u8,
    pub brightness: u8,
    /// Bytes 7 und 8, Bedeutung offen, werden unverändert übernommen
    pub extra: [u8; 2],
    pub colors: Vec<Rgb>,
}

impl Lighting {
    pub fn new(
        profile: u8,
        effect: Effect,
        speed: u8,
        brightness: u8,
        colors: Vec<Rgb>,
    ) -> Lighting {
        Lighting {
            profile,
            effect,
            speed,
            brightness,
            extra: [0x0b, 0x01],
            colors,
        }
    }

    pub fn decode(r: &[u8]) -> Result<Lighting, ReportError> {
        report::check(r, 0x11, MODE_LEN)?;
        let colors = (0..LED_COUNT)
            .map(|i| {
                let o = MODE_HEADER + 3 * i;
                Rgb::new(r[o], r[o + 1], r[o + 2])
            })
            .collect();
        Ok(Lighting {
            profile: r[3],
            effect: Effect::from_code(r[4]),
            speed: r[5],
            brightness: r[6],
            extra: [r[7], r[8]],
            colors,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut r = report::new(0x11, MODE_LEN, self.profile);
        r[4] = self.effect.code();
        r[5] = self.speed.clamp(1, SPEED_MAX);
        r[6] = self.brightness.min(BRIGHTNESS_MAX);
        r[7..9].copy_from_slice(&self.extra);
        for (i, c) in self.colors.iter().take(LED_COUNT).enumerate() {
            r[MODE_HEADER + 3 * i..MODE_HEADER + 3 * i + 3].copy_from_slice(&[c.r, c.g, c.b]);
        }
        report::seal(&mut r);
        r
    }
}

/// Output-Reports für Interface 3 (je 65 Byte inklusive Report-ID 0).
pub fn direct_packets(colors: &[Rgb], big_endian_len: bool) -> Vec<[u8; 65]> {
    let n = (DIRECT_LEN as usize).div_ceil(64);
    let mut p = vec![[0u8; 65]; n];
    for (i, f) in p.iter_mut().enumerate() {
        f[1] = 0xa1;
        f[2] = i as u8 + 1;
    }
    let len = if big_endian_len {
        DIRECT_LEN.to_be_bytes()
    } else {
        DIRECT_LEN.to_le_bytes()
    };
    p[0][3..5].copy_from_slice(&len);
    for (i, c) in colors.iter().take(LED_COUNT).enumerate() {
        for (k, v) in [c.r, c.g, c.b].into_iter().enumerate() {
            let off = 3 * i + k;
            p[off / DIRECT_DATA][off % DIRECT_DATA + DIRECT_HEADER + 1] = v;
        }
    }
    p
}
