//! Tastenbelegung: Haupttabellen (0x06) und Sondertabellen (0x07 Caps Lock, 0x0a FN, 0x0b M-Zone, 0x0c Easy Shift).

use crate::keys;
use crate::report::{self, ReportError};

/// Werksbelegung der 0x06-Tabelle, Index = Platz in der Tastenmatrix (aus der Tastatur gelesen).
pub const DEFAULT_MATRIX: [u8; 128] = [
    0x3a, 0x29, 0x35, 0x1e, 0x2b, 0x39, 0xe1, 0xe0, 0x3b, 0x1f, 0x14, 0x1a, 0x04, 0x64, 0x00, 0xe3,
    0x3d, 0x3c, 0x20, 0x21, 0x08, 0x16, 0x1d, 0xe2, 0x3e, 0x23, 0x22, 0x15, 0x07, 0x1b, 0x06, 0x8b,
    0x3f, 0x24, 0x00, 0x17, 0x0a, 0x09, 0x19, 0x91, 0x40, 0x41, 0x00, 0x1c, 0x18, 0x0b, 0x05, 0x2c,
    0x42, 0x26, 0x25, 0x0c, 0x0d, 0x0e, 0x10, 0x11, 0x43, 0x2a, 0x27, 0x2d, 0x12, 0x0f, 0x36, 0x8a,
    0x44, 0x45, 0x89, 0x2e, 0x13, 0x33, 0x37, 0x90, 0x46, 0x49, 0x4c, 0x2f, 0x30, 0x34, 0x38, 0x88,
    0x47, 0x4a, 0x4d, 0x31, 0x32, 0x00, 0x87, 0xe6, 0x48, 0x4b, 0x4e, 0x28, 0x52, 0x50, 0xe5, 0xe7,
    0x00, 0x53, 0x5f, 0x5c, 0x59, 0x51, 0x00, 0xf1, 0x00, 0x54, 0x60, 0x5d, 0x5a, 0x4f, 0x00, 0x65,
    0x00, 0x55, 0x61, 0x5e, 0x5b, 0x62, 0x00, 0xe4, 0x00, 0x56, 0x57, 0x85, 0x58, 0x63, 0x00, 0x00,
];

pub const NEW_MACRO: Action = Action::Macro(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Disabled,
    /// HID-Tastatur-Usage
    Key(u8),
    /// Makro der Taste. Das Byte ist bei Swarm 02 für ein frisch zugewiesenes Makro, Bedeutung offen.
    Macro(u8),
    EasyShift,
    /// Tastenkombination: Modifier-Maske und HID-Usage, die Firmware tippt sie selbst
    Hotkey(Mods, u8),
    /// Gerätefunktion oder von Swarm in Software ausgeführte Funktion, unverändert übernommen
    Raw([u8; 4]),
}

/// Modifier eines Hotkeys (Swarm unterscheidet nicht zwischen links und rechts)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Mods(pub u8);

impl Mods {
    pub const CTRL: Mods = Mods(0x01);
    pub const SHIFT: Mods = Mods(0x02);
    pub const ALT: Mods = Mods(0x04);
    pub const WIN: Mods = Mods(0x08);

    pub fn contains(self, m: Mods) -> bool {
        self.0 & m.0 == m.0
    }

    pub fn label(self) -> String {
        [
            (Mods::CTRL, "STRG"),
            (Mods::SHIFT, "SHIFT"),
            (Mods::ALT, "ALT"),
            (Mods::WIN, "WIN"),
        ]
        .iter()
        .filter(|(m, _)| self.contains(*m))
        .map(|(_, n)| format!("{n}+"))
        .collect()
    }
}

impl std::ops::BitOr for Mods {
    type Output = Mods;
    fn bitor(self, o: Mods) -> Mods {
        Mods(self.0 | o.0)
    }
}

impl Action {
    pub fn from_entry(e: [u8; 4]) -> Action {
        match e {
            [0, 0, 0, 0] => Action::Disabled,
            [0, 0, u, 0x0c] => Action::Key(u),
            [0, 1, m, 7] => Action::Macro(m),
            [0, 0, 0x0b, 0x0a] => Action::EasyShift,
            [0, m, u, 0x06] => Action::Hotkey(Mods(m), u),
            raw => Action::Raw(raw),
        }
    }

    pub fn entry(self) -> [u8; 4] {
        match self {
            Action::Disabled => [0; 4],
            Action::Key(u) => [0, 0, u, 0x0c],
            Action::Macro(m) => [0, 1, m, 7],
            Action::EasyShift => [0, 0, 0x0b, 0x0a],
            Action::Hotkey(m, u) => [0, m.0, u, 0x06],
            Action::Raw(r) => r,
        }
    }

    pub fn label(self) -> String {
        crate::functions::name_of(self)
            .unwrap_or_else(|| format!("FUNKTION {:02x}/{:02x}", self.entry()[2], self.entry()[3]))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyLayer {
    Standard,
    Game,
}

/// Report 0x06: eine HID-Usage je Platz der Tastenmatrix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyTable {
    pub profile: u8,
    pub layer: KeyLayer,
    pub usages: [u8; 128],
}

const KEYTABLE_LEN: usize = 134;

impl KeyTable {
    pub fn default_for(profile: u8, layer: KeyLayer) -> KeyTable {
        let mut usages = DEFAULT_MATRIX;
        if layer == KeyLayer::Game {
            // Ab Werk ist die Windows-Taste im Game Mode aus.
            usages[0x0f] = 0;
        }
        KeyTable {
            profile,
            layer,
            usages,
        }
    }

    /// Platz einer Taste in der Matrix (über die Werksbelegung)
    pub fn index_of(name: &str) -> Option<usize> {
        let u = keys::by_name(name)?.usage;
        if u == 0 {
            return None;
        }
        DEFAULT_MATRIX.iter().position(|&x| x == u)
    }

    pub fn get(&self, name: &str) -> Option<Action> {
        let i = Self::index_of(name)?;
        Some(match self.usages[i] {
            0 => Action::Disabled,
            u => Action::Key(u),
        })
    }

    pub fn set(&mut self, name: &str, usage: u8) -> Result<(), String> {
        let i = Self::index_of(name).ok_or_else(|| format!("unbekannte Taste: {name}"))?;
        self.usages[i] = usage;
        Ok(())
    }

    pub fn decode(r: &[u8]) -> Result<KeyTable, ReportError> {
        report::check(r, 0x06, KEYTABLE_LEN)?;
        let mut usages = [0u8; 128];
        usages.copy_from_slice(&r[4..132]);
        let layer = if r[3] == 1 {
            KeyLayer::Game
        } else {
            KeyLayer::Standard
        };
        Ok(KeyTable {
            profile: r[2],
            layer,
            usages,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut r = report::new(0x06, KEYTABLE_LEN, self.profile);
        r[3] = (self.layer == KeyLayer::Game) as u8;
        r[4..132].copy_from_slice(&self.usages);
        report::seal(&mut r);
        r
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpecialKind {
    CapsLock,
    Fn,
    MZone,
    EasyShift,
}

impl SpecialKind {
    pub fn report_id(self) -> u8 {
        match self {
            SpecialKind::CapsLock => 0x07,
            SpecialKind::Fn => 0x0a,
            SpecialKind::MZone => 0x0b,
            SpecialKind::EasyShift => 0x0c,
        }
    }

    fn len(self) -> usize {
        match self {
            SpecialKind::CapsLock => 11,
            SpecialKind::Fn => 189,
            SpecialKind::MZone => 53,
            SpecialKind::EasyShift => 89,
        }
    }

    /// Tasten der Tabelle. Bei FN und M-Zone folgt auf die Grundebene (Game Mode) dieselbe Liste mit FN.
    pub fn keys(self) -> &'static [&'static str] {
        match self {
            SpecialKind::CapsLock => &["caps"],
            SpecialKind::Fn => &[
                "f1", "f2", "f3", "f4", "f5", "f6", "f7", "f8", "f9", "f10", "f11", "f12", "print",
                "scroll", "pause", "num-", "num+", "up", "left", "down", "right", "lwin", "rctrl",
            ],
            SpecialKind::MZone => &["insert", "home", "pageup", "delete", "end", "pagedown"],
            SpecialKind::EasyShift => &[
                "1", "2", "3", "4", "5", "q", "w", "e", "r", "t", "a", "s", "d", "f", "g", "y",
                "x", "c", "v", "b", "space",
            ],
        }
    }

    fn layers(self) -> usize {
        match self {
            SpecialKind::Fn | SpecialKind::MZone => 2,
            _ => 1,
        }
    }

    fn from_id(id: u8) -> Option<SpecialKind> {
        [
            SpecialKind::CapsLock,
            SpecialKind::Fn,
            SpecialKind::MZone,
            SpecialKind::EasyShift,
        ]
        .into_iter()
        .find(|k| k.report_id() == id)
    }
}

/// Sondertabelle: Einträge `[00 b1 code typ]`, bei zwei Ebenen erst Grundebene, dann FN-Ebene.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecialTable {
    pub kind: SpecialKind,
    pub profile: u8,
    pub entries: Vec<[u8; 4]>,
    /// Bytes zwischen letztem Eintrag und Prüfsumme (Caps Lock hat zwei)
    pub tail: Vec<u8>,
}

impl SpecialTable {
    pub fn decode(r: &[u8]) -> Result<SpecialTable, ReportError> {
        let kind =
            SpecialKind::from_id(r.first().copied().unwrap_or(0)).ok_or(ReportError::WrongId {
                want: 0x0a,
                got: r.first().copied().unwrap_or(0),
            })?;
        report::check(r, kind.report_id(), kind.len())?;
        let n = kind.keys().len() * kind.layers();
        let entries: Vec<[u8; 4]> = (0..n)
            .map(|i| r[3 + 4 * i..7 + 4 * i].try_into().unwrap())
            .collect();
        let tail = r[3 + 4 * n..r.len() - 2].to_vec();
        Ok(SpecialTable {
            kind,
            profile: r[2],
            entries,
            tail,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut r = report::new(self.kind.report_id(), self.kind.len(), self.profile);
        for (i, e) in self.entries.iter().enumerate() {
            r[3 + 4 * i..7 + 4 * i].copy_from_slice(e);
        }
        let t = 3 + 4 * self.entries.len();
        r[t..t + self.tail.len()].copy_from_slice(&self.tail);
        report::seal(&mut r);
        r
    }

    fn slot(&self, name: &str, fn_layer: bool) -> Option<usize> {
        let keys = self.kind.keys();
        let i = keys.iter().position(|k| *k == name)?;
        match (fn_layer, self.kind.layers()) {
            (false, _) => Some(i),
            (true, 2) => Some(keys.len() + i),
            _ => None,
        }
    }

    pub fn get(&self, name: &str, fn_layer: bool) -> Option<Action> {
        self.slot(name, fn_layer)
            .map(|i| Action::from_entry(self.entries[i]))
    }

    pub fn set(&mut self, name: &str, fn_layer: bool, action: Action) -> Result<(), String> {
        let i = self
            .slot(name, fn_layer)
            .ok_or_else(|| format!("{name} ist in dieser Tabelle nicht belegbar"))?;
        self.entries[i] = action.entry();
        Ok(())
    }
}
