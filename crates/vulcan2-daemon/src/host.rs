//! PC-Funktionen (Typ 0x0b) auf Linux: Code → Befehl. Je Funktion mehrere Kandidaten, der erste
//! vorhandene läuft, damit es unter KDE, GNOME und Hyprland ohne Einrichtung klappt.

use vulcan2_core::macros::Macro;
use vulcan2_core::profile::Profile;
use vulcan2_core::tables::{Action, KeyTable, SpecialKind, SpecialTable};

/// Befehl als Programm + Argumente; `{target}` wird durch das konfigurierte Ziel ersetzt
pub type Cmd = Vec<String>;

fn c(parts: &[&str]) -> Cmd {
    parts.iter().map(|s| s.to_string()).collect()
}

fn xdg_dir(name: &str) -> Cmd {
    c(&["sh", "-c", &format!("xdg-open \"$(xdg-user-dir {name})\"")])
}

/// Kandidaten für eine PC-Funktion. `None`: unbekannt oder ohne Ziel nicht ausführbar.
/// Terminals in Vorzugsreihenfolge; $TERMINAL nur, wenn wirklich gesetzt
fn terminals() -> Vec<Cmd> {
    let mut v: Vec<Cmd> = std::env::var("TERMINAL")
        .ok()
        .filter(|t| !t.trim().is_empty())
        .map(|t| t.split_whitespace().map(String::from).collect())
        .into_iter()
        .collect();
    for t in [
        "ghostty", "kitty", "alacritty", "wezterm", "foot", "konsole", "gnome-terminal", "xterm",
    ] {
        v.push(c(&[t]));
    }
    v
}

pub fn commands(code: u8, target: Option<&str>) -> Option<Vec<Cmd>> {
    let t = target.filter(|t| !t.trim().is_empty());
    Some(match code {
        // Programm öffnen: Ziel ist ein Aufruf (über die Shell, wie in .desktop-Dateien)
        0x01 => vec![c(&["sh", "-c", t?])],
        0x02 => vec![c(&["vulcan2-gtk"])],
        // Dokument, Ordner, Webseite
        0x05..=0x07 => vec![c(&["xdg-open", t?])],
        0x08 => vec![
            c(&["wpctl", "set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"]),
            c(&["pactl", "set-source-mute", "@DEFAULT_SOURCE@", "toggle"]),
        ],
        0x09 => vec![xdg_dir("DESKTOP")],
        0x0c => vec![xdg_dir("DOCUMENTS")],
        0x0d => vec![xdg_dir("DOWNLOAD")],
        0x0e => vec![xdg_dir("MUSIC")],
        0x0f => vec![xdg_dir("PICTURES")],
        0x23 => vec![c(&["systemctl", "hibernate"])],
        0x24 => vec![c(&["systemctl", "reboot"])],
        0x25 => vec![c(&["loginctl", "lock-session"])],
        0x26 => vec![c(&[
            "sh",
            "-c",
            "loginctl terminate-session \"$XDG_SESSION_ID\"",
        ])],
        0x28 | 0x27 | 0x2f => vec![
            c(&["systemsettings"]),
            c(&["gnome-control-center"]),
            c(&["xfce4-settings-manager"]),
        ],
        0x29 => vec![
            c(&["plasma-systemmonitor"]),
            c(&["gnome-system-monitor"]),
            c(&["missioncenter"]),
        ]
        .into_iter()
        .chain(terminals().into_iter().map(|mut t| {
            t.extend(["-e".into(), "htop".into()]);
            t
        }))
        .collect(),
        0x2a => vec![
            c(&["kcmshell6", "kcm_kscreen"]),
            c(&["gnome-control-center", "display"]),
            c(&["nwg-displays"]),
        ],
        0x2e => vec![
            c(&["kcmshell6", "kcm_networkmanagement"]),
            c(&["gnome-control-center", "network"]),
            c(&["nm-connection-editor"]),
        ],
        0x34 => vec![
            c(&["pavucontrol"]),
            c(&["pwvucontrol"]),
            c(&["kcmshell6", "kcm_pulseaudio"]),
            c(&["gnome-control-center", "sound"]),
        ],
        0x37 => terminals(),
        _ => return None,
    })
}

/// Welche Taste der Ebene trägt diese PC-Funktion? Bei mehreren entscheidet die Tastennummer aus der Meldung.
pub fn key_for(
    p: &Profile,
    code: u8,
    key_byte: u8,
    layer: u8,
) -> Option<(&'static str, &'static str)> {
    let entry = Action::Raw([0, 0, code, 0x0b]);
    let (tables, fn_half, layer_name): (Vec<&SpecialTable>, bool, &str) = match layer {
        2 => (vec![&p.fn_table, &p.mzone], true, "fn"),
        _ => (vec![&p.easy_shift], false, "easyshift"),
    };
    let mut hits: Vec<&'static str> = Vec::new();
    for t in tables {
        for k in t.kind.keys() {
            if t.get(k, fn_half) == Some(entry) {
                hits.push(k);
            }
        }
    }
    if hits.len() > 1 {
        // Deutung der Tastennummer unsicher: Makro-Platz, Matrixindex oder Position in der Tabelle
        let by_index = |k: &str| {
            Macro::slot_of(k) == Some(key_byte)
                || KeyTable::index_of(k) == Some(key_byte as usize)
                || [SpecialKind::EasyShift, SpecialKind::Fn, SpecialKind::MZone]
                    .iter()
                    .any(|s| s.keys().iter().position(|x| *x == k) == Some(key_byte as usize))
        };
        if let Some(k) = hits.iter().find(|k| by_index(k)) {
            return Some((k, layer_name));
        }
    }
    hits.first().map(|k| (*k, layer_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn open_functions_need_a_target() {
        assert!(commands(0x01, None).is_none());
        assert!(commands(0x07, Some("  ")).is_none());
        assert_eq!(
            commands(0x07, Some("https://example.org")).unwrap()[0],
            c(&["xdg-open", "https://example.org"])
        );
        assert_eq!(
            commands(0x01, Some("firefox --new-window")).unwrap()[0],
            c(&["sh", "-c", "firefox --new-window"])
        );
    }

    #[test]
    fn terminal_candidates_name_real_programs() {
        // Ein „sh -c $TERMINAL“ ohne gesetzte Variable darf nicht als gestartet gelten
        let cands = commands(0x37, None).unwrap();
        assert!(cands.iter().all(|c| c[0] != "sh"), "{cands:?}");
        assert!(cands.iter().any(|c| c[0] == "ghostty"));
    }

    #[test]
    fn known_codes_have_candidates() {
        for code in [
            0x02, 0x08, 0x09, 0x0c, 0x0d, 0x0e, 0x0f, 0x25, 0x28, 0x29, 0x34, 0x37,
        ] {
            assert!(
                commands(code, None).is_some_and(|v| !v.is_empty()),
                "0x{code:02x}"
            );
        }
        assert!(commands(0x99, None).is_none());
    }

    #[test]
    fn finds_the_key_carrying_the_function() {
        let mut p = Profile::factory(0);
        // ab Werk: FN+F6 = Mikrofon stumm (08/0b)
        assert_eq!(key_for(&p, 0x08, 0, 2), Some(("f6", "fn")));
        p.easy_shift
            .set("q", false, Action::Raw([0, 0, 0x25, 0x0b]))
            .unwrap();
        assert_eq!(key_for(&p, 0x25, 0, 1), Some(("q", "easyshift")));
        assert_eq!(key_for(&p, 0x25, 0, 2), None, "nicht in der FN-Ebene");
    }
}
