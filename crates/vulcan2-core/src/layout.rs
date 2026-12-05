//! LED-Nummern der Vulcan II (ISO, 105 Tasten). Physische Positionen aus OpenRGB, deutsche Namen.

/// LEDs 0x00..=0x79, nicht jede Nummer ist belegt.
pub const LED_COUNT: usize = 0x7a;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Us,
    De,
    Uk,
    Fr,
    Jp,
    Other(u8),
}

impl Layout {
    pub fn from_code(c: u8) -> Layout {
        match c {
            0 => Layout::Us,
            1 => Layout::De,
            2 => Layout::Uk,
            3 => Layout::Fr,
            6 => Layout::Jp,
            x => Layout::Other(x),
        }
    }

    fn table(self) -> &'static [(&'static str, u8)] {
        match self {
            Layout::De => DE,
            Layout::Uk => UK,
            _ => &[],
        }
    }

    pub fn keys(self) -> impl Iterator<Item = (&'static str, u8)> {
        self.table().iter().copied()
    }

    /// Tastenname (klein, wie auf der Kappe) zu LED-Nummer
    pub fn led(self, name: &str) -> Option<u8> {
        let n = name.to_lowercase();
        self.keys().find(|(k, _)| *k == n).map(|(_, id)| id)
    }
}

/// Plätze, die in DE und UK gleich heißen
const COMMON: &[(&str, u8)] = &[
    ("esc", 0x02), ("tab", 0x04), ("caps", 0x05), ("lshift", 0x00), ("lctrl", 0x01),
    ("lwin", 0x07), ("lalt", 0x0c), ("space", 0x23), ("fn", 0x40), ("menu", 0x46),
    ("rshift", 0x4b), ("rctrl", 0x4c), ("backspace", 0x50), ("enter", 0x52),
    ("1", 0x08), ("2", 0x0e), ("3", 0x15), ("4", 0x1a), ("5", 0x1f), ("6", 0x24),
    ("7", 0x29), ("8", 0x30), ("9", 0x36), ("0", 0x3c),
    ("q", 0x09), ("w", 0x0f), ("e", 0x16), ("r", 0x1b), ("t", 0x20), ("u", 0x2a),
    ("i", 0x31), ("o", 0x37), ("p", 0x3d),
    ("a", 0x0a), ("s", 0x10), ("d", 0x17), ("f", 0x1c), ("g", 0x21), ("h", 0x26),
    ("j", 0x2b), ("k", 0x32), ("l", 0x38),
    ("x", 0x11), ("c", 0x18), ("v", 0x1d), ("b", 0x22), ("n", 0x27), ("m", 0x2c),
    (",", 0x33), (".", 0x39),
    ("f1", 0x0d), ("f2", 0x14), ("f3", 0x19), ("f4", 0x1e), ("f5", 0x28), ("f6", 0x2f),
    ("f7", 0x35), ("f8", 0x3b), ("f9", 0x41), ("f10", 0x47), ("f11", 0x4d), ("f12", 0x4f),
    ("print", 0x53), ("scroll", 0x57), ("pause", 0x5c),
    ("insert", 0x54), ("home", 0x58), ("pageup", 0x5d),
    ("delete", 0x55), ("end", 0x59), ("pagedown", 0x5e),
    ("up", 0x5a), ("left", 0x56), ("down", 0x5b), ("right", 0x5f),
    ("numlock", 0x61), ("num/", 0x67), ("num*", 0x6c), ("num-", 0x72),
    ("num7", 0x62), ("num8", 0x68), ("num9", 0x6d), ("num+", 0x73),
    ("num4", 0x63), ("num5", 0x69), ("num6", 0x6e),
    ("num1", 0x64), ("num2", 0x6a), ("num3", 0x6f), ("numenter", 0x75),
    ("num0", 0x65), ("num,", 0x70),
    ("prev", 0x76), ("playpause", 0x78), ("next", 0x79), ("altgr", 0x3a),
];

const DE: &[(&str, u8)] = &concat_tables::<{ COMMON.len() + 12 }>(COMMON, &[
    ("^", 0x03), ("<", 0x06), ("y", 0x0b), ("z", 0x25), ("ß", 0x42), ("´", 0x48),
    ("ü", 0x43), ("+", 0x49), ("ö", 0x3e), ("ä", 0x44), ("#", 0x4a), ("-", 0x3f),
]);

const UK: &[(&str, u8)] = &concat_tables::<{ COMMON.len() + 12 }>(COMMON, &[
    ("`", 0x03), ("\\", 0x06), ("z", 0x0b), ("y", 0x25), ("-", 0x42), ("=", 0x48),
    ("[", 0x43), ("]", 0x49), (";", 0x3e), ("'", 0x44), ("#", 0x4a), ("/", 0x3f),
]);

const fn concat_tables<const N: usize>(a: &[(&'static str, u8)], b: &[(&'static str, u8)]) -> [(&'static str, u8); N] {
    let mut out = [("", 0u8); N];
    let mut i = 0;
    while i < a.len() {
        out[i] = a[i];
        i += 1;
    }
    let mut j = 0;
    while j < b.len() {
        out[i + j] = b[j];
        j += 1;
    }
    out
}
