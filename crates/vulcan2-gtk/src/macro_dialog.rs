//! Makro anlegen: Text, der beim Auslösen getippt wird, mit fester Verzögerung zwischen den Ereignissen.

use crate::app::App;
use gtk::prelude::*;
use std::rc::Rc;
use vulcan2_core::macros::{type_text, MacroLayer};

pub fn open(app: &Rc<App>, parent: &impl IsA<gtk::Widget>, key: &'static str, fn_layer: bool) {
    let win = gtk::Window::builder()
        .modal(true)
        .title("Makro")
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
        .label(format!("MAKRO FÜR {}", key.to_uppercase()))
        .xalign(0.0)
        .build();
    title.add_css_class("panel-title");
    let hint = gtk::Label::builder()
        .label("Der Text wird beim Auslösen getippt. Großbuchstaben gehen mit Umschalt, Umlaute und Sonderzeichen außer , . - + # < nicht.")
        .wrap(true)
        .xalign(0.0)
        .build();
    hint.add_css_class("hint");
    let text = gtk::Entry::builder()
        .placeholder_text("z. B. gg wp")
        .build();
    text.add_css_class("vk");
    let delay_row = gtk::Box::builder().spacing(12).build();
    let dl = gtk::Label::builder()
        .label("Pause zwischen Tasten (ms)")
        .hexpand(true)
        .xalign(0.0)
        .build();
    dl.add_css_class("hint");
    let delay = gtk::SpinButton::with_range(20.0, 1000.0, 10.0);
    delay.set_value(40.0);
    delay_row.append(&dl);
    delay_row.append(&delay);
    let rep_row = gtk::Box::builder().spacing(12).build();
    let rl = gtk::Label::builder()
        .label("Wiederholungen")
        .hexpand(true)
        .xalign(0.0)
        .build();
    rl.add_css_class("hint");
    let repeat = gtk::SpinButton::with_range(1.0, 255.0, 1.0);
    repeat.set_value(1.0);
    rep_row.append(&rl);
    rep_row.append(&repeat);
    let buttons = gtk::Box::builder()
        .spacing(8)
        .halign(gtk::Align::End)
        .margin_top(8)
        .build();
    let cancel = gtk::Button::with_label("Abbrechen");
    cancel.add_css_class("btn");
    let ok = gtk::Button::with_label("Speichern");
    ok.add_css_class("btn");
    ok.add_css_class("primary");
    buttons.append(&cancel);
    buttons.append(&ok);
    for w in [
        title.upcast_ref::<gtk::Widget>(),
        hint.upcast_ref(),
        text.upcast_ref(),
        delay_row.upcast_ref(),
        rep_row.upcast_ref(),
        buttons.upcast_ref(),
    ] {
        b.append(w);
    }
    win.set_child(Some(&b));
    {
        let w = win.clone();
        cancel.connect_clicked(move |_| w.close());
    }
    {
        let (w, app) = (win.clone(), app.clone());
        ok.connect_clicked(move |_| {
            let t = text.text().to_string();
            if t.is_empty() {
                return;
            }
            let events = match type_text(&t, delay.value() as u32) {
                Ok(e) => e,
                Err(e) => {
                    app.toast(&e);
                    return;
                }
            };
            let layer = if fn_layer {
                MacroLayer::Fn
            } else {
                MacroLayer::EasyShift
            };
            let n = repeat.value() as u16;
            app.edit(|p| {
                let mut reps = p.set_macro(key, layer, &t, events)?;
                if let Some(m) = p.macro_for(key, layer) {
                    m.set_repeat(n);
                    reps[0] = m.encode();
                }
                Ok(reps)
            });
            w.close();
        });
    }
    win.present();
}
