//! Funktionskatalog für Tasten der Sondertabellen (FN, M-Zone, Easy Shift, Caps Lock).
//!
//! Die Einträge stammen aus Swarms Gerätemodul (Funktionsname → 4-Byte-Eintrag `[00 b1 code typ]`).
//! Typen: 0x0c HID-Taste, 0x03 Medien/Browser, 0x05 Energie, 0x08 Gerätefunktionen,
//! 0x0a Easy Shift, 0x0b Funktionen, die Swarm am PC ausführt.

use crate::keys;
use crate::tables::Action;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Category {
    Standard,
    Profiles,
    Illumination,
    Keyboard,
    System,
    Os,
    Browser,
    Multimedia,
    Open,
}

impl Category {
    pub const ALL: [Category; 9] = [
        Category::Standard,
        Category::Profiles,
        Category::Illumination,
        Category::Keyboard,
        Category::System,
        Category::Os,
        Category::Browser,
        Category::Multimedia,
        Category::Open,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Category::Standard => "STANDARD",
            Category::Profiles => "PROFILE",
            Category::Illumination => "BELEUCHTUNG",
            Category::Keyboard => "TASTATUR",
            Category::System => "SYSTEM",
            Category::Os => "BETRIEBSSYSTEM",
            Category::Browser => "BROWSER",
            Category::Multimedia => "MULTIMEDIA",
            Category::Open => "ÖFFNEN",
        }
    }
}

/// Wer die Funktion ausführt
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Runs {
    /// die Firmware selbst, funktioniert ohne Software
    Keyboard,
    /// Software am PC (unter Windows Swarm), braucht unter Linux den Hintergrunddienst
    Host,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Function {
    /// stabiler Name für CLI und Dateien
    pub id: &'static str,
    pub name: &'static str,
    pub category: Category,
    pub entry: [u8; 4],
    pub runs: Runs,
    /// in der Auswahl anbieten (FN+Win ist fest und nicht frei belegbar)
    pub offered: bool,
}

impl Function {
    pub fn action(&self) -> Action {
        Action::from_entry(self.entry)
    }
}

const fn f(
    id: &'static str,
    name: &'static str,
    category: Category,
    code: u8,
    kind: u8,
) -> Function {
    let runs = if kind == 0x0b {
        Runs::Host
    } else {
        Runs::Keyboard
    };
    Function {
        id,
        name,
        category,
        entry: [0, 0, code, kind],
        runs,
        offered: true,
    }
}

use Category::*;

pub const CATALOG: &[Function] = &[
    f("disable", "AUS", Standard, 0x00, 0x00),
    f("capslock", "FESTSTELLTASTE", Standard, 0x39, 0x0c),
    f(
        "profile-cycle",
        "PROFILE DURCHSCHALTEN",
        Profiles,
        0x01,
        0x08,
    ),
    f("profile-next", "NÄCHSTES PROFIL", Profiles, 0x02, 0x08),
    f("profile-prev", "VORIGES PROFIL", Profiles, 0x03, 0x08),
    f("profile-1", "PROFIL 1", Profiles, 0x04, 0x08),
    f("profile-2", "PROFIL 2", Profiles, 0x05, 0x08),
    f("profile-3", "PROFIL 3", Profiles, 0x06, 0x08),
    f("profile-4", "PROFIL 4", Profiles, 0x07, 0x08),
    f("profile-5", "PROFIL 5", Profiles, 0x08, 0x08),
    f("light-up", "HELLER", Illumination, 0x09, 0x08),
    f("light-down", "DUNKLER", Illumination, 0x0a, 0x08),
    f("light-toggle", "LICHT AN/AUS", Illumination, 0xa2, 0x08),
    f("effect-next", "NÄCHSTER EFFEKT", Illumination, 0x0d, 0x08),
    f("effect-prev", "VORIGER EFFEKT", Illumination, 0x0c, 0x08),
    f("color-next", "NÄCHSTE FARBE", Illumination, 0x0e, 0x08),
    f("color-prev", "VORIGE FARBE", Illumination, 0x0f, 0x08),
    f("speed-up", "SCHNELLER", Illumination, 0x10, 0x08),
    f("speed-down", "LANGSAMER", Illumination, 0x11, 0x08),
    f("win-fn-swap", "WIN/FN TAUSCHEN", Keyboard, 0xa1, 0x08),
    f("fn-layer-swap", "FN-EBENE TAUSCHEN", Keyboard, 0xa0, 0x08),
    f("disable-win", "WIN SPERREN", Keyboard, 0xa3, 0x08),
    f("toggle-fn", "FN UMSCHALTEN", Keyboard, 0xa4, 0x08),
    f("easy-shift", "EASY SHIFT", Keyboard, 0x0b, 0x0a),
    f(
        "easy-shift-lock",
        "EASY SHIFT FESTSTELLEN",
        Keyboard,
        0x03,
        0x0a,
    ),
    Function {
        id: "game-mode",
        name: "GAME MODE",
        category: Keyboard,
        entry: [0, 0, 0x0b, 0x08],
        runs: Runs::Keyboard,
        offered: false,
    },
    f("shutdown", "HERUNTERFAHREN", System, 0x01, 0x05),
    f("sleep", "RUHEZUSTAND", System, 0x02, 0x05),
    f("wake", "AUFWECKEN", System, 0x03, 0x05),
    f("hibernate", "TIEFSCHLAF", Os, 0x23, 0x0b),
    f("reboot", "NEU STARTEN", Os, 0x24, 0x0b),
    f("lock", "SPERREN", Os, 0x25, 0x0b),
    f("logout", "ABMELDEN", Os, 0x26, 0x0b),
    f("task-manager", "TASK-MANAGER", Os, 0x29, 0x0b),
    f("screen-settings", "BILDSCHIRMEINSTELLUNGEN", Os, 0x2a, 0x0b),
    f("network-settings", "NETZWERKEINSTELLUNGEN", Os, 0x2e, 0x0b),
    f("sound-settings", "TONEINSTELLUNGEN", Os, 0x34, 0x0b),
    f("terminal", "TERMINAL", Os, 0x37, 0x0b),
    f("system-settings", "SYSTEMEINSTELLUNGEN", Os, 0x28, 0x0b),
    f("browser", "BROWSER ÖFFNEN", Browser, 0x09, 0x03),
    f("browser-back", "ZURÜCK", Browser, 0x14, 0x03),
    f("browser-forward", "VORWÄRTS", Browser, 0x15, 0x03),
    f("browser-search", "SUCHEN", Browser, 0x0b, 0x03),
    f("browser-home", "STARTSEITE", Browser, 0x13, 0x03),
    f("browser-stop", "STOPPEN", Browser, 0x0c, 0x03),
    f("browser-refresh", "NEU LADEN", Browser, 0x0d, 0x03),
    f("browser-new-tab", "NEUER TAB", Browser, 0x0e, 0x03),
    f("browser-new-window", "NEUES FENSTER", Browser, 0x0f, 0x03),
    f("mute", "TON STUMM", Multimedia, 0x06, 0x03),
    f("volume-up", "LAUTER", Multimedia, 0x07, 0x03),
    f("volume-down", "LEISER", Multimedia, 0x08, 0x03),
    f("mic-mute", "MIKROFON STUMM", Multimedia, 0x08, 0x0b),
    f("next-track", "NÄCHSTER TITEL", Multimedia, 0x03, 0x03),
    f("prev-track", "VORIGER TITEL", Multimedia, 0x02, 0x03),
    f("play-pause", "PLAY/PAUSE", Multimedia, 0x04, 0x03),
    f("stop", "STOPP", Multimedia, 0x05, 0x03),
    f("open-swarm", "SWARM ÖFFNEN", Open, 0x02, 0x0b),
    f("open-app", "PROGRAMM ÖFFNEN", Open, 0x01, 0x0b),
    f("open-document", "DOKUMENT ÖFFNEN", Open, 0x05, 0x0b),
    f("open-website", "WEBSEITE ÖFFNEN", Open, 0x07, 0x0b),
    f("open-folder", "ORDNER ÖFFNEN", Open, 0x06, 0x0b),
    f("computer", "DATEIMANAGER", Open, 0x10, 0x03),
    f("calculator", "RECHNER", Open, 0x11, 0x03),
    f("email", "E-MAIL", Open, 0x12, 0x03),
    f("desktop", "SCHREIBTISCH", Open, 0x09, 0x0b),
    f("documents", "DOKUMENTE", Open, 0x0c, 0x0b),
    f("downloads", "DOWNLOADS", Open, 0x0d, 0x0b),
    f("music", "MUSIK", Open, 0x0e, 0x0b),
    f("pictures", "BILDER", Open, 0x0f, 0x0b),
];

pub fn by_id(id: &str) -> Option<&'static Function> {
    CATALOG.iter().find(|f| f.id == id)
}

pub fn by_entry(e: [u8; 4]) -> Option<&'static Function> {
    CATALOG.iter().find(|f| f.entry == e)
}

pub fn in_category(c: Category) -> impl Iterator<Item = &'static Function> {
    CATALOG.iter().filter(move |f| f.category == c && f.offered)
}

/// Anzeigename einer Belegung: Katalog, sonst Tastenname
pub fn name_of(a: Action) -> Option<String> {
    if let Some(f) = by_entry(a.entry()) {
        return Some(f.name.to_string());
    }
    match a {
        Action::Key(u) => Some(keys::usage_label(u)),
        Action::Hotkey(m, u) => Some(format!("{}{}", m.label(), keys::usage_label(u))),
        Action::Macro(_) => Some("MAKRO".into()),
        Action::EasyShift => Some("EASY SHIFT".into()),
        _ => None,
    }
}
