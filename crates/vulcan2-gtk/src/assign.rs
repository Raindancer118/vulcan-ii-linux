//! Seite „Zuordnung“: Ebenen FN, Game Mode und Easy Shift wie in Swarm, rechts die Funktionsliste.

use crate::app::App;
use crate::kbview::KeyboardView;
use crate::macro_dialog;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use vulcan2_core::functions::{self, Category, Runs};
use vulcan2_core::keys::{self, KEYS};
use vulcan2_core::macros::MacroLayer;
use vulcan2_core::profile::Profile;
use vulcan2_core::tables::{Action, KeyTable, SpecialKind};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Fn,
    Game,
    EasyShift,
}

impl Tab {
    fn title(self) -> &'static str {
        match self {
            Tab::Fn => "FN",
            Tab::Game => "GAME MODE",
            Tab::EasyShift => "EASY SHIFT",
        }
    }
}

fn in_special(kind: SpecialKind, key: &str) -> bool {
    kind.keys().contains(&key)
}

/// Tasten, die in einer Ebene belegbar sind
pub fn editable(tab: Tab) -> Vec<&'static str> {
    match tab {
        Tab::Fn => SpecialKind::Fn
            .keys()
            .iter()
            .chain(SpecialKind::MZone.keys())
            .copied()
            .collect(),
        Tab::EasyShift => SpecialKind::EasyShift.keys().to_vec(),
        Tab::Game => KEYS
            .iter()
            .filter(|k| k.usage != 0 && k.name != "fn" && KeyTable::index_of(k.name).is_some())
            .map(|k| k.name)
            .collect(),
    }
}

pub fn action(p: &Profile, tab: Tab, key: &str) -> Option<Action> {
    match tab {
        Tab::Fn if in_special(SpecialKind::MZone, key) => p.mzone.get(key, true),
        Tab::Fn => p.fn_table.get(key, true),
        Tab::EasyShift => p.easy_shift.get(key, false),
        Tab::Game if in_special(SpecialKind::Fn, key) => p.fn_table.get(key, false),
        Tab::Game if in_special(SpecialKind::MZone, key) => p.mzone.get(key, false),
        Tab::Game => p.game.get(key),
    }
}

/// Setzt eine Belegung und liefert den zu schreibenden Report
pub fn set_action(p: &mut Profile, tab: Tab, key: &str, a: Action) -> Result<Vec<u8>, String> {
    Ok(match tab {
        Tab::Fn if in_special(SpecialKind::MZone, key) => {
            p.mzone.set(key, true, a)?;
            p.mzone.encode()
        }
        Tab::Fn => {
            p.fn_table.set(key, true, a)?;
            p.fn_table.encode()
        }
        Tab::EasyShift => {
            p.easy_shift.set(key, false, a)?;
            p.easy_shift.encode()
        }
        Tab::Game if in_special(SpecialKind::Fn, key) => {
            p.fn_table.set(key, false, a)?;
            p.fn_table.encode()
        }
        Tab::Game if in_special(SpecialKind::MZone, key) => {
            p.mzone.set(key, false, a)?;
            p.mzone.encode()
        }
        Tab::Game => {
            let u = match a {
                Action::Key(u) => u,
                Action::Disabled => 0,
                _ => {
                    return Err(
                        "Im Game Mode lassen sich normale Tasten nur auf Tasten legen".into(),
                    )
                }
            };
            p.game.set(key, u)?;
            p.game.encode()
        }
    })
}

fn factory_action(slot: u8, tab: Tab, key: &str) -> Option<Action> {
    action(&Profile::factory(slot), tab, key)
}

/// Kurzbeschriftung für die Tastatur, nur wenn die Belegung vom Werkszustand abweicht
fn override_label(p: &Profile, tab: Tab, key: &str) -> Option<String> {
    let a = action(p, tab, key)?;
    (Some(a) != factory_action(p.slot, tab, key)).then(|| match a {
        Action::Macro(_) => "M".into(),
        other => other.label(),
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dialog {
    None,
    Macro,
    Hotkey,
}

struct Item {
    title: String,
    search: String,
    action: Option<Action>,
    dialog: Dialog,
}

/// Auswahl rechts. Normale Tasten im Game Mode lassen sich nur auf Tasten legen (Tabelle 0x06),
/// Sondertasten und Easy Shift können alles aus dem Katalog.
fn function_items(tab: Tab, key: &str) -> Vec<(&'static str, Vec<Item>)> {
    let key_item = |title: String, u: u8| Item {
        search: title.to_lowercase(),
        title,
        action: Some(Action::Key(u)),
        dialog: Dialog::None,
    };
    let only_keys = tab == Tab::Game
        && !SpecialKind::Fn.keys().contains(&key)
        && !SpecialKind::MZone.keys().contains(&key);
    let mut groups = Vec::new();
    if !only_keys {
        groups.push((
            "HOTKEY",
            vec![Item {
                title: "TASTENKOMBINATION".into(),
                search: "hotkey tastenkombination strg shift alt win".into(),
                action: None,
                dialog: Dialog::Hotkey,
            }],
        ));
    }
    if tab != Tab::Game {
        groups.push((
            "MAKROS",
            vec![Item {
                title: "MAKRO AUFNEHMEN".into(),
                search: "makro macro".into(),
                action: None,
                dialog: Dialog::Macro,
            }],
        ));
    }
    groups.push((
        "STANDARD",
        (13..=24u8)
            .map(|n| key_item(format!("F{n}"), 0x68 + n - 13))
            .collect(),
    ));
    groups.push((
        "TASTEN",
        KEYS.iter()
            .filter(|k| k.usage != 0 && k.usage != 0xf1)
            .map(|k| {
                let mut it = key_item(
                    if k.label.is_empty() {
                        "LEERTASTE".into()
                    } else {
                        k.label.to_string()
                    },
                    k.usage,
                );
                it.search = format!("{} {}", it.search, k.name);
                it
            })
            .collect(),
    ));
    if !only_keys {
        for c in Category::ALL {
            let items: Vec<Item> = functions::in_category(c)
                .filter(|f| f.entry[3] != 0x0c)
                .map(|f| Item {
                    title: if f.runs == Runs::Host {
                        format!("{} · PC", f.name)
                    } else {
                        f.name.to_string()
                    },
                    search: format!(
                        "{} {} {}",
                        f.name.to_lowercase(),
                        f.id,
                        c.title().to_lowercase()
                    ),
                    action: Some(f.action()),
                    dialog: Dialog::None,
                })
                .collect();
            if !items.is_empty() {
                groups.push((c.title(), items));
            }
        }
    }
    groups.push((
        "SONSTIGES",
        vec![Item {
            title: "AUS".into(),
            search: "aus off deaktivieren".into(),
            action: Some(Action::Disabled),
            dialog: Dialog::None,
        }],
    ));
    groups
}

pub fn build(app: &Rc<App>) -> gtk::Widget {
    let tab = Rc::new(Cell::new(Tab::Game));
    let selected: Rc<RefCell<Option<&'static str>>> = Rc::new(RefCell::new(None));

    // Linkes Paneel
    let left = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .hexpand(true)
        .vexpand(true)
        .build();
    left.add_css_class("panel");
    let tabs = gtk::Box::builder()
        .spacing(0)
        .halign(gtk::Align::Center)
        .margin_top(18)
        .build();
    tabs.add_css_class("tabbar");
    let reset = gtk::Button::from_icon_name("view-refresh-symbolic");
    reset.add_css_class("flat");
    reset.set_tooltip_text(Some("Ebene auf Werkszustand"));
    let tabrow = gtk::Box::builder()
        .spacing(12)
        .halign(gtk::Align::Center)
        .build();
    tabrow.append(&tabs);
    tabrow.append(&reset);
    left.append(&tabrow);
    let kb = KeyboardView::new();
    kb.area.set_margin_start(24);
    kb.area.set_margin_end(24);
    left.append(&kb.area);

    let slots = gtk::Box::builder()
        .spacing(28)
        .halign(gtk::Align::Center)
        .margin_bottom(22)
        .margin_top(8)
        .build();
    left.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    left.append(&slots);

    // Rechtes Paneel: Funktionen
    let right = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .width_request(340)
        .vexpand(true)
        .build();
    right.add_css_class("panel");
    let rt = gtk::Label::builder()
        .label("FUNKTIONEN")
        .xalign(0.0)
        .margin_start(24)
        .margin_top(26)
        .margin_bottom(16)
        .build();
    rt.add_css_class("panel-title");
    right.append(&rt);
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Funktion suchen")
        .margin_start(16)
        .margin_end(16)
        .build();
    search.add_css_class("fn-search");
    right.append(&search);
    right.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let list_stack = gtk::Stack::new();
    let hint = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_start(24)
        .margin_end(24)
        .margin_top(18)
        .build();
    let ht = gtk::Label::builder()
        .label("ERST EINE TASTE WÄHLEN")
        .xalign(0.0)
        .build();
    ht.add_css_class("warn-title");
    let hb = gtk::Label::builder()
        .label("Links auf eine Taste klicken, dann hier die Funktion aussuchen.")
        .xalign(0.0)
        .wrap(true)
        .build();
    hb.add_css_class("hint");
    hint.append(&ht);
    hint.append(&hb);
    let list = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .build();
    let scroller = gtk::ScrolledWindow::builder()
        .child(&list)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build();
    list_stack.add_named(&hint, Some("hint"));
    list_stack.add_named(&scroller, Some("list"));
    right.append(&list_stack);

    let body = gtk::Box::builder()
        .spacing(16)
        .margin_start(28)
        .margin_end(28)
        .margin_bottom(24)
        .vexpand(true)
        .build();
    body.append(&left);
    body.append(&right);

    // Funktionsliste aufbauen (abhängig von der Ebene)
    let rebuild_list: Rc<dyn Fn()> = {
        let (app, tab, selected, list, search) = (
            app.clone(),
            tab.clone(),
            selected.clone(),
            list.clone(),
            search.clone(),
        );
        Rc::new(move || {
            while let Some(c) = list.first_child() {
                list.remove(&c);
            }
            let Some(key) = *selected.borrow() else {
                return;
            };
            let current = action(&app.profile(), tab.get(), key);
            let q = search.text().to_lowercase();
            for (head, items) in function_items(tab.get(), key) {
                let shown: Vec<_> = items
                    .into_iter()
                    .filter(|i| q.is_empty() || i.search.contains(&q))
                    .collect();
                if shown.is_empty() {
                    continue;
                }
                let h = gtk::Label::builder().label(head).xalign(0.0).build();
                h.add_css_class("fn-head");
                list.append(&h);
                for it in shown {
                    let b = gtk::Button::with_label(&it.title);
                    b.add_css_class("fn-row");
                    if let Some(l) = b.child().and_downcast::<gtk::Label>() {
                        l.set_xalign(0.0);
                    }
                    if it.action.is_some() && it.action == current {
                        b.add_css_class("current");
                    }
                    let (app2, tab2) = (app.clone(), tab.clone());
                    let act = it.action;
                    let dialog = it.dialog;
                    b.connect_clicked(move |b| {
                        match dialog {
                            Dialog::Macro => {
                                macro_dialog::open(&app2, b, key, tab2.get() == Tab::Fn);
                                return;
                            }
                            Dialog::Hotkey => {
                                crate::hotkey_dialog::open(&app2, b, key, tab2.get());
                                return;
                            }
                            Dialog::None => {}
                        }
                        if let Some(a) = act {
                            let t = tab2.get();
                            app2.edit(|p| set_action(p, t, key, a).map(|r| vec![r]));
                            // „öffnen“-Funktionen brauchen ein Ziel für den Hintergrunddienst
                            if let Action::Raw([0, 0, code @ (0x01 | 0x05 | 0x06 | 0x07), 0x0b]) = a
                            {
                                let layer = if t == Tab::Fn { "fn" } else { "easyshift" };
                                crate::daemon_ui::ask_target(&app2, b, key, layer, code);
                            }
                        }
                    });
                    list.append(&b);
                }
            }
        })
    };
    {
        let r = rebuild_list.clone();
        search.connect_search_changed(move |_| r());
    }

    // Belegungskarten unter der Tastatur
    let rebuild_slots: Rc<dyn Fn()> = {
        let (app, tab, selected, slots) =
            (app.clone(), tab.clone(), selected.clone(), slots.clone());
        Rc::new(move || {
            while let Some(c) = slots.first_child() {
                slots.remove(&c);
            }
            let Some(key) = *selected.borrow() else {
                return;
            };
            let p = app.profile();
            let layers: Vec<Tab> = match tab.get() {
                Tab::Fn => vec![Tab::Fn, Tab::Game],
                Tab::Game => vec![Tab::Game, Tab::EasyShift],
                Tab::EasyShift => vec![Tab::Game, Tab::EasyShift],
            };
            for l in layers {
                let col = gtk::Box::builder()
                    .orientation(gtk::Orientation::Vertical)
                    .spacing(8)
                    .build();
                let title = gtk::Label::new(Some(l.title()));
                title.add_css_class("slot-title");
                let card = gtk::Box::builder()
                    .orientation(gtk::Orientation::Vertical)
                    .valign(gtk::Align::Center)
                    .spacing(4)
                    .build();
                card.add_css_class("slot");
                if l == tab.get() {
                    card.add_css_class("active");
                    title.add_css_class("active");
                }
                let (value, kind) = match action(&p, l, key) {
                    Some(Action::Key(u)) => (keys::usage_label(u), "Taste"),
                    Some(Action::Macro(_)) => ("MAKRO".into(), "Makro"),
                    Some(a @ Action::Raw(_)) => (
                        a.label(),
                        match functions::by_entry(a.entry()) {
                            Some(f) if f.runs == Runs::Host => "Funktion am PC",
                            Some(_) => "Funktion",
                            None => "Werksfunktion",
                        },
                    ),
                    Some(a) => (a.label(), ""),
                    None => ("—".into(), "nicht belegbar"),
                };
                let v = gtk::Label::builder()
                    .label(value)
                    .vexpand(true)
                    .valign(gtk::Align::End)
                    .build();
                v.add_css_class("slot-value");
                let k = gtk::Label::builder()
                    .label(kind)
                    .vexpand(true)
                    .valign(gtk::Align::Start)
                    .build();
                k.add_css_class("slot-kind");
                card.append(&v);
                card.append(&k);
                col.append(&title);
                col.append(&card);
                slots.append(&col);
            }
        })
    };

    let refresh: Rc<dyn Fn()> = {
        let (app, tab, selected, kb, rl, rs, ls) = (
            app.clone(),
            tab.clone(),
            selected.clone(),
            kb.clone(),
            rebuild_list.clone(),
            rebuild_slots.clone(),
            list_stack.clone(),
        );
        Rc::new(move || {
            let p = app.profile();
            let t = tab.get();
            let ed = editable(t);
            let mut m = kb.model.borrow_mut();
            m.overrides = ed
                .iter()
                .filter_map(|k| override_label(&p, t, k).map(|l| (*k, l)))
                .collect();
            m.enabled = Some(ed);
            m.selected = *selected.borrow();
            drop(m);
            drop(p);
            kb.redraw();
            ls.set_visible_child_name(if selected.borrow().is_some() {
                "list"
            } else {
                "hint"
            });
            rl();
            rs();
        })
    };

    // Ebenen-Reiter
    let mut group: Option<gtk::ToggleButton> = None;
    for t in [Tab::Fn, Tab::Game, Tab::EasyShift] {
        let b = gtk::ToggleButton::with_label(t.title());
        if let Some(g) = &group {
            b.set_group(Some(g));
        } else {
            group = Some(b.clone());
        }
        b.set_active(t == Tab::Game);
        let (tab, sel, r) = (tab.clone(), selected.clone(), refresh.clone());
        b.connect_toggled(move |b| {
            if b.is_active() {
                tab.set(t);
                let ok = sel.borrow().is_some_and(|k| editable(t).contains(&k));
                if !ok {
                    *sel.borrow_mut() = None;
                }
                r();
            }
        });
        tabs.append(&b);
    }
    {
        let (sel, r) = (selected.clone(), refresh.clone());
        kb.connect_key(move |k| {
            *sel.borrow_mut() = Some(k);
            r();
        });
    }
    {
        let (app, tab) = (app.clone(), tab.clone());
        reset.connect_clicked(move |_| {
            let t = tab.get();
            app.edit(|p| {
                let f = Profile::factory(p.slot);
                let reps = match t {
                    Tab::Fn => {
                        // nur die FN-Hälften zurücksetzen, die Game-Mode-Hälften bleiben
                        for k in SpecialKind::Fn.keys() {
                            p.fn_table.set(k, true, f.fn_table.get(k, true).unwrap())?;
                        }
                        for k in SpecialKind::MZone.keys() {
                            p.mzone.set(k, true, f.mzone.get(k, true).unwrap())?;
                        }
                        vec![p.fn_table.encode(), p.mzone.encode()]
                    }
                    Tab::Game => {
                        p.game = f.game;
                        for k in SpecialKind::Fn.keys() {
                            p.fn_table
                                .set(k, false, f.fn_table.get(k, false).unwrap())?;
                        }
                        for k in SpecialKind::MZone.keys() {
                            p.mzone.set(k, false, f.mzone.get(k, false).unwrap())?;
                        }
                        vec![p.game.encode(), p.fn_table.encode(), p.mzone.encode()]
                    }
                    Tab::EasyShift => {
                        p.easy_shift = f.easy_shift;
                        p.macros.retain(|m| m.layer != MacroLayer::EasyShift);
                        vec![p.easy_shift.encode()]
                    }
                };
                Ok(reps)
            });
        });
    }
    {
        let r = refresh.clone();
        app.on_change(move || r());
    }
    refresh();
    body.upcast()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_layer_writes_the_right_report() {
        let mut p = Profile::factory(2);
        // normale Taste im Game Mode -> 0x06
        assert_eq!(
            set_action(&mut p, Tab::Game, "q", Action::Key(0x68)).unwrap()[0],
            0x06
        );
        // F5 im Game Mode liegt in der FN-Tabelle (Grundhälfte)
        let r = set_action(&mut p, Tab::Game, "f5", Action::Key(0x69)).unwrap();
        assert_eq!(r[0], 0x0a);
        assert_eq!(p.fn_table.get("f5", false), Some(Action::Key(0x69)));
        assert_eq!(
            p.fn_table.get("f5", true),
            Profile::factory(2).fn_table.get("f5", true),
            "FN-Hälfte unberührt"
        );
        // Navigationstasten mit FN -> M-Zone
        assert_eq!(
            set_action(&mut p, Tab::Fn, "home", Action::Key(0x68)).unwrap()[0],
            0x0b
        );
        assert_eq!(
            set_action(&mut p, Tab::EasyShift, "a", Action::Key(0x68)).unwrap()[0],
            0x0c
        );
        assert!(set_action(&mut p, Tab::Game, "q", Action::Macro(2)).is_err());
        assert!(set_action(&mut p, Tab::EasyShift, "enter", Action::Key(4)).is_err());
    }

    #[test]
    fn editable_keys_match_the_tables() {
        assert_eq!(editable(Tab::EasyShift).len(), 21);
        assert_eq!(editable(Tab::Fn).len(), 23 + 6);
        let g = editable(Tab::Game);
        assert!(g.contains(&"q") && g.contains(&"f5") && g.contains(&"lwin"));
        assert!(!g.contains(&"fn") && !g.contains(&"playpause"));
        let p = Profile::factory(0);
        for k in &g {
            assert!(
                action(&p, Tab::Game, k).is_some(),
                "{k} hat im Game Mode keine Belegung"
            );
        }
    }

    #[test]
    fn override_label_only_for_changes() {
        let mut p = Profile::factory(0);
        assert_eq!(override_label(&p, Tab::Game, "q"), None);
        set_action(&mut p, Tab::Game, "q", Action::Key(0x68)).unwrap();
        assert_eq!(override_label(&p, Tab::Game, "q").as_deref(), Some("F13"));
    }
}
