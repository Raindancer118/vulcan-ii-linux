//! Profilverwaltung und Einstellungen.

use crate::app::App;
use crate::assets;
use gtk::prelude::*;
use gtk::{gio, glib};
use std::rc::Rc;
use vulcan2_core::profile::Store;
use vulcan2_core::protocol::PROFILES;
use vulcan2_core::swarm;
use vulcan2_core::tables::Action;

fn button(label: &str, primary: bool) -> gtk::Button {
    let b = gtk::Button::with_label(label);
    b.add_css_class("btn");
    if primary {
        b.add_css_class("primary");
    }
    b
}

pub fn profiles(app: &Rc<App>) -> gtk::Widget {
    let flow = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(1)
        .max_children_per_line(5)
        .column_spacing(16)
        .row_spacing(16)
        .homogeneous(true)
        .valign(gtk::Align::Start)
        .build();
    let mut cards = Vec::new();
    for slot in 0..PROFILES {
        let card = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(12)
            .width_request(220)
            .build();
        card.add_css_class("card");
        let num = gtk::Label::builder()
            .label(format!("PROFIL {}", slot + 1))
            .xalign(0.0)
            .build();
        num.add_css_class("small");
        let name = gtk::Entry::builder().build();
        name.add_css_class("vk");
        let summary = gtk::Label::builder().xalign(0.0).wrap(true).build();
        summary.add_css_class("small");
        let row = gtk::Box::builder().spacing(8).build();
        let act = button("Aktivieren", true);
        let reset = button("Tasten zurücksetzen", false);
        row.append(&act);
        row.append(&reset);
        card.append(&num);
        card.append(&name);
        card.append(&summary);
        card.append(&row);
        {
            let app = app.clone();
            act.connect_clicked(move |_| app.activate_profile(slot));
        }
        {
            let app = app.clone();
            reset.connect_clicked(move |_| {
                app.store.borrow_mut().profiles[slot as usize].reset_keys();
                app.write_whole_profile(slot);
            });
        }
        {
            let app = app.clone();
            name.connect_changed(move |e| {
                let t = e.text().to_string();
                let changed = app.store.borrow().profiles[slot as usize].name != t;
                if changed {
                    app.store.borrow_mut().profiles[slot as usize].name = t;
                    app.save();
                    app.notify();
                }
            });
        }
        flow.insert(&card, -1);
        cards.push((card, name, summary, act));
    }
    let refresh = {
        let app = app.clone();
        move || {
            let s = app.store.borrow();
            for (i, (card, name, summary, act)) in cards.iter().enumerate() {
                let p = &s.profiles[i];
                if name.text() != p.name {
                    name.set_text(&p.name);
                }
                let active = app.slot.get() as usize == i;
                if active {
                    card.add_css_class("active")
                } else {
                    card.remove_css_class("active")
                }
                act.set_sensitive(!active);
                act.set_label(if active { "Aktiv" } else { "Aktivieren" });
                summary.set_label(&format!(
                    "{} · Helligkeit {} · {} Makro{}",
                    p.lighting.effect.name(),
                    p.lighting.brightness,
                    p.macros.len(),
                    if p.macros.len() == 1 { "" } else { "s" }
                ));
            }
        }
    };
    refresh();
    app.on_change(refresh);
    let wrap = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .margin_start(28)
        .margin_end(28)
        .margin_bottom(24)
        .build();
    wrap.append(
        &gtk::ScrolledWindow::builder()
            .child(&flow)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build(),
    );
    wrap.upcast()
}

fn pick_file(
    app: &Rc<App>,
    parent: &gtk::Widget,
    title: &str,
    save: bool,
    then: impl Fn(&Rc<App>, std::path::PathBuf) + 'static,
) {
    let dlg = gtk::FileDialog::builder().title(title).modal(true).build();
    let win = parent.root().and_downcast::<gtk::Window>();
    let app = app.clone();
    let cb = move |r: Result<gio::File, glib::Error>| {
        if let Some(p) = r.ok().and_then(|f| f.path()) {
            then(&app, p);
        }
    };
    if save {
        dlg.set_initial_name(Some("vulcan2-profile.json"));
        dlg.save(win.as_ref(), gio::Cancellable::NONE, cb);
    } else {
        dlg.open(win.as_ref(), gio::Cancellable::NONE, cb);
    }
}

pub fn settings(app: &Rc<App>) -> gtk::Widget {
    let col = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(16)
        .margin_start(28)
        .margin_end(28)
        .margin_bottom(24)
        .build();
    let card = |title: &str, text: &str| {
        let c = gtk::Box::builder()
            .orientation(gtk::Orientation::Vertical)
            .spacing(10)
            .build();
        c.add_css_class("card");
        let t = gtk::Label::builder().label(title).xalign(0.0).build();
        t.add_css_class("card-title");
        let d = gtk::Label::builder()
            .label(text)
            .xalign(0.0)
            .wrap(true)
            .build();
        d.add_css_class("small");
        c.append(&t);
        c.append(&d);
        (c, d)
    };

    let (dev, dev_text) = card("GERÄT", "");
    if let Some(photo) = assets::device_photo() {
        let pic = gtk::Picture::for_filename(photo);
        pic.set_can_shrink(true);
        pic.set_height_request(220);
        pic.set_content_fit(gtk::ContentFit::Contain);
        dev.prepend(&pic);
    }
    col.append(&dev);

    let (sw, _) = card(
        "AUS SWARM II ÜBERNEHMEN",
        "Liest die Tastenbelegungen aller Profile aus Swarms RP_VULCAN_II_ISO.ini (unter Windows in %APPDATA%\\Turtle Beach\\Swarm II\\Setting) und überträgt sie in die Tastatur.",
    );
    let import_swarm = button("Datei wählen", false);
    import_swarm.set_halign(gtk::Align::Start);
    sw.append(&import_swarm);
    col.append(&sw);

    let (caps, _) = card(
        "CAPS LOCK",
        "Was die Feststelltaste im aktiven Profil tut. Ab Werk löst sie Easy Shift aus (im Game Mode).",
    );
    let caps_opts: [(&str, Action); 4] = [
        ("Easy Shift", Action::EasyShift),
        ("Feststelltaste", Action::Key(0x39)),
        (
            "Easy Shift für alle Geräte",
            Action::Raw([0, 0, 0x04, 0x0a]),
        ),
        (
            "Easy Shift für alle Geräte feststellen",
            Action::Raw([0, 0, 0x05, 0x0a]),
        ),
    ];
    let caps_drop =
        gtk::DropDown::from_strings(&caps_opts.iter().map(|(n, _)| *n).collect::<Vec<_>>());
    caps_drop.set_halign(gtk::Align::Start);
    caps.append(&caps_drop);
    col.append(&caps);
    let caps_updating = std::rc::Rc::new(std::cell::Cell::new(false));
    {
        let (app, up) = (app.clone(), caps_updating.clone());
        caps_drop.connect_selected_notify(move |d| {
            if up.get() {
                return;
            }
            if let Some((_, a)) = caps_opts.get(d.selected() as usize) {
                let a = *a;
                app.edit(|p| {
                    p.caps.set("caps", false, a)?;
                    Ok(vec![p.caps.encode()])
                });
            }
        });
    }

    let (bk, _) = card(
        "SICHERUNG",
        &format!(
            "Alle fünf Profile liegen in {}.",
            Store::default_path().display()
        ),
    );
    let row = gtk::Box::builder().spacing(8).build();
    let export = button("Exportieren", false);
    let import = button("Importieren", false);
    let read = button("Aus der Tastatur neu lesen", false);
    row.append(&export);
    row.append(&import);
    row.append(&read);
    bk.append(&row);
    col.append(&bk);

    for c in crate::daemon_ui::cards(app) {
        col.append(&c);
    }

    let (art, _) = card(
        "SWARM-GRAFIKEN",
        if assets::available() {
            "Effektbilder aus Swarm II gefunden."
        } else {
            "Ohne Swarms Effektbilder bleiben die Kacheln schlicht. Mit tools/extract_assets.py aus einer Swarm-II-Installation nach ~/.local/share/vulcan2/assets holen."
        },
    );
    col.append(&art);

    {
        let app = app.clone();
        import_swarm.connect_clicked(move |b| {
            pick_file(
                &app,
                b.upcast_ref(),
                "RP_VULCAN_II_ISO.ini wählen",
                false,
                |app, p| {
                    let r = std::fs::read_to_string(&p)
                        .map_err(|e| e.to_string())
                        .and_then(|t| swarm::import_ini(&t));
                    match r {
                        Ok(new) => {
                            {
                                let mut s = app.store.borrow_mut();
                                for (cur, n) in s.profiles.iter_mut().zip(new.profiles) {
                                    let (light, macros, name) = (
                                        cur.lighting.clone(),
                                        cur.macros.clone(),
                                        cur.name.clone(),
                                    );
                                    *cur = n;
                                    cur.lighting = light;
                                    cur.macros = macros;
                                    cur.name = name;
                                }
                            }
                            for slot in 0..PROFILES {
                                app.write_whole_profile(slot);
                            }
                        }
                        Err(e) => app.toast(&e),
                    }
                },
            );
        });
    }
    {
        let app = app.clone();
        export.connect_clicked(move |b| {
            pick_file(
                &app,
                b.upcast_ref(),
                "Profile exportieren",
                true,
                |app, p| match app.store.borrow().save(&p) {
                    Ok(()) => app.toast("Exportiert"),
                    Err(e) => app.toast(&e),
                },
            );
        });
    }
    {
        let app = app.clone();
        import.connect_clicked(move |b| {
            pick_file(
                &app,
                b.upcast_ref(),
                "Profile importieren",
                false,
                |app, p| match Store::load(&p) {
                    Ok(s) => {
                        *app.store.borrow_mut() = s;
                        for slot in 0..PROFILES {
                            app.write_whole_profile(slot);
                        }
                    }
                    Err(e) => app.toast(&e),
                },
            );
        });
    }
    {
        let app = app.clone();
        read.connect_clicked(move |_| app.sync_from_device());
    }
    let refresh = {
        let (app, caps_drop, up) = (app.clone(), caps_drop.clone(), caps_updating.clone());
        move || {
            let cur = app.profile().caps.get("caps", false);
            let idx = caps_opts.iter().position(|(_, a)| Some(*a) == cur);
            up.set(true);
            match idx {
                Some(i) => caps_drop.set_selected(i as u32),
                None => caps_drop.set_selected(gtk::INVALID_LIST_POSITION),
            }
            up.set(false);
            let fw = app.firmware.borrow();
            dev_text.set_label(&if app.connected.get() {
                format!("ROCCAT Vulcan II (1e7d:2f4e) · Firmware {} · aktives Profil {}", if fw.is_empty() { "…" } else { fw.as_str() }, app.slot.get() + 1)
            } else {
                "Keine Tastatur verbunden. Änderungen landen nur im Speicher und werden beim nächsten Verbinden nicht automatisch übertragen.".to_string()
            });
        }
    };
    refresh();
    app.on_change(refresh);
    gtk::ScrolledWindow::builder()
        .child(&col)
        .vexpand(true)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .build()
        .upcast()
}
