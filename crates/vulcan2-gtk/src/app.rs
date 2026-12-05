//! Zustand der Oberfläche: Profilspeicher, Gerät (im Hintergrund-Thread angesprochen) und Benachrichtigung der Seiten.

use gtk::{gio, glib};
use std::cell::{Cell, Ref, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use vulcan2_core::device::{Error, Vulcan2};
use vulcan2_core::hid::HidTransport;
use vulcan2_core::profile::{Profile, Store};
use vulcan2_core::protocol::PROFILES;

pub type Kb = Vulcan2<HidTransport>;

pub struct App {
    pub store: RefCell<Store>,
    dev: Arc<Mutex<Option<Kb>>>,
    pub connected: Cell<bool>,
    /// Im Demo-Modus wird nichts gespeichert
    persist: bool,
    /// Profil, das angezeigt und bearbeitet wird (folgt dem aktiven Profil der Tastatur)
    pub slot: Cell<u8>,
    pub firmware: RefCell<String>,
    /// Report 0x0d (Licht an/aus), gerätweit statt je Profil
    pub misc: RefCell<Option<vulcan2_core::misc::MiscSettings>>,
    pub toasts: adw::ToastOverlay,
    /// Zählt eigene Profilwechsel, damit eine ältere Abfrage sie nicht zurückdreht
    switches: Cell<u64>,
    polling: Cell<bool>,
    listeners: RefCell<Vec<Box<dyn Fn()>>>,
}

impl App {
    pub fn new(demo: bool) -> Rc<App> {
        let path = Store::default_path();
        let store = Store::load_or_factory(&path).unwrap_or_else(|e| {
            eprintln!("Speicher nicht lesbar ({e}), starte mit Werkszustand");
            Store::factory()
        });
        let dev = if demo {
            None
        } else {
            HidTransport::open().ok().map(Vulcan2::new)
        };
        let connected = dev.is_some();
        Rc::new(App {
            store: RefCell::new(store),
            dev: Arc::new(Mutex::new(dev)),
            connected: Cell::new(connected),
            persist: !demo,
            slot: Cell::new(0),
            firmware: RefCell::new(String::new()),
            misc: RefCell::new(None),
            toasts: adw::ToastOverlay::new(),
            switches: Cell::new(0),
            polling: Cell::new(false),
            listeners: RefCell::new(Vec::new()),
        })
    }

    pub fn profile(&self) -> Ref<'_, Profile> {
        Ref::map(self.store.borrow(), |s| {
            &s.profiles[self.slot.get() as usize]
        })
    }

    pub fn on_change<F: Fn() + 'static>(&self, f: F) {
        self.listeners.borrow_mut().push(Box::new(f));
    }

    pub fn notify(&self) {
        for f in self.listeners.borrow().iter() {
            f();
        }
    }

    pub fn toast(&self, msg: &str) {
        let t = adw::Toast::new(msg);
        t.set_timeout(3);
        self.toasts.add_toast(t);
    }

    pub fn save(&self) {
        if !self.persist {
            return;
        }
        if let Err(e) = self.store.borrow().save(&Store::default_path()) {
            self.toast(&format!("Speichern fehlgeschlagen: {e}"));
        }
    }

    /// Führt `f` mit der Tastatur im Hintergrund aus und ruft danach `done` im GTK-Thread auf.
    pub fn with_device<T, F, D>(self: &Rc<Self>, f: F, done: D)
    where
        T: Send + 'static,
        F: FnOnce(&mut Kb) -> Result<T, Error> + Send + 'static,
        D: FnOnce(&Rc<App>, Result<T, String>) + 'static,
    {
        let dev = self.dev.clone();
        let app = self.clone();
        let job = gio::spawn_blocking(move || {
            let mut g = dev
                .lock()
                .map_err(|_| "Gerätezugriff blockiert".to_string())?;
            match g.as_mut() {
                Some(kb) => f(kb).map_err(|e| e.to_string()),
                None => Err("keine Tastatur verbunden".to_string()),
            }
        });
        glib::spawn_future_local(async move {
            let r = job
                .await
                .unwrap_or_else(|_| Err("Gerätezugriff abgebrochen".into()));
            done(&app, r);
        });
    }

    /// Ändert das aktuelle Profil, speichert und schreibt die zurückgegebenen Reports in die Tastatur.
    pub fn edit<F: FnOnce(&mut Profile) -> Result<Vec<Vec<u8>>, String>>(self: &Rc<Self>, f: F) {
        let slot = self.slot.get() as usize;
        let reports = match f(&mut self.store.borrow_mut().profiles[slot]) {
            Ok(r) => r,
            Err(e) => {
                self.toast(&e);
                return;
            }
        };
        self.save();
        self.notify();
        if !self.connected.get() || reports.is_empty() {
            return;
        }
        self.with_device(
            move |kb| {
                for r in &reports {
                    kb.write_report(r)?;
                }
                Ok(())
            },
            |app, r| {
                if let Err(e) = r {
                    app.toast(&format!("Nicht übertragen: {e}"));
                }
            },
        );
    }

    /// Beim Start: Firmware, aktives Profil und alles Lesbare aus der Tastatur holen.
    pub fn sync_from_device(self: &Rc<Self>) {
        if !self.connected.get() {
            return;
        }
        let profiles = self.store.borrow().profiles.clone();
        self.with_device(
            move |kb| {
                let fw = kb.info()?.firmware_string();
                let active = kb.active_profile()?;
                let misc = kb.misc().ok();
                let mut ps = profiles;
                for p in ps.iter_mut() {
                    kb.read_profile_into(p)?;
                }
                Ok((fw, active, ps, misc))
            },
            |app, r| match r {
                Ok((fw, active, ps, misc)) => {
                    *app.firmware.borrow_mut() = fw;
                    *app.misc.borrow_mut() = misc;
                    app.slot.set(active);
                    app.store.borrow_mut().profiles = ps;
                    app.save();
                    app.notify();
                }
                Err(e) => app.toast(&format!("Lesen fehlgeschlagen: {e}")),
            },
        );
    }

    /// Folgt Profilwechseln an der Tastatur (FN+1…5, Auto-Switch), sonst bearbeitet die GUI ein
    /// anderes Profil als das, das gerade leuchtet.
    pub fn follow_active_profile(self: &Rc<Self>) {
        if !self.connected.get() {
            return;
        }
        let app = self.clone();
        glib::timeout_add_seconds_local(1, move || {
            if !app.polling.replace(true) {
                let started = app.switches.get();
                app.with_device(
                    |kb| kb.active_profile(),
                    move |app, r| {
                        app.polling.set(false);
                        if let Ok(p) = r {
                            if p < PROFILES && p != app.slot.get() && app.switches.get() == started {
                                app.slot.set(p);
                                app.notify();
                            }
                        }
                    },
                );
            }
            glib::ControlFlow::Continue
        });
    }

    /// Beleuchtung an/aus (Report 0x0d, Byte 6)
    pub fn lights_on(&self) -> bool {
        self.misc.borrow().as_ref().is_none_or(|m| m.lights_on())
    }

    pub fn set_lights(self: &Rc<Self>, on: bool) {
        let m = {
            let mut g = self.misc.borrow_mut();
            let m = g.get_or_insert(vulcan2_core::misc::MiscSettings {
                raw: [0x0d, 0x10, 0, 0, 0x05, 0x0f, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
            });
            m.set_lights(on);
            *m
        };
        self.notify();
        if self.connected.get() {
            self.with_device(
                move |kb| kb.write_misc(&m),
                |app, r| {
                    if let Err(e) = r {
                        app.toast(&format!("Licht nicht umgeschaltet: {e}"));
                    }
                },
            );
        }
    }

    pub fn activate_profile(self: &Rc<Self>, slot: u8) {
        if slot >= PROFILES {
            return;
        }
        self.slot.set(slot);
        self.switches.set(self.switches.get() + 1);
        self.notify();
        if self.connected.get() {
            self.with_device(
                move |kb| kb.set_active_profile(slot),
                |app, r| {
                    if let Err(e) = r {
                        app.toast(&format!("Profilwechsel fehlgeschlagen: {e}"));
                    }
                },
            );
        }
    }

    /// Ganzes Profil (alle schreibbaren Reports) übertragen, z. B. nach Import oder Zurücksetzen
    pub fn write_whole_profile(self: &Rc<Self>, slot: u8) {
        self.save();
        self.notify();
        if !self.connected.get() {
            return;
        }
        let p = self.store.borrow().profiles[slot as usize].clone();
        self.with_device(
            move |kb| kb.write_profile(&p),
            move |app, r| match r {
                Ok(()) => app.toast(&format!("Profil {} übertragen", slot + 1)),
                Err(e) => app.toast(&format!("Nicht übertragen: {e}")),
            },
        );
    }
}
