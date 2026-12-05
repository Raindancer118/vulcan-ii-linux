//! Seite „Beleuchtung“: Effektkacheln rechts, Tastatur mit Farben links, Helligkeit und Tempo darunter.

use crate::app::App;
use crate::assets;
use gtk::glib;
use gtk::prelude::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use vulcan2_core::keys::KEYS;
use vulcan2_core::layout::LED_COUNT;
use vulcan2_core::lighting::{Effect, Rgb, BRIGHTNESS_MAX, SPEED_MAX};

type Change = dyn Fn(&dyn Fn(&mut vulcan2_core::lighting::Lighting));

const PALETTE: [&str; 8] = [
    "#ffffff", "#ff2d2d", "#ff8a1e", "#ffd60a", "#35d07f", "#22c3ee", "#3d6bff", "#b44dff",
];

fn colors_matter(e: Effect) -> bool {
    matches!(
        e,
        Effect::FullyLit | Effect::Custom | Effect::Breath | Effect::Heartbeat
    )
}

fn tile(effect: Effect) -> gtk::Button {
    let face = gtk::Overlay::new();
    face.add_css_class("tile-face");
    face.set_size_request(156, 98);
    if let Some(p) = assets::effect_image(effect) {
        let pic = gtk::Picture::for_filename(p);
        pic.set_content_fit(gtk::ContentFit::Cover);
        pic.set_can_shrink(true);
        face.set_child(Some(&pic));
    } else {
        face.set_child(Some(&gtk::Box::new(gtk::Orientation::Vertical, 0)));
    }
    let name = gtk::Label::builder()
        .label(effect.name())
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .build();
    name.add_css_class("tile-name");
    face.add_overlay(&name);
    let b = gtk::Button::builder().child(&face).build();
    b.add_css_class("tile");
    b
}

pub fn build(app: &Rc<App>) -> gtk::Widget {
    let left = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .hexpand(true)
        .vexpand(true)
        .build();
    left.add_css_class("panel");
    let kb = crate::kb3d::Keyboard3d::new(Rc::new(RefCell::new(crate::kbview::Model::default())));
    kb.area.set_margin_start(24);
    kb.area.set_margin_end(24);
    kb.area.set_margin_top(24);
    left.append(&kb.area);

    // Farbwahl (nur bei Effekten mit Farbe sichtbar)
    let colors_row = gtk::Box::builder()
        .spacing(10)
        .halign(gtk::Align::Center)
        .margin_bottom(8)
        .build();
    let current = Rc::new(Cell::new(Rgb::new(255, 255, 255)));
    let swatches: Rc<RefCell<Vec<(gtk::Button, Rgb)>>> = Rc::new(RefCell::new(Vec::new()));
    let color_hint = gtk::Label::new(None);
    color_hint.add_css_class("hint");
    left.append(&colors_row);
    left.append(&color_hint);

    left.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let controls = gtk::Box::builder()
        .spacing(24)
        .margin_top(18)
        .margin_bottom(22)
        .margin_start(32)
        .margin_end(32)
        .build();
    let power = gtk::ToggleButton::builder()
        .icon_name("system-shutdown-symbolic")
        .valign(gtk::Align::Center)
        .build();
    power.add_css_class("power");
    power.set_tooltip_text(Some("Beleuchtung an/aus"));
    let sliders = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .hexpand(true)
        .build();
    // Textsymbole statt Icons: nicht jedes Icon-Theme hat Helligkeits-Symbole
    let mk_row = |lo_txt: &str, hi_txt: &str, max: f64| {
        let row = gtk::Box::builder().spacing(8).build();
        let lo = gtk::Label::new(Some(lo_txt));
        lo.add_css_class("scale-icon");
        lo.set_width_chars(2);
        let hi = gtk::Label::new(Some(hi_txt));
        hi.add_css_class("scale-icon");
        hi.set_width_chars(2);
        let s = gtk::Scale::with_range(
            gtk::Orientation::Horizontal,
            if max == SPEED_MAX as f64 { 1.0 } else { 0.0 },
            max,
            1.0,
        );
        s.set_hexpand(true);
        s.set_draw_value(false);
        s.add_css_class("vk");
        row.append(&lo);
        row.append(&s);
        row.append(&hi);
        (row, s)
    };
    let (brow, bright) = mk_row("☼", "☀", BRIGHTNESS_MAX as f64);
    let (srow, speed) = mk_row("◂", "▸▸", SPEED_MAX as f64);
    bright.set_tooltip_text(Some("Helligkeit"));
    speed.set_tooltip_text(Some("Tempo"));
    sliders.append(&brow);
    sliders.append(&srow);
    controls.append(&power);
    controls.append(&sliders);
    left.append(&controls);

    let right = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .width_request(380)
        .vexpand(true)
        .build();
    right.add_css_class("panel");
    let rt = gtk::Label::builder()
        .label("LICHTEFFEKTE")
        .xalign(0.0)
        .margin_start(24)
        .margin_top(26)
        .margin_bottom(18)
        .build();
    rt.add_css_class("panel-title");
    right.append(&rt);
    let flow = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .min_children_per_line(2)
        .max_children_per_line(3)
        .column_spacing(10)
        .row_spacing(10)
        .homogeneous(true)
        .margin_start(18)
        .margin_end(18)
        .valign(gtk::Align::Start)
        .build();
    right.append(
        &gtk::ScrolledWindow::builder()
            .child(&flow)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build(),
    );

    let body = gtk::Box::builder()
        .spacing(16)
        .margin_start(28)
        .margin_end(28)
        .margin_bottom(24)
        .vexpand(true)
        .build();
    body.append(&left);
    body.append(&right);

    // Schreiben bündeln: Regler feuern bei jedem Schritt, übertragen wird 250 ms nach der letzten Änderung
    let pending: Rc<RefCell<Option<glib::SourceId>>> = Rc::new(RefCell::new(None));
    let updating = Rc::new(Cell::new(false));
    let commit: Rc<dyn Fn()> = {
        let (app, pending) = (app.clone(), pending.clone());
        Rc::new(move || {
            if let Some(id) = pending.borrow_mut().take() {
                id.remove();
            }
            let (app2, p2) = (app.clone(), pending.clone());
            let id =
                glib::timeout_add_local_once(std::time::Duration::from_millis(250), move || {
                    p2.borrow_mut().take();
                    app2.edit(|p| Ok(vec![p.lighting.encode()]));
                });
            *pending.borrow_mut() = Some(id);
        })
    };
    // Änderung nur im Speicher, Anzeige sofort, Übertragung gebündelt
    let change: Rc<Change> = {
        let (app, commit) = (app.clone(), commit.clone());
        Rc::new(move |f| {
            let slot = app.slot.get() as usize;
            f(&mut app.store.borrow_mut().profiles[slot].lighting);
            app.notify();
            commit();
        })
    };

    let mut tiles = Vec::new();
    for e in Effect::ALL {
        let t = tile(e);
        let ch = change.clone();
        t.connect_clicked(move |_| ch(&|l| l.effect = e));
        flow.insert(&t, -1);
        tiles.push((e, t));
    }
    {
        let (ch, up) = (change.clone(), updating.clone());
        bright.connect_value_changed(move |s| {
            if !up.get() {
                let v = s.value() as u8;
                ch(&|l| l.brightness = v);
            }
        });
    }
    {
        let (ch, up) = (change.clone(), updating.clone());
        speed.connect_value_changed(move |s| {
            if !up.get() {
                let v = s.value() as u8;
                ch(&|l| l.speed = v);
            }
        });
    }
    {
        let (app, ch, up) = (app.clone(), change.clone(), updating.clone());
        let last = Rc::new(Cell::new(BRIGHTNESS_MAX));
        power.connect_toggled(move |b| {
            if up.get() {
                return;
            }
            let cur = app.profile().lighting.brightness;
            if !b.is_active() {
                last.set(cur.max(1));
                ch(&|l| l.brightness = 0);
            } else {
                let v = last.get();
                ch(&|l| l.brightness = v);
            }
        });
    }
    for hex in PALETTE {
        let c = Rgb::parse_hex(hex).unwrap();
        let b = gtk::Button::new();
        b.add_css_class("swatch");
        let css = gtk::CssProvider::new();
        css.load_from_string(&format!("button {{ background-color: {hex}; }}"));
        #[allow(deprecated)] // Farbe je Knopf, ohne eigene Klasse pro Farbe
        b.style_context()
            .add_provider(&css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
        let (app, cur, ch, sw) = (
            app.clone(),
            current.clone(),
            change.clone(),
            swatches.clone(),
        );
        b.connect_clicked(move |_| {
            cur.set(c);
            // Fully Lit, Breath, Heartbeat: eine Farbe für alles; Custom: Pinsel für Tastenklicks
            if app.profile().lighting.effect != Effect::Custom {
                ch(&|l| l.colors = vec![c; LED_COUNT]);
            }
            for (btn, col) in sw.borrow().iter() {
                if *col == c {
                    btn.add_css_class("active")
                } else {
                    btn.remove_css_class("active")
                }
            }
        });
        colors_row.append(&b);
        swatches.borrow_mut().push((b, c));
    }
    {
        let (app, cur, ch) = (app.clone(), current.clone(), change.clone());
        kb.connect_key(move |k| {
            if app.profile().lighting.effect != Effect::Custom {
                return;
            }
            let Some(led) = KEYS.iter().find(|x| x.name == k).and_then(|x| x.led) else {
                return;
            };
            let c = cur.get();
            ch(&|l| {
                if l.colors.len() < LED_COUNT {
                    l.colors.resize(LED_COUNT, Rgb::BLACK);
                }
                l.colors[led as usize] = c;
            });
        });
    }

    let refresh: Rc<dyn Fn()> = {
        let (app, kb, up) = (app.clone(), kb.clone(), updating.clone());
        let (bright, speed, power, srow, colors_row, color_hint) = (
            bright.clone(),
            speed.clone(),
            power.clone(),
            srow.clone(),
            colors_row.clone(),
            color_hint.clone(),
        );
        Rc::new(move || {
            let l = app.profile().lighting.clone();
            up.set(true);
            bright.set_value(l.brightness as f64);
            speed.set_value(l.speed as f64);
            power.set_active(l.brightness > 0);
            up.set(false);
            srow.set_visible(l.effect.has_speed());
            colors_row.set_visible(colors_matter(l.effect));
            color_hint.set_label(if l.effect == Effect::Custom {
                "Farbe wählen, dann auf Tasten klicken"
            } else {
                ""
            });
            color_hint.set_visible(l.effect == Effect::Custom);
            {
                let mut m = kb.model.borrow_mut();
                m.colors = Some(crate::fx::frame(&l, now_secs()));
                m.enabled = None;
            }
            kb.redraw();
            for (e, t) in &tiles {
                if *e == l.effect {
                    t.add_css_class("active")
                } else {
                    t.remove_css_class("active")
                }
            }
        })
    };
    {
        let r = refresh.clone();
        app.on_change(move || r());
    }
    // Animation: nur, solange die Seite zu sehen ist und der Effekt sich bewegt
    {
        let (app, kb2) = (app.clone(), kb.clone());
        kb.area.add_tick_callback(move |area, _| {
            if area.is_mapped() {
                let l = app.profile().lighting.clone();
                if crate::fx::animated(l.effect) && l.brightness > 0 {
                    kb2.model.borrow_mut().colors = Some(crate::fx::frame(&l, now_secs()));
                    area.queue_draw();
                }
            }
            glib::ControlFlow::Continue
        });
    }
    refresh();
    body.upcast()
}

fn now_secs() -> f64 {
    glib::monotonic_time() as f64 / 1e6
}
