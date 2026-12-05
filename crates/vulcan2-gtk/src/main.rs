mod app;
mod assets;
mod assign;
mod colorpick;
mod daemon_ui;
mod fx;
mod hotkey_dialog;
mod kbview;
mod light;
mod macro_dialog;
mod pages;
mod style;
mod ui;

use adw::prelude::*;
use gtk::glib;

fn main() -> glib::ExitCode {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let demo = smoke || std::env::args().any(|a| a == "--demo");
    // Im Smoke-Test nicht an eine schon laufende Instanz weiterreichen, sonst wäre der Test sofort grün
    let flags = if smoke {
        gtk::gio::ApplicationFlags::NON_UNIQUE
    } else {
        gtk::gio::ApplicationFlags::default()
    };
    let app = adw::Application::builder()
        .application_id("de.raindancer118.vulcan2")
        .flags(flags)
        .build();
    app.connect_activate(move |app| ui::build(app, demo, smoke));
    // GTK soll unser --demo nicht als unbekannte Option ablehnen
    app.run_with_args::<&str>(&[])
}
