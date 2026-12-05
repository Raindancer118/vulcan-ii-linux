//! Einstellungen des Hintergrunddienstes: Auto-Switch, Benachrichtigungen, Ziele für „öffnen“-Funktionen.

use crate::app::App;
use gtk::prelude::*;
use std::rc::Rc;
use vulcan2_core::daemon_cfg::{DaemonConfig, Rule};

fn card(title: &str, text: &str) -> gtk::Box {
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
    c
}

fn service_active() -> bool {
    std::process::Command::new("systemctl")
        .args(["--user", "is-active", "--quiet", "vulcan2d.service"])
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// Karten für die Einstellungsseite
pub fn cards(app: &Rc<App>) -> Vec<gtk::Widget> {
    let path = DaemonConfig::path();
    let cfg = DaemonConfig::load(&path);

    let svc = card(
        "HINTERGRUNDDIENST",
        "vulcan2d führt PC-Funktionen aus (Programme, Webseiten, Sperren …), meldet Wechsel per FN-Taste und wechselt Profile nach Programm.",
    );
    let status = gtk::Label::builder().xalign(0.0).build();
    status.add_css_class("small");
    status.set_label(if service_active() {
        "Dienst läuft"
    } else {
        "Dienst läuft nicht (packaging/install.sh richtet ihn ein)"
    });
    svc.append(&status);
    let notify = gtk::CheckButton::with_label("Benachrichtigungen bei Wechseln per Taste");
    notify.set_active(cfg.notify);
    svc.append(&notify);
    {
        let path = path.clone();
        notify.connect_toggled(move |b| {
            let mut c = DaemonConfig::load(&path);
            c.notify = b.is_active();
            let _ = c.save(&path);
        });
    }

    let auto = card(
        "AUTO-SWITCH",
        "Wechselt das Profil, wenn ein Fenster aktiv wird, dessen Klasse oder Titel das Muster enthält (Hyprland). Beispiele: steam_app_730, blender, firefox.",
    );
    let enabled = gtk::CheckButton::with_label("Automatisch wechseln");
    enabled.set_active(cfg.autoswitch.enabled);
    auto.append(&enabled);
    let rules = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .build();
    auto.append(&rules);
    let add_row = gtk::Box::builder().spacing(8).build();
    let pattern = gtk::Entry::builder()
        .placeholder_text("Muster")
        .hexpand(true)
        .build();
    pattern.add_css_class("vk");
    let profiles: Vec<String> = (1..=5).map(|n| format!("Profil {n}")).collect();
    let prof =
        gtk::DropDown::from_strings(&profiles.iter().map(String::as_str).collect::<Vec<_>>());
    let add = gtk::Button::with_label("Hinzufügen");
    add.add_css_class("btn");
    add_row.append(&pattern);
    add_row.append(&prof);
    add_row.append(&add);
    auto.append(&add_row);
    let def_row = gtk::Box::builder().spacing(8).build();
    let dl = gtk::Label::builder().label("Sonst").xalign(0.0).build();
    dl.add_css_class("small");
    let mut def_names = vec!["Profil behalten".to_string()];
    def_names.extend(profiles.iter().cloned());
    let def =
        gtk::DropDown::from_strings(&def_names.iter().map(String::as_str).collect::<Vec<_>>());
    def.set_selected(cfg.autoswitch.default.map(u32::from).unwrap_or(0));
    def_row.append(&dl);
    def_row.append(&def);
    auto.append(&def_row);

    let rebuild: Rc<dyn Fn()> = {
        let (rules, path) = (rules.clone(), path.clone());
        let me: crate::colorpick::Rebuild = Rc::new(std::cell::RefCell::new(None));
        let f: Rc<dyn Fn()> = {
            let me = me.clone();
            Rc::new(move || {
                while let Some(c) = rules.first_child() {
                    rules.remove(&c);
                }
                for r in DaemonConfig::load(&path).autoswitch.rules {
                    let row = gtk::Box::builder().spacing(8).build();
                    let l = gtk::Label::builder()
                        .label(format!("{}  →  Profil {}", r.pattern, r.profile))
                        .hexpand(true)
                        .xalign(0.0)
                        .build();
                    let del = gtk::Button::from_icon_name("user-trash-symbolic");
                    del.add_css_class("flat");
                    {
                        let (path, me) = (path.clone(), me.clone());
                        del.connect_clicked(move |_| {
                            let mut c = DaemonConfig::load(&path);
                            c.autoswitch.rules.retain(|x| x.pattern != r.pattern);
                            let _ = c.save(&path);
                            if let Some(f) = me.borrow().clone() {
                                f();
                            }
                        });
                    }
                    row.append(&l);
                    row.append(&del);
                    rules.append(&row);
                }
            })
        };
        *me.borrow_mut() = Some(f.clone());
        f
    };
    rebuild();
    {
        let path = path.clone();
        enabled.connect_toggled(move |b| {
            let mut c = DaemonConfig::load(&path);
            c.autoswitch.enabled = b.is_active();
            let _ = c.save(&path);
        });
    }
    {
        let (path, rebuild, pattern, prof) =
            (path.clone(), rebuild.clone(), pattern.clone(), prof.clone());
        add.connect_clicked(move |_| {
            let m = pattern.text().trim().to_string();
            if m.is_empty() {
                return;
            }
            let mut c = DaemonConfig::load(&path);
            c.autoswitch.rules.retain(|r| r.pattern != m);
            c.autoswitch.rules.push(Rule {
                pattern: m,
                profile: prof.selected() as u8 + 1,
            });
            let _ = c.save(&path);
            pattern.set_text("");
            rebuild();
        });
    }
    {
        let path = path.clone();
        def.connect_selected_notify(move |d| {
            let mut c = DaemonConfig::load(&path);
            c.autoswitch.default = (d.selected() > 0).then(|| d.selected() as u8);
            let _ = c.save(&path);
        });
    }
    let _ = app;
    vec![svc.upcast(), auto.upcast()]
}

/// Ziel für „öffnen“-Funktionen erfragen (Programm, Datei, Ordner, Webseite)
pub fn ask_target(
    app: &Rc<App>,
    parent: &impl IsA<gtk::Widget>,
    key: &'static str,
    layer: &'static str,
    code: u8,
) {
    let (title, hint) = match code {
        0x01 => (
            "PROGRAMM",
            "Aufruf wie im Terminal, z. B. firefox oder steam steam://rungameid/730",
        ),
        0x05 => ("DOKUMENT", "Pfad zur Datei"),
        0x06 => ("ORDNER", "Pfad zum Ordner"),
        _ => ("WEBSEITE", "Adresse, z. B. https://example.org"),
    };
    let win = gtk::Window::builder()
        .modal(true)
        .title(title)
        .default_width(440)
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
    let t = gtk::Label::builder()
        .label(format!("{title} FÜR {}", key.to_uppercase()))
        .xalign(0.0)
        .build();
    t.add_css_class("panel-title");
    let h = gtk::Label::builder()
        .label(hint)
        .xalign(0.0)
        .wrap(true)
        .build();
    h.add_css_class("hint");
    let entry = gtk::Entry::builder().build();
    entry.add_css_class("vk");
    let slot = app.slot.get() + 1;
    if let Some(cur) = DaemonConfig::load(&DaemonConfig::path()).target_for(slot, layer, key) {
        entry.set_text(cur);
    }
    let ok = gtk::Button::with_label("Übernehmen");
    ok.add_css_class("btn");
    ok.add_css_class("primary");
    ok.set_halign(gtk::Align::End);
    for w in [
        t.upcast_ref::<gtk::Widget>(),
        h.upcast_ref(),
        entry.upcast_ref(),
        ok.upcast_ref(),
    ] {
        b.append(w);
    }
    win.set_child(Some(&b));
    {
        let (w, entry, app) = (win.clone(), entry.clone(), app.clone());
        ok.connect_clicked(move |_| {
            let p = DaemonConfig::path();
            let mut c = DaemonConfig::load(&p);
            c.set_target(slot, layer, key, entry.text().trim());
            if let Err(e) = c.save(&p) {
                app.toast(&e);
            }
            w.close();
        });
    }
    win.present();
}
