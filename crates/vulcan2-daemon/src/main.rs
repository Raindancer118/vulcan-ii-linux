//! vulcan2d: hört auf Meldungen der Vulcan II, führt PC-Funktionen aus, zeigt Wechsel an und wechselt
//! Profile nach aktivem Fenster. Läuft als systemd-Benutzerdienst (packaging/vulcan2d.service).

mod autoswitch;
mod host;

use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;
use vulcan2_core::daemon_cfg::DaemonConfig;
use vulcan2_core::device::Vulcan2;
use vulcan2_core::events::DeviceEvent;
use vulcan2_core::hid::HidTransport;
use vulcan2_core::lighting::BRIGHTNESS_MAX;
use vulcan2_core::profile::Store;

type Dev = Arc<Mutex<Option<Vulcan2<HidTransport>>>>;

fn log(msg: &str) {
    eprintln!("vulcan2d: {msg}");
}

fn in_path(prog: &str) -> bool {
    if prog.contains('/') {
        return Path::new(prog).exists();
    }
    std::env::var_os("PATH")
        .is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(prog).is_file()))
}

fn spawn(cmd: &[String]) -> bool {
    if cmd.is_empty() || !in_path(&cmd[0]) {
        return false;
    }
    match Command::new(&cmd[0])
        .args(&cmd[1..])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    {
        // Abwarten, sonst bleiben Zombies stehen
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
            true
        }
        Err(_) => false,
    }
}

fn notify(cfg: &DaemonConfig, title: &str, body: &str) {
    if cfg.notify {
        let args = [
            "-a",
            "Vulcan II",
            "-i",
            "de.raindancer118.vulcan2",
            "-t",
            "2500",
            title,
            body,
        ];
        spawn(
            &std::iter::once("notify-send")
                .chain(args)
                .map(String::from)
                .collect::<Vec<_>>(),
        );
    }
}

fn profile_name(slot: u8) -> String {
    Store::load_or_factory(&Store::default_path())
        .ok()
        .and_then(|s| s.profiles.get(slot as usize).map(|p| p.name.clone()))
        .unwrap_or_else(|| format!("PROFIL {}", slot + 1))
}

fn handle(ev: DeviceEvent, active: &AtomicU8) {
    let cfg = DaemonConfig::load(&DaemonConfig::path());
    match ev {
        DeviceEvent::ProfileChanged(p) => {
            active.store(p, Ordering::Relaxed);
            notify(&cfg, &format!("Profil {}", p + 1), &profile_name(p));
        }
        DeviceEvent::Lights(on) => notify(&cfg, "Beleuchtung", if on { "an" } else { "aus" }),
        DeviceEvent::Brightness { level, .. } => {
            let pct = u32::from(level.min(BRIGHTNESS_MAX)) * 100 / u32::from(BRIGHTNESS_MAX);
            notify(&cfg, "Helligkeit", &format!("{pct} %"));
        }
        DeviceEvent::EffectChanged { effect, .. } => notify(&cfg, "Effekt", &effect.name()),
        DeviceEvent::HostFunction { code, key, layer } => {
            let slot = active.load(Ordering::Relaxed);
            let store =
                Store::load_or_factory(&Store::default_path()).unwrap_or_else(|_| Store::factory());
            let p = &store.profiles[slot as usize];
            let found = host::key_for(p, code, key, layer);
            let target = found.and_then(|(k, l)| cfg.target_for(slot + 1, l, k));
            match host::commands(code, target) {
                Some(cands) => {
                    if let Some(c) = cands.iter().find(|c| spawn(c)) {
                        log(&format!("Funktion 0x{code:02x}: {}", c.join(" ")));
                    } else {
                        log(&format!(
                            "Funktion 0x{code:02x}: kein passendes Programm gefunden"
                        ));
                    }
                }
                None => log(&format!(
                    "Funktion 0x{code:02x} ohne Ziel oder unbekannt (Taste {found:?})"
                )),
            }
        }
        // 0xfb meldet jeden Tastendruck, nie protokollieren
        DeviceEvent::Other(0xfb) => {}
        DeviceEvent::Other(t) => log(&format!("Meldung 0x{t:02x} ignoriert")),
    }
}

/// Öffnet die Tastatur, sobald sie da ist
fn ensure_open(dev: &Dev, active: &AtomicU8) {
    let mut g = dev.lock().unwrap();
    if g.is_none() {
        if let Ok(t) = HidTransport::open() {
            let mut kb = Vulcan2::new(t);
            if let Ok(p) = kb.active_profile() {
                active.store(p, Ordering::Relaxed);
            }
            log("Tastatur verbunden");
            *g = Some(kb);
        }
    }
}

fn event_loop(dev: Dev, active: Arc<AtomicU8>) {
    loop {
        ensure_open(&dev, &active);
        let ev = {
            let mut g = dev.lock().unwrap();
            match g.as_mut().map(|kb| kb.next_event(200)) {
                Some(Ok(ev)) => ev,
                Some(Err(e)) => {
                    log(&format!("Tastatur getrennt ({e})"));
                    *g = None;
                    None
                }
                None => None,
            }
        };
        match ev {
            Some(ev) => handle(ev, &active),
            // Ohne Tastatur nicht im Leerlauf drehen
            None if dev.lock().unwrap().is_none() => sleep(Duration::from_secs(2)),
            None => sleep(Duration::from_millis(5)),
        }
    }
}

fn autoswitch_loop(dev: Dev, active: Arc<AtomicU8>) {
    loop {
        if !autoswitch::available() {
            sleep(Duration::from_secs(10));
            continue;
        }
        let r = autoswitch::watch(|class, title| {
            let cfg = DaemonConfig::load(&DaemonConfig::path());
            if !cfg.autoswitch.enabled {
                return;
            }
            let Some(want) = cfg
                .profile_for_window(class, title)
                .filter(|p| (1..=5).contains(p))
            else {
                return;
            };
            let slot = want - 1;
            if active.load(Ordering::Relaxed) == slot {
                return;
            }
            if let Some(kb) = dev.lock().unwrap().as_mut() {
                if kb.set_active_profile(slot).is_ok() {
                    active.store(slot, Ordering::Relaxed);
                    notify(&cfg, &format!("Profil {want}"), &profile_name(slot));
                }
            }
        });
        if let Err(e) = r {
            log(&format!("Fensterwechsel nicht lesbar: {e}"));
        }
        sleep(Duration::from_secs(2));
    }
}

fn main() {
    if std::env::args().any(|a| a == "--help" || a == "-h") {
        println!(
            "vulcan2d – Hintergrunddienst für die ROCCAT Vulcan II\nEinstellungen: {}",
            DaemonConfig::path().display()
        );
        return;
    }
    let dev: Dev = Arc::new(Mutex::new(None));
    let active = Arc::new(AtomicU8::new(0));
    {
        let (d, a) = (dev.clone(), active.clone());
        std::thread::spawn(move || autoswitch_loop(d, a));
    }
    log("gestartet");
    event_loop(dev, active);
}
