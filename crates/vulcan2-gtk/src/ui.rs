//! Fenster wie Swarm II im Breitbild: Icon-Leiste links, Kopfzeile mit Gerät und Profil, Seiten rechts.

use crate::app::App;
use crate::{assign, light, pages, style};
use adw::prelude::*;
use gtk::glib;
use std::rc::Rc;

const PAGES: [(&str, &str, &str); 4] = [
    ("assign", "input-keyboard-symbolic", "ZUORDNUNG"),
    ("light", "display-brightness-symbolic", "BELEUCHTUNG"),
    ("profiles", "view-grid-symbolic", "PROFILE"),
    ("settings", "emblem-system-symbolic", "EINSTELLUNGEN"),
];

pub fn build(gapp: &adw::Application, demo: bool, smoke: bool) {
    let css = gtk::CssProvider::new();
    css.load_from_string(style::CSS);
    gtk::style_context_add_provider_for_display(
        &gtk::gdk::Display::default().unwrap(),
        &css,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
    adw::StyleManager::default().set_color_scheme(adw::ColorScheme::ForceDark);

    let app = App::new(demo);
    let win = adw::ApplicationWindow::builder()
        .application(gapp)
        .title("Vulcan II (inofficial Linux build)")
        .default_width(1440)
        .default_height(880)
        .build();
    win.add_css_class("vk");
    win.set_size_request(420, 520);

    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .vexpand(true)
        .hexpand(true)
        .build();
    stack.add_css_class("stage");
    let assign_page = assign::build(&app);
    let light_page = light::build(&app);
    stack.add_named(&assign_page, Some("assign"));
    stack.add_named(&light_page, Some("light"));
    stack.add_named(&pages::profiles(&app), Some("profiles"));
    stack.add_named(&pages::settings(&app), Some("settings"));

    // Seitenleiste
    let side = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();
    side.add_css_class("sidebar");
    let brand = gtk::Image::from_icon_name("input-keyboard-symbolic");
    brand.set_pixel_size(22);
    brand.add_css_class("brand");
    side.append(&brand);
    let page_label = gtk::Label::builder().label(PAGES[0].2).xalign(0.0).build();
    page_label.add_css_class("page-name");
    let mut first: Option<gtk::ToggleButton> = None;
    let start_page = std::env::var("VULCAN2_PAGE").unwrap_or_default();
    for (i, (id, icon, title)) in PAGES.iter().enumerate() {
        let b = gtk::ToggleButton::builder()
            .icon_name(*icon)
            .tooltip_text(*title)
            .build();
        if let Some(f) = &first {
            b.set_group(Some(f));
        } else {
            first = Some(b.clone());
            b.set_active(true);
        }
        if i == 2 {
            let spacer = gtk::Box::builder().vexpand(true).build();
            side.append(&spacer);
        }
        let (stack, pl) = (stack.clone(), page_label.clone());
        b.connect_toggled(move |b| {
            if b.is_active() {
                stack.set_visible_child_name(id);
                pl.set_label(title);
            }
        });
        side.append(&b);
        if start_page == *id {
            b.set_active(true);
        }
    }

    // Kopfzeile
    let top = gtk::Box::builder().spacing(16).build();
    top.add_css_class("topbar");
    let titles = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .hexpand(true)
        .build();
    let dev = gtk::Label::builder().label("VULCAN II").xalign(0.0).build();
    dev.add_css_class("device-name");
    titles.append(&dev);
    titles.append(&page_label);
    let prof = gtk::Label::new(None);
    prof.add_css_class("profile-name");
    let menu = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(2)
        .build();
    let pop = gtk::Popover::builder().child(&menu).build();
    let pbtn = gtk::MenuButton::builder()
        .icon_name("view-list-symbolic")
        .popover(&pop)
        .valign(gtk::Align::Center)
        .build();
    pbtn.add_css_class("profile-btn");
    pbtn.set_tooltip_text(Some("Profil wechseln"));
    let status = gtk::Label::new(None);
    status.add_css_class("small");
    top.append(&titles);
    top.append(&status);
    top.append(&prof);
    top.append(&pbtn);
    let wc = gtk::WindowControls::new(gtk::PackType::End);
    top.append(&wc);

    let main = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .hexpand(true)
        .build();
    let handle = gtk::WindowHandle::builder().child(&top).build();
    main.append(&handle);
    // Bei kleinen Fenstern scrollt der Inhalt, statt das Fenster aufzublähen
    let scroll = gtk::ScrolledWindow::builder()
        .child(&stack)
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .build();
    main.append(&scroll);
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.append(&side);
    root.append(&main);
    app.toasts.set_child(Some(&root));
    win.set_content(Some(&app.toasts));

    // Schmale Fenster: Paneele untereinander
    let bp = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        1080.0,
        adw::LengthUnit::Sp,
    ));
    for page in [&assign_page, &light_page] {
        if let Some(b) = page.downcast_ref::<gtk::Box>() {
            bp.add_setter(
                b,
                "orientation",
                Some(&gtk::Orientation::Vertical.to_value()),
            );
        }
    }
    win.add_breakpoint(bp);

    let refresh = {
        let (app, prof, menu, pop, status) = (
            app.clone(),
            prof.clone(),
            menu.clone(),
            pop.clone(),
            status.clone(),
        );
        move || {
            let s = app.store.borrow();
            prof.set_label(&s.profiles[app.slot.get() as usize].name.to_uppercase());
            status.set_label(if app.connected.get() {
                ""
            } else {
                "nicht verbunden"
            });
            while let Some(c) = menu.first_child() {
                menu.remove(&c);
            }
            for (i, p) in s.profiles.iter().enumerate() {
                let b = gtk::Button::with_label(&format!("{}  {}", i + 1, p.name));
                b.add_css_class("fn-row");
                if i == app.slot.get() as usize {
                    b.add_css_class("current");
                }
                let (app2, pop2) = (app.clone(), pop.clone());
                b.connect_clicked(move |_| {
                    pop2.popdown();
                    app2.activate_profile(i as u8);
                });
                menu.append(&b);
            }
        }
    };
    refresh();
    app.on_change(refresh);
    app.sync_from_device();
    app.follow_active_profile();
    win.present();

    if smoke {
        let w = win.clone();
        glib::timeout_add_local_once(std::time::Duration::from_millis(1500), move || w.close());
    }
    // App am Leben halten, solange das Fenster offen ist
    let keep: Rc<App> = app;
    win.connect_close_request(move |_| {
        let _ = &keep;
        glib::Propagation::Proceed
    });
}
