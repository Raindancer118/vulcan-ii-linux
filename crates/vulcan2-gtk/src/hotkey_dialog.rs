//! Hotkey festlegen: Modifier (Strg, Shift, Alt, Win) plus eine Taste. Die Firmware tippt die Kombination selbst.

use crate::app::App;
use crate::assign::{set_action, Tab};
use gtk::prelude::*;
use std::rc::Rc;
use vulcan2_core::keys::{usage_label, KEYS};
use vulcan2_core::tables::{Action, Mods};

/// Tasten, die als Hauptkey taugen (keine Modifier, keine Medientasten)
fn targets() -> Vec<(String, u8)> {
    let mut v: Vec<(String, u8)> = KEYS
        .iter()
        .filter(|k| k.usage != 0 && !(0xe0..=0xe7).contains(&k.usage) && k.usage != 0xf1)
        .map(|k| {
            (
                if k.label.is_empty() {
                    "LEERTASTE".to_string()
                } else {
                    k.label.to_string()
                },
                k.usage,
            )
        })
        .collect();
    v.extend((13..=24u8).map(|n| (format!("F{n}"), 0x68 + n - 13)));
    v
}

pub fn open(app: &Rc<App>, parent: &impl IsA<gtk::Widget>, key: &'static str, tab: Tab) {
    let win = gtk::Window::builder()
        .modal(true)
        .title("Hotkey")
        .default_width(420)
        .resizable(false)
        .build();
    if let Some(root) = parent.root().and_downcast::<gtk::Window>() {
        win.set_transient_for(Some(&root));
    }
    win.add_css_class("vk");
    let b = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(24)
        .margin_bottom(24)
        .margin_start(24)
        .margin_end(24)
        .build();
    let title = gtk::Label::builder()
        .label(format!("HOTKEY FÜR {}", key.to_uppercase()))
        .xalign(0.0)
        .build();
    title.add_css_class("panel-title");
    b.append(&title);

    let mods_row = gtk::Box::builder().spacing(8).build();
    let mods: Vec<(gtk::ToggleButton, Mods)> = [
        ("STRG", Mods::CTRL),
        ("SHIFT", Mods::SHIFT),
        ("ALT", Mods::ALT),
        ("WIN", Mods::WIN),
    ]
    .into_iter()
    .map(|(l, m)| {
        let t = gtk::ToggleButton::with_label(l);
        t.add_css_class("btn");
        mods_row.append(&t);
        (t, m)
    })
    .collect();
    b.append(&mods_row);

    let list = targets();
    let names: Vec<String> = list.iter().map(|(n, _)| n.clone()).collect();
    let model = gtk::StringList::new(&names.iter().map(String::as_str).collect::<Vec<_>>());
    let expr = gtk::PropertyExpression::new(
        gtk::StringObject::static_type(),
        None::<gtk::Expression>,
        "string",
    );
    let drop = gtk::DropDown::builder()
        .model(&model)
        .enable_search(true)
        .expression(&expr)
        .build();
    b.append(&drop);

    let preview = gtk::Label::builder().xalign(0.0).build();
    preview.add_css_class("hint");
    b.append(&preview);

    let current = {
        let (mods, drop, list) = (mods.clone(), drop.clone(), list.clone());
        move || {
            let m = mods
                .iter()
                .filter(|(t, _)| t.is_active())
                .fold(Mods::default(), |a, (_, m)| a | *m);
            let u = list
                .get(drop.selected() as usize)
                .map(|(_, u)| *u)
                .unwrap_or(0x04);
            Action::Hotkey(m, u)
        }
    };
    let update = {
        let (preview, current) = (preview.clone(), current.clone());
        move || {
            if let Action::Hotkey(m, u) = current() {
                preview.set_label(&format!("Ergebnis: {}{}", m.label(), usage_label(u)));
            }
        }
    };
    update();
    for (t, _) in &mods {
        let u = update.clone();
        t.connect_toggled(move |_| u());
    }
    {
        let u = update.clone();
        drop.connect_selected_notify(move |_| u());
    }

    let buttons = gtk::Box::builder()
        .spacing(8)
        .halign(gtk::Align::End)
        .margin_top(8)
        .build();
    let cancel = gtk::Button::with_label("Abbrechen");
    cancel.add_css_class("btn");
    let ok = gtk::Button::with_label("Übernehmen");
    ok.add_css_class("btn");
    ok.add_css_class("primary");
    buttons.append(&cancel);
    buttons.append(&ok);
    b.append(&buttons);
    win.set_child(Some(&b));
    {
        let w = win.clone();
        cancel.connect_clicked(move |_| w.close());
    }
    {
        let (w, app) = (win.clone(), app.clone());
        ok.connect_clicked(move |_| {
            let a = current();
            app.edit(|p| set_action(p, tab, key, a).map(|r| vec![r]));
            w.close();
        });
    }
    win.present();
}
