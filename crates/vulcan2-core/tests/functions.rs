use vulcan2_core::functions::{self, Category, Runs};
use vulcan2_core::profile::Profile;
use vulcan2_core::tables::Action;

#[test]
fn factory_fn_layer_is_fully_named() {
    // Werksbelegung der FN-Ebene: jede Funktion muss im Katalog stehen
    let p = Profile::factory(0);
    let expect = [
        ("f1", "PROFIL 1"),
        ("f4", "PROFIL 4"),
        ("f5", "SWARM ÖFFNEN"),
        ("f6", "MIKROFON STUMM"),
        ("f8", "BROWSER ÖFFNEN"),
    ];
    for (key, name) in expect {
        let a = p.fn_table.get(key, true).unwrap();
        assert_eq!(functions::name_of(a).as_deref(), Some(name), "FN+{key}");
    }
    for k in ["insert", "home", "pageup", "delete", "end", "pagedown"] {
        let a = p.mzone.get(k, true).unwrap();
        assert!(functions::name_of(a).is_some(), "FN+{k} unbekannt: {a:?}");
    }
}

#[test]
fn catalog_entries_are_unique_and_parseable() {
    let mut seen = std::collections::HashSet::new();
    for f in functions::CATALOG {
        assert!(seen.insert(f.entry), "doppelt: {}", f.name);
        assert_eq!(functions::by_id(f.id).map(|x| x.entry), Some(f.entry));
        assert_eq!(Action::from_entry(f.entry), f.action());
    }
}

#[test]
fn categories_and_who_runs_it() {
    let vol = functions::by_id("volume-up").unwrap();
    assert_eq!(
        (vol.category, vol.runs),
        (Category::Multimedia, Runs::Keyboard)
    );
    assert_eq!(vol.entry, [0, 0, 0x07, 0x03]);
    let lock = functions::by_id("lock").unwrap();
    assert_eq!(lock.runs, Runs::Host);
    assert_eq!(
        functions::by_id("profile-3").unwrap().entry,
        [0, 0, 0x06, 0x08]
    );
    assert!(functions::in_category(Category::Illumination).count() >= 9);
}
