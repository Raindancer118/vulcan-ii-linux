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

/// Feste Farben der Firmware für Byte 7 (Index 1–10), aus Swarms Gerätemodul
pub const PALETTE: [Rgb; 11] = [
    Rgb::new(0, 0, 0),
    Rgb::new(0xff, 0xff, 0xff),
    Rgb::new(0xff, 0, 0),
    Rgb::new(0xff, 0xa5, 0),
    Rgb::new(0xff, 0xff, 0),
    Rgb::new(0xbf, 0xff, 0),
    Rgb::new(0, 0xff, 0),
    Rgb::new(0, 0xff, 0xff),
    Rgb::new(0, 0, 0xff),
    Rgb::new(0x80, 0, 0xff),
    Rgb::new(0xff, 0, 0xff),
];

/// Byte 7: Index in [`PALETTE`] oder eigene Farbe je LED
pub const COLOR_CUSTOM: u8 = 0x0b;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorMode {
    Palette(u8),
    Custom,
}

/// Report 0x11: `[11 79 01 profil effekt tempo helligkeit farbe x8]`, ab Byte 9 je LED R,G,B.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Lighting {
    pub profile: u8,
    pub effect: Effect,
    pub speed: u8,
    pub brightness: u8,
    /// Byte 7: Palettenindex 0–10 oder [`COLOR_CUSTOM`]; nur bei 0x0b gelten die Farben je LED
    pub color: u8,
    /// Byte 8, bei Swarm immer 01, Bedeutung offen
    pub byte8: u8,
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
            color: COLOR_CUSTOM,
            byte8: 0x01,
            colors,
        }
    }

    pub fn color_mode(&self) -> ColorMode {
        if self.color == COLOR_CUSTOM {
            ColorMode::Custom
        } else {
            ColorMode::Palette(self.color)
        }
    }

    /// Eine beliebige Farbe für alle LEDs (schaltet auf eigene Farben)
    pub fn set_static(&mut self, c: Rgb) {
        self.color = COLOR_CUSTOM;
        self.colors = vec![c; LED_COUNT];
    }

    /// Farben je LED setzen (schaltet auf eigene Farben)
    pub fn set_colors(&mut self, colors: Vec<Rgb>) {
        self.color = COLOR_CUSTOM;
        self.colors = colors;
    }

    /// Farbe, die eine LED tatsächlich zeigt
    pub fn led_color(&self, led: usize) -> Rgb {
        match self.color_mode() {
            ColorMode::Custom => self.colors.get(led).copied().unwrap_or(Rgb::BLACK),
            ColorMode::Palette(i) => PALETTE.get(i as usize).copied().unwrap_or(Rgb::BLACK),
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
            color: r[7],
            byte8: r[8],
            colors,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut r = report::new(0x11, MODE_LEN, self.profile);
        r[4] = self.effect.code();
        r[5] = self.speed.clamp(1, SPEED_MAX);
        r[6] = self.brightness.min(BRIGHTNESS_MAX);
        r[7] = self.color;
        r[8] = self.byte8;
        for (i, c) in self.colors.iter().take(LED_COUNT).enumerate() {
            r[MODE_HEADER + 3 * i..MODE_HEADER + 3 * i + 3].copy_from_slice(&[c.r, c.g, c.b]);
        }
        report::seal(&mut r);
        r
    }
}

/// Verlauf von `a` (links) nach `b` (rechts) über die Tastenmitten, wie Swarms „Gradient Color“
pub fn gradient(a: Rgb, b: Rgb) -> Vec<Rgb> {
    let mut out = vec![Rgb::BLACK; LED_COUNT];
    let w = f32::from(crate::keys::GRID_W);
    for k in crate::keys::KEYS {
        if let Some(led) = k.led {
            let t = ((f32::from(k.x) + f32::from(k.w) / 2.0) / w).clamp(0.0, 1.0);
            let mix =
                |x: u8, y: u8| (f32::from(x) + (f32::from(y) - f32::from(x)) * t).round() as u8;
            out[led as usize] = Rgb::new(mix(a.r, b.r), mix(a.g, b.g), mix(a.b, b.b));
        }
    }
    out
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
