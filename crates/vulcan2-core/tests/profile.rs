use vulcan2_core::lighting::Effect;
use vulcan2_core::profile::{Profile, Store};
use vulcan2_core::report;
use vulcan2_core::swarm;
use vulcan2_core::tables::{Action, KeyLayer};

#[test]
fn factory_profile_has_valid_reports_for_its_slot() {
    let p = Profile::factory(3);
    let reps = p.reports();
    assert_eq!(
        reps.len(),
        6,
        "Game Mode, FN, M-Zone, Easy Shift, Caps Lock, Licht"
    );
    assert!(
        !reps.iter().any(|r| r[0] == 0x06 && r[3] == 0),
        "normale Ebene ist nur lesbar"
    );
    for r in &reps {
        assert_eq!(report::profile_of(r), 3, "Report 0x{:02x}", r[0]);
        report::check(r, r[0], r.len()).unwrap();
    }
    assert_eq!(p.game.layer, KeyLayer::Game);
    assert_eq!(p.caps.get("caps", false), Some(Action::EasyShift));
}

#[test]
fn store_roundtrip_keeps_every_byte() {
    let dir = std::env::temp_dir().join(format!("vulcan2-test-{}", std::process::id()));
    let path = dir.join("profiles.json");
    let mut s = Store::factory();
    s.profiles[1].name = "Shooter".into();
    s.profiles[1].lighting.effect = Effect::Ripple;
    s.profiles[4].standard.set("menu", 0).unwrap();
    s.save(&path).unwrap();
    let back = Store::load(&path).unwrap();
    assert_eq!(back, s);
    std::fs::remove_dir_all(dir).unwrap();
}

fn ini_bytes(items: &[Vec<u8>]) -> String {
    // QSettings schreibt QList<QByteArray> als @ByteArray mit Escapes
    let mut raw = (items.len() as u32).to_be_bytes().to_vec();
    for it in items {
        raw.extend((it.len() as u32).to_be_bytes());
        raw.extend(it);
    }
    let mut s = String::from("@ByteArray(");
    for b in raw {
        match b {
            0 => s.push_str("\\0"),
            b'\\' => s.push_str("\\\\"),
            b'"' => s.push_str("\\\""),
            0x20..=0x7e => s.push(b as char),
            _ => s.push_str(&format!("\\x{b:02x}")),
        }
    }
    s.push(')');
    s
}

#[test]
fn imports_swarm_profile_file() {
    let factory = Store::factory();
    let mut lights = Vec::new();
    for (i, p) in factory.profiles.iter().enumerate() {
        let mut l = p.lighting.clone();
        l.effect = if i == 2 {
            Effect::Colorwave
        } else {
            Effect::FullyLit
        };
        lights.push(l.encode());
    }
    let list = |f: &dyn Fn(&Profile) -> Vec<u8>| {
        ini_bytes(&factory.profiles.iter().map(f).collect::<Vec<_>>())
    };
    let ini = format!(
        "[General]\nStandardKeySettings={}\nGameModKeyeSettings={}\nFNSettings={}\nMZoneSettings={}\nEasyShiftZoneSettings=\"{}\"\nCapsLockSettings={}\n",
        list(&|p| p.standard.encode()),
        list(&|p| p.game.encode()),
        list(&|p| p.fn_table.encode()),
        list(&|p| p.mzone.encode()),
        list(&|p| p.easy_shift.encode()),
        list(&|p| p.caps.encode()),
    );
    let mut store = swarm::import_ini(&ini).unwrap();
    // Licht steht bei Swarm nicht in dieser Datei, es bleibt beim Werkszustand
    assert_eq!(
        store.profiles[2].lighting.effect,
        factory.profiles[2].lighting.effect
    );
    store.profiles[2].lighting = vulcan2_core::lighting::Lighting::decode(&lights[2]).unwrap();
    assert_eq!(store.profiles[2].lighting.effect, Effect::Colorwave);
    assert_eq!(store.profiles[4].easy_shift, factory.profiles[4].easy_shift);
}

#[test]
fn reset_keys_keeps_name_and_lighting() {
    let mut p = Profile::factory(2);
    p.name = "Mein".into();
    p.lighting.effect = Effect::Snake;
    p.game.set("q", 0x05).unwrap();
    p.reset_keys();
    assert_eq!(p.name, "Mein");
    assert_eq!(p.lighting.effect, Effect::Snake);
    assert_eq!(p.game.get("q"), Some(Action::Key(0x14)));
}

#[test]
fn set_macro_writes_macro_then_table_reference() {
    use vulcan2_core::macros::{type_text, MacroLayer};
    let mut p = Profile::factory(1);
    let reps = p
        .set_macro(
            "s",
            MacroLayer::EasyShift,
            "HALLO",
            type_text("hi", 30).unwrap(),
        )
        .unwrap();
    assert_eq!(reps.len(), 2);
    assert_eq!((reps[0][0], reps[1][0]), (0x08, 0x0c));
    assert_eq!(reps[0][4], 0x25, "Platz von S");
    assert_eq!(p.easy_shift.get("s", false), Some(Action::Macro(2)));
    assert_eq!(p.macros.len(), 1);
    p.set_macro(
        "s",
        MacroLayer::EasyShift,
        "NEU",
        type_text("x", 30).unwrap(),
    )
    .unwrap();
    assert_eq!(p.macros.len(), 1, "ersetzt das alte Makro derselben Taste");
    assert!(
        p.set_macro("enter", MacroLayer::EasyShift, "X", vec![])
            .is_err(),
        "Enter liegt nicht in Easy Shift"
    );
}

#[test]
fn orphaned_macros_are_not_written() {
    use vulcan2_core::macros::{type_text, MacroLayer};
    let mut p = Profile::factory(1);
    p.set_macro("s", MacroLayer::EasyShift, "X", type_text("x", 30).unwrap())
        .unwrap();
    assert!(p.reports().iter().any(|r| r[0] == 0x08));
    p.easy_shift.set("s", false, Action::Key(0x16)).unwrap();
    assert!(
        !p.reports().iter().any(|r| r[0] == 0x08),
        "S trägt kein Makro mehr"
    );
}
