//! Tastenkatalog der Vulcan II (ISO/DE): Name, LED-Nummer, HID-Usage und Lage.
//!
//! LED-Nummern stammen aus OpenRGB, die Lage ist ein normales ISO-Raster in Viertel-Tasteneinheiten.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Key {
    /// interner Name, klein, wie in der CLI
    pub name: &'static str,
    /// Beschriftung auf der Kappe (DE)
    pub label: &'static str,
    pub led: Option<u8>,
    /// HID-Usage der Werksbelegung, 0 wenn die Taste keine normale Taste ist
    pub usage: u8,
    /// Lage in Viertel-Einheiten
    pub x: u8,
    pub y: u8,
    pub w: u8,
    pub h: u8,
}

#[allow(clippy::too_many_arguments)] // Tabellenzeile, benannte Felder wären hier unlesbarer
const fn k(
    name: &'static str,
    label: &'static str,
    led: u8,
    usage: u8,
    x: u8,
    y: u8,
    w: u8,
    h: u8,
) -> Key {
    Key {
        name,
        label,
        led: Some(led),
        usage,
        x,
        y,
        w,
        h,
    }
}

/// Reihen: F-Reihe y=0, dann 6 = 1,5 Einheiten Abstand, danach je 4.
pub const KEYS: &[Key] = &[
    k("esc", "ESC", 0x02, 0x29, 0, 0, 4, 4),
    k("f1", "F1", 0x0d, 0x3a, 8, 0, 4, 4),
    k("f2", "F2", 0x14, 0x3b, 12, 0, 4, 4),
    k("f3", "F3", 0x19, 0x3c, 16, 0, 4, 4),
    k("f4", "F4", 0x1e, 0x3d, 20, 0, 4, 4),
    k("f5", "F5", 0x28, 0x3e, 26, 0, 4, 4),
    k("f6", "F6", 0x2f, 0x3f, 30, 0, 4, 4),
    k("f7", "F7", 0x35, 0x40, 34, 0, 4, 4),
    k("f8", "F8", 0x3b, 0x41, 38, 0, 4, 4),
    k("f9", "F9", 0x41, 0x42, 44, 0, 4, 4),
    k("f10", "F10", 0x47, 0x43, 48, 0, 4, 4),
    k("f11", "F11", 0x4d, 0x44, 52, 0, 4, 4),
    k("f12", "F12", 0x4f, 0x45, 56, 0, 4, 4),
    k("print", "DRUCK", 0x53, 0x46, 61, 0, 4, 4),
    k("scroll", "ROLLEN", 0x57, 0x47, 65, 0, 4, 4),
    k("pause", "PAUSE", 0x5c, 0x48, 69, 0, 4, 4),
    k("prev", "⏮", 0x76, 0, 74, 0, 4, 4),
    k("playpause", "⏯", 0x78, 0, 78, 0, 4, 4),
    k("next", "⏭", 0x79, 0, 82, 0, 4, 4),
    // Zahlenreihe
    k("^", "^", 0x03, 0x35, 0, 6, 4, 4),
    k("1", "1", 0x08, 0x1e, 4, 6, 4, 4),
    k("2", "2", 0x0e, 0x1f, 8, 6, 4, 4),
    k("3", "3", 0x15, 0x20, 12, 6, 4, 4),
    k("4", "4", 0x1a, 0x21, 16, 6, 4, 4),
    k("5", "5", 0x1f, 0x22, 20, 6, 4, 4),
    k("6", "6", 0x24, 0x23, 24, 6, 4, 4),
    k("7", "7", 0x29, 0x24, 28, 6, 4, 4),
    k("8", "8", 0x30, 0x25, 32, 6, 4, 4),
    k("9", "9", 0x36, 0x26, 36, 6, 4, 4),
    k("0", "0", 0x3c, 0x27, 40, 6, 4, 4),
    k("ß", "ß", 0x42, 0x2d, 44, 6, 4, 4),
    k("´", "´", 0x48, 0x2e, 48, 6, 4, 4),
    k("backspace", "⟵", 0x50, 0x2a, 52, 6, 8, 4),
    k("insert", "EINFG", 0x54, 0x49, 61, 6, 4, 4),
    k("home", "POS1", 0x58, 0x4a, 65, 6, 4, 4),
    k("pageup", "BILD↑", 0x5d, 0x4b, 69, 6, 4, 4),
    k("numlock", "NUM", 0x61, 0x53, 74, 6, 4, 4),
    k("num/", "/", 0x67, 0x54, 78, 6, 4, 4),
    k("num*", "*", 0x6c, 0x55, 82, 6, 4, 4),
    k("num-", "-", 0x72, 0x56, 86, 6, 4, 4),
    // Q-Reihe
    k("tab", "⇥", 0x04, 0x2b, 0, 10, 6, 4),
    k("q", "Q", 0x09, 0x14, 6, 10, 4, 4),
    k("w", "W", 0x0f, 0x1a, 10, 10, 4, 4),
    k("e", "E", 0x16, 0x08, 14, 10, 4, 4),
    k("r", "R", 0x1b, 0x15, 18, 10, 4, 4),
    k("t", "T", 0x20, 0x17, 22, 10, 4, 4),
    k("z", "Z", 0x25, 0x1c, 26, 10, 4, 4),
    k("u", "U", 0x2a, 0x18, 30, 10, 4, 4),
    k("i", "I", 0x31, 0x0c, 34, 10, 4, 4),
    k("o", "O", 0x37, 0x12, 38, 10, 4, 4),
    k("p", "P", 0x3d, 0x13, 42, 10, 4, 4),
    k("ü", "Ü", 0x43, 0x2f, 46, 10, 4, 4),
    k("+", "+", 0x49, 0x30, 50, 10, 4, 4),
    k("enter", "↵", 0x52, 0x28, 55, 10, 5, 8),
    k("delete", "ENTF", 0x55, 0x4c, 61, 10, 4, 4),
    k("end", "ENDE", 0x59, 0x4d, 65, 10, 4, 4),
    k("pagedown", "BILD↓", 0x5e, 0x4e, 69, 10, 4, 4),
    k("num7", "7", 0x62, 0x5f, 74, 10, 4, 4),
    k("num8", "8", 0x68, 0x60, 78, 10, 4, 4),
    k("num9", "9", 0x6d, 0x61, 82, 10, 4, 4),
    k("num+", "+", 0x73, 0x57, 86, 10, 4, 8),
    // A-Reihe
    k("caps", "⇪", 0x05, 0x39, 0, 14, 7, 4),
    k("a", "A", 0x0a, 0x04, 7, 14, 4, 4),
    k("s", "S", 0x10, 0x16, 11, 14, 4, 4),
    k("d", "D", 0x17, 0x07, 15, 14, 4, 4),
    k("f", "F", 0x1c, 0x09, 19, 14, 4, 4),
    k("g", "G", 0x21, 0x0a, 23, 14, 4, 4),
    k("h", "H", 0x26, 0x0b, 27, 14, 4, 4),
    k("j", "J", 0x2b, 0x0d, 31, 14, 4, 4),
    k("k", "K", 0x32, 0x0e, 35, 14, 4, 4),
    k("l", "L", 0x38, 0x0f, 39, 14, 4, 4),
    k("ö", "Ö", 0x3e, 0x33, 43, 14, 4, 4),
    k("ä", "Ä", 0x44, 0x34, 47, 14, 4, 4),
    k("#", "#", 0x4a, 0x32, 51, 14, 4, 4),
    k("num4", "4", 0x63, 0x5c, 74, 14, 4, 4),
    k("num5", "5", 0x69, 0x5d, 78, 14, 4, 4),
    k("num6", "6", 0x6e, 0x5e, 82, 14, 4, 4),
    // Y-Reihe
    k("lshift", "⇧", 0x00, 0xe1, 0, 18, 5, 4),
    k("<", "<", 0x06, 0x64, 5, 18, 4, 4),
    k("y", "Y", 0x0b, 0x1d, 9, 18, 4, 4),
    k("x", "X", 0x11, 0x1b, 13, 18, 4, 4),
    k("c", "C", 0x18, 0x06, 17, 18, 4, 4),
    k("v", "V", 0x1d, 0x19, 21, 18, 4, 4),
    k("b", "B", 0x22, 0x05, 25, 18, 4, 4),
    k("n", "N", 0x27, 0x11, 29, 18, 4, 4),
    k("m", "M", 0x2c, 0x10, 33, 18, 4, 4),
    k(",", ",", 0x33, 0x36, 37, 18, 4, 4),
    k(".", ".", 0x39, 0x37, 41, 18, 4, 4),
    k("-", "-", 0x3f, 0x38, 45, 18, 4, 4),
    k("rshift", "⇧", 0x4b, 0xe5, 49, 18, 11, 4),
    k("up", "↑", 0x5a, 0x52, 65, 18, 4, 4),
    k("num1", "1", 0x64, 0x59, 74, 18, 4, 4),
    k("num2", "2", 0x6a, 0x5a, 78, 18, 4, 4),
    k("num3", "3", 0x6f, 0x5b, 82, 18, 4, 4),
    k("numenter", "↵", 0x75, 0x58, 86, 18, 4, 8),
    // Leertastenreihe
    k("lctrl", "STRG", 0x01, 0xe0, 0, 22, 5, 4),
    k("lwin", "⊞", 0x07, 0xe3, 5, 22, 5, 4),
    k("lalt", "ALT", 0x0c, 0xe2, 10, 22, 5, 4),
    k("space", "", 0x23, 0x2c, 15, 22, 25, 4),
    k("altgr", "ALT GR", 0x3a, 0xe6, 40, 22, 5, 4),
    k("fn", "FN", 0x40, 0xf1, 45, 22, 5, 4),
    k("menu", "☰", 0x46, 0x65, 50, 22, 5, 4),
    k("rctrl", "STRG", 0x4c, 0xe4, 55, 22, 5, 4),
    k("left", "←", 0x56, 0x50, 61, 22, 4, 4),
    k("down", "↓", 0x5b, 0x51, 65, 22, 4, 4),
    k("right", "→", 0x5f, 0x4f, 69, 22, 4, 4),
    k("num0", "0", 0x65, 0x62, 74, 22, 8, 4),
    k("num,", ",", 0x70, 0x63, 82, 22, 4, 4),
];

/// Breite und Höhe des Rasters in Viertel-Einheiten
pub const GRID_W: u8 = 90;
pub const GRID_H: u8 = 26;

pub fn by_name(name: &str) -> Option<&'static Key> {
    let n = name.to_lowercase();
    KEYS.iter().find(|k| k.name == n)
}

pub fn by_usage(usage: u8) -> Option<&'static Key> {
    if usage == 0 {
        return None;
    }
    KEYS.iter().find(|k| k.usage == usage)
}

/// Name einer HID-Usage für Anzeige, auch für Tasten, die es auf der Vulcan nicht gibt (F13–F24).
pub fn usage_label(usage: u8) -> String {
    match usage {
        0x68..=0x73 => format!("F{}", usage - 0x68 + 13),
        _ => by_usage(usage)
            .map(|k| {
                if k.label.is_empty() {
                    "LEER".to_string()
                } else {
                    k.label.to_string()
                }
            })
            .unwrap_or_else(|| format!("0x{usage:02x}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_leds_and_usages_are_unique() {
        let mut names: Vec<_> = KEYS.iter().map(|k| k.name).collect();
        let mut leds: Vec<_> = KEYS.iter().filter_map(|k| k.led).collect();
        let mut usages: Vec<_> = KEYS.iter().map(|k| k.usage).filter(|&u| u != 0).collect();
        let (a, b, c) = (names.len(), leds.len(), usages.len());
        names.sort();
        names.dedup();
        leds.sort();
        leds.dedup();
        usages.sort();
        usages.dedup();
        assert_eq!((names.len(), leds.len(), usages.len()), (a, b, c));
    }

    #[test]
    fn keys_do_not_overlap() {
        for (i, a) in KEYS.iter().enumerate() {
            for b in &KEYS[i + 1..] {
                let apart =
                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{} überlappt {}", a.name, b.name);
            }
            assert!(
                a.x + a.w <= GRID_W && a.y + a.h <= GRID_H,
                "{} außerhalb",
                a.name
            );
        }
    }
}
