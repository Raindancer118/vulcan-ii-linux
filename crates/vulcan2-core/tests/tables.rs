//! Prüft Dekodieren und bit-identisches Zurückkodieren an echten Reports (Mitschnitte vom 05.12.2026).

use vulcan2_core::lighting::{Effect, Lighting};
use vulcan2_core::macros::{Macro, MacroEvent, MacroLayer};
use vulcan2_core::tables::{Action, KeyLayer, KeyTable, SpecialTable};

fn fx(name: &str) -> Vec<u8> {
    let p = format!("{}/tests/fixtures/{name}.hex", env!("CARGO_MANIFEST_DIR"));
    let s = std::fs::read_to_string(p).unwrap();
    (0..s.trim().len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s.trim()[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn standard_table_roundtrip_and_lookup() {
    let raw = fx("standard_p0");
    let t = KeyTable::decode(&raw).unwrap();
    assert_eq!(t.profile, 0);
    assert_eq!(t.layer, KeyLayer::Standard);
    assert_eq!(t.get("q"), Some(Action::Key(0x14)));
    assert_eq!(t.get("lwin"), Some(Action::Key(0xe3)));
    assert_eq!(t.encode(), raw);
}

#[test]
fn game_table_has_q_remapped_to_b() {
    let raw = fx("game_p2_q_b");
    let mut t = KeyTable::decode(&raw).unwrap();
    assert_eq!((t.profile, t.layer), (2, KeyLayer::Game));
    assert_eq!(t.get("q"), Some(Action::Key(0x05)));
    assert_eq!(
        t.get("lwin"),
        Some(Action::Disabled),
        "Game Mode sperrt die Windows-Taste"
    );
    assert_eq!(t.encode(), raw);
    t.set("q", 0x14).unwrap();
    assert_eq!(t.get("q"), Some(Action::Key(0x14)));
    assert_ne!(t.encode(), raw);
    assert!(t.set("gibtsnicht", 1).is_err());
}

#[test]
fn macro_slot_is_key_table_index_plus_0x10() {
    assert_eq!(KeyTable::index_of("s"), Some(0x15));
    assert_eq!(KeyTable::index_of("d"), Some(0x1c));
    assert_eq!(Macro::slot_of("s"), Some(0x25));
    assert_eq!(Macro::slot_of("d"), Some(0x2c));
}

#[test]
fn fn_table_knows_both_layers() {
    let raw = fx("fn_p2_f5_f13_gmf5_f14");
    let t = SpecialTable::decode(&raw).unwrap();
    assert_eq!(t.get("f5", true), Some(Action::Key(0x68)), "FN+F5 = F13");
    assert_eq!(
        t.get("f5", false),
        Some(Action::Key(0x69)),
        "Game Mode F5 = F14"
    );
    assert_eq!(t.get("f6", false), Some(Action::Key(0x3f)));
    assert_eq!(t.encode(), raw);
    assert_eq!(
        SpecialTable::decode(&fx("fn_p0")).unwrap().encode(),
        fx("fn_p0")
    );
}

#[test]
fn easy_shift_with_macros() {
    let raw = fx("es_p2_macros");
    let t = SpecialTable::decode(&raw).unwrap();
    assert_eq!(t.get("a", false), Some(Action::Key(0x6b)));
    assert_eq!(t.get("s", false), Some(Action::Macro(0)));
    assert_eq!(t.get("d", false), Some(Action::Macro(2)));
    assert_eq!(t.get("space", false), Some(Action::Key(0x2c)));
    assert_eq!(t.encode(), raw);
}

#[test]
fn mzone_and_capslock_roundtrip() {
    let m = fx("mzone_p0");
    let t = SpecialTable::decode(&m).unwrap();
    assert_eq!(t.get("insert", false), Some(Action::Key(0x49)));
    assert_eq!(t.encode(), m);
    let c = fx("caps_p0");
    let t = SpecialTable::decode(&c).unwrap();
    assert_eq!(t.get("caps", false), Some(Action::EasyShift));
    assert_eq!(t.encode(), c);
}

#[test]
fn macro_with_measured_delays() {
    let raw = fx("macro_ab");
    let m = Macro::decode(&raw).unwrap();
    assert_eq!(m.profile, 2);
    assert_eq!(m.layer, MacroLayer::EasyShift);
    assert_eq!(m.key_index, 0x25);
    assert_eq!(m.group, "MY MACROS");
    assert_eq!(m.name, "NEW MACRO");
    assert_eq!(
        m.events,
        vec![
            MacroEvent::Press(0x04),
            MacroEvent::Delay(269),
            MacroEvent::Release(0x04),
            MacroEvent::Delay(568),
            MacroEvent::Press(0x05),
            MacroEvent::Delay(272),
            MacroEvent::Release(0x05),
        ]
    );
    assert_eq!(m.encode(), raw);
    let c = Macro::decode(&fx("macro_c")).unwrap();
    assert_eq!(
        c.events,
        vec![
            MacroEvent::Press(0x06),
            MacroEvent::Delay(1572),
            MacroEvent::Release(0x06)
        ]
    );
    assert_eq!(c.encode(), fx("macro_c"));
}

#[test]
fn lighting_report_roundtrip() {
    let raw = fx("light_p2_original");
    let l = Lighting::decode(&raw).unwrap();
    assert_eq!(l.profile, 2);
    assert_eq!(l.effect, Effect::Colorwave);
    assert_eq!((l.speed, l.brightness), (6, 0x3f));
    assert_eq!(l.encode(), raw);
}

#[test]
fn lighting_color_mode_is_byte_7() {
    use vulcan2_core::lighting::{ColorMode, Rgb, PALETTE};
    let mut l = Lighting::decode(&fx("light_p2_original")).unwrap();
    assert_eq!(
        l.color_mode(),
        ColorMode::Custom,
        "Profil 3 Colorwave: 0b = eigene Farben"
    );
    l.color = 0x02;
    assert_eq!(l.color_mode(), ColorMode::Palette(2));
    assert_eq!(PALETTE[2], Rgb::new(0xff, 0, 0));
    // Eine frei gewählte Farbe muss auf eigene Farben umschalten, sonst ignoriert die Tastatur sie
    l.set_static(Rgb::new(0x12, 0x34, 0x56));
    assert_eq!(l.color_mode(), ColorMode::Custom);
    assert!(l.colors.iter().all(|c| *c == Rgb::new(0x12, 0x34, 0x56)));
    assert_eq!(l.encode()[7], 0x0b);
    // sichtbare Farbe je LED, egal ob Palette oder eigene Farben
    l.color = 0x08;
    assert_eq!(l.led_color(0x02), PALETTE[8]);
}

#[test]
fn gradient_runs_left_to_right() {
    use vulcan2_core::keys;
    use vulcan2_core::lighting::{gradient, Rgb};
    let g = gradient(Rgb::new(255, 0, 0), Rgb::new(0, 0, 255));
    let led = |n: &str| g[keys::by_name(n).unwrap().led.unwrap() as usize];
    assert!(led("esc").r > 230 && led("esc").b < 25, "links fast rot");
    assert!(
        led("num-").b > 230 && led("num-").r < 25,
        "rechts fast blau"
    );
    let mid = led("h");
    assert!(mid.r > 60 && mid.b > 60, "Mitte gemischt");
}

#[test]
fn hotkey_entry_encodes_modifier_mask() {
    use vulcan2_core::tables::{Action, Mods};
    let a = Action::Hotkey(Mods::CTRL | Mods::SHIFT, 0x17);
    assert_eq!(a.entry(), [0x00, 0x03, 0x17, 0x06], "Strg+Shift+T");
    assert_eq!(
        Action::from_entry([0, 0x01, 0x06, 0x06]),
        Action::Hotkey(Mods::CTRL, 0x06)
    );
    assert_eq!(a.label(), "STRG+SHIFT+T");
    assert_eq!(
        Action::Hotkey(Mods::ALT | Mods::WIN, 0x3e).label(),
        "ALT+WIN+F5"
    );
}

#[test]
fn macro_delays_in_all_three_units_and_repeat() {
    let mut raw = fx("macro_c");
    // Pause [00 01 4e 00] = 78 x 20 ms auf 50-ms-Einheiten umschreiben: [00 02 1f 00] = 31 x 50 ms
    let i = raw
        .windows(4)
        .position(|w| w == [0x00, 0x01, 0x4e, 0x00])
        .unwrap();
    raw[i + 1] = 0x02;
    raw[i + 2] = 0x1f;
    raw[0x50] = 3; // dreimal wiederholen
    vulcan2_core::report::seal(&mut raw);
    let m = Macro::decode(&raw).unwrap();
    assert_eq!(m.events[1], MacroEvent::Delay(31 * 50 + 12));
    assert_eq!(m.repeat(), 3);
    // 100-ms-Einheit
    raw[i + 1] = 0x03;
    vulcan2_core::report::seal(&mut raw);
    assert_eq!(
        Macro::decode(&raw).unwrap().events[1],
        MacroEvent::Delay(31 * 100 + 12)
    );
}
