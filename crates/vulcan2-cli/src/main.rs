use std::process::ExitCode;
use vulcan2_core::device::Vulcan2;
use vulcan2_core::hid::HidTransport;
use vulcan2_core::keys;
use vulcan2_core::layout::{Layout, LED_COUNT};
use vulcan2_core::lighting::{Effect, Rgb, BRIGHTNESS_MAX, SPEED_MAX};
use vulcan2_core::macros::MacroLayer;
use vulcan2_core::profile::{Profile, Store};
use vulcan2_core::protocol::PROFILES;
use vulcan2_core::swarm;
use vulcan2_core::tables::Action;

const USAGE: &str = "\
vulcan2 – ROCCAT Vulcan II unter Linux (inoffiziell)

  info                          Firmware, Layout, aktives Profil
  profile [N]                   aktives Profil zeigen oder auf N (1–5) wechseln
  read [N]                      Profile aus der Tastatur in den Speicher lesen
  write [N]                     Profile aus dem Speicher in die Tastatur schreiben
  diff [N]                      Speicher und Tastatur vergleichen
  reset N                       Tastenbelegung von Profil N auf Werkszustand (Licht bleibt)
  import-swarm DATEI            Belegungen aus Swarms RP_VULCAN_II_ISO.ini übernehmen
  export DATEI | import DATEI   Speicher sichern oder zurückholen (JSON)
  effect NAME [--speed S] [--brightness B] [--color #rrggbb]
  key TASTE ZIEL [--layer game|fn|easyshift|standard]
  functions                     alle belegbaren Funktionen (für ZIEL)
  caps easyshift|capslock       Funktion der Feststelltaste im Profil
  light on|off                  Beleuchtung ein- oder ausschalten
  target TASTE ZIEL [--layer fn|easyshift]   Ziel für „öffnen“-Funktionen (Programm, Datei, URL)
  autoswitch [on|off|list|add MUSTER N|remove MUSTER|default N|default off]
  macro TASTE \"TEXT\" [--layer easyshift|fn] [--delay MS] [--repeat N]
  show FARBE [TASTE=FARBE…]     Farben sofort zeigen (nichts wird gespeichert)
  off                           zurück zum gespeicherten Effekt

Optionen: --profile N (Standard: aktives Profil). Effekte: aimo, colorwave, fullylit, snake,
heartbeat, breathe, fadefx, ripple, custom. ZIEL: Tastenname, f13–f24, off, eine Funktion (volume-up, profile-2 …) oder ein Hotkey (strg+shift+t).
Speicher: ~/.local/share/vulcan2/profiles.json";

type Res<T> = Result<T, Box<dyn std::error::Error>>;

struct Args {
    pos: Vec<String>,
    opts: Vec<(String, String)>,
}

impl Args {
    fn parse(raw: &[String]) -> Result<Args, String> {
        let (mut pos, mut opts) = (Vec::new(), Vec::new());
        let mut it = raw.iter();
        while let Some(a) = it.next() {
            if let Some(k) = a.strip_prefix("--") {
                let v = it
                    .next()
                    .ok_or_else(|| format!("--{k} braucht einen Wert"))?;
                opts.push((k.to_string(), v.clone()));
            } else {
                pos.push(a.clone());
            }
        }
        Ok(Args { pos, opts })
    }

    fn opt(&self, k: &str) -> Option<&str> {
        self.opts
            .iter()
            .rev()
            .find(|(a, _)| a == k)
            .map(|(_, v)| v.as_str())
    }

    fn num(&self, k: &str, max: u8) -> Result<Option<u8>, String> {
        self.opt(k)
            .map(|v| {
                v.parse::<u8>()
                    .ok()
                    .filter(|n| *n <= max)
                    .ok_or_else(|| format!("--{k}: 0 bis {max}"))
            })
            .transpose()
    }
}

fn profile_arg(s: &str) -> Result<u8, String> {
    s.parse::<u8>()
        .ok()
        .filter(|n| (1..=PROFILES).contains(n))
        .map(|n| n - 1)
        .ok_or_else(|| format!("Profil 1 bis {PROFILES} erwartet: {s}"))
}

/// Ziel einer Belegung: Tastenname, f13–f24 oder off
fn target(s: &str) -> Result<Action, String> {
    let l = s.to_lowercase();
    if l == "off" || l == "aus" {
        return Ok(Action::Disabled);
    }
    if let Some(n) = l
        .strip_prefix('f')
        .and_then(|n| n.parse::<u8>().ok())
        .filter(|n| (13..=24).contains(n))
    {
        return Ok(Action::Key(0x68 + n - 13));
    }
    if let Some(f) = vulcan2_core::functions::by_id(&l) {
        return Ok(f.action());
    }
    // Hotkey: strg+shift+t, ctrl+c, alt+f4, win+e
    if l.contains('+') && l.len() > 1 {
        let parts: Vec<&str> = l.split('+').collect();
        let (last, mods) = parts.split_last().unwrap();
        let mut m = vulcan2_core::tables::Mods::default();
        for p in mods {
            m = m | match *p {
                "strg" | "ctrl" => vulcan2_core::tables::Mods::CTRL,
                "shift" => vulcan2_core::tables::Mods::SHIFT,
                "alt" => vulcan2_core::tables::Mods::ALT,
                "win" | "super" => vulcan2_core::tables::Mods::WIN,
                other => return Err(format!("unbekannter Modifier: {other}")),
            };
        }
        return match target(last)? {
            Action::Key(u) => Ok(Action::Hotkey(m, u)),
            _ => Err(format!("Hotkey braucht eine Taste am Ende: {s}")),
        };
    }
    match keys::by_name(&l) {
        Some(k) if k.usage != 0 => Ok(Action::Key(k.usage)),
        _ => Err(format!(
            "unbekanntes Ziel: {s} (vulcan2 functions zeigt alle Funktionen)"
        )),
    }
}

fn parse_show(args: &[String]) -> Result<Vec<Rgb>, String> {
    let (base, rest) = args
        .split_first()
        .ok_or("show braucht mindestens eine Farbe")?;
    let base = Rgb::parse_hex(base).ok_or_else(|| format!("keine Farbe: {base}"))?;
    let mut colors = vec![base; LED_COUNT];
    for a in rest {
        let (key, col) = a
            .split_once('=')
            .ok_or_else(|| format!("erwartet TASTE=FARBE: {a}"))?;
        let id = Layout::De
            .led(key)
            .ok_or_else(|| format!("unbekannte Taste: {key}"))?;
        colors[id as usize] = Rgb::parse_hex(col).ok_or_else(|| format!("keine Farbe: {col}"))?;
    }
    Ok(colors)
}

fn slots(a: &Args, kb: &mut Vulcan2<HidTransport>) -> Res<Vec<u8>> {
    Ok(match a.pos.get(1) {
        Some(n) => vec![profile_arg(n)?],
        None if a.pos[0] == "read" || a.pos[0] == "write" || a.pos[0] == "diff" => {
            (0..PROFILES).collect()
        }
        None => vec![kb.active_profile()?],
    })
}

fn chosen(a: &Args, kb: &mut Vulcan2<HidTransport>) -> Res<u8> {
    Ok(match a.opt("profile") {
        Some(p) => profile_arg(p)?,
        None => kb.active_profile()?,
    })
}

fn readable_diff(store: &Profile, dev: &Profile) -> Vec<&'static str> {
    let mut d = Vec::new();
    if store.standard != dev.standard {
        d.push("normale Belegung");
    }
    if store.game != dev.game {
        d.push("Game Mode");
    }
    if store.fn_table != dev.fn_table {
        d.push("FN");
    }
    if store.caps != dev.caps {
        d.push("Caps Lock");
    }
    if store.mzone != dev.mzone {
        d.push("M-Zone");
    }
    if store.easy_shift != dev.easy_shift {
        d.push("Easy Shift");
    }
    if store.lighting != dev.lighting {
        d.push("Beleuchtung");
    }
    d
}

fn run(raw: &[String]) -> Res<()> {
    let a = Args::parse(raw)?;
    let Some(cmd) = a.pos.first().map(|s| s.as_str()) else {
        println!("{USAGE}");
        return Ok(());
    };
    let path = Store::default_path();
    match cmd {
        "help" | "-h" => {
            println!("{USAGE}");
            return Ok(());
        }
        "import-swarm" => {
            let f = a.pos.get(1).ok_or("Pfad zur RP_VULCAN_II_ISO.ini fehlt")?;
            let text = std::fs::read_to_string(f)?;
            let mut store = swarm::import_ini(&text)?;
            // Licht und Makros stehen nicht in Swarms Datei, die bisherigen behalten
            if let Ok(old) = Store::load_or_factory(&path) {
                for (n, o) in store.profiles.iter_mut().zip(old.profiles) {
                    n.lighting = o.lighting;
                    n.macros = o.macros;
                    n.name = o.name;
                }
            }
            store.save(&path)?;
            println!(
                "Belegungen aller 5 Profile übernommen -> {}",
                path.display()
            );
            return Ok(());
        }
        "functions" => {
            use vulcan2_core::functions::{in_category, Category, Runs};
            for c in Category::ALL {
                println!("{}", c.title());
                for f in in_category(c) {
                    let pc = if f.runs == Runs::Host {
                        "  (am PC, braucht vulcan2d)"
                    } else {
                        ""
                    };
                    println!("  {:<20} {}{pc}", f.id, f.name);
                }
            }
            return Ok(());
        }
        "autoswitch" => {
            use vulcan2_core::daemon_cfg::{DaemonConfig, Rule};
            let p = DaemonConfig::path();
            let mut c = DaemonConfig::load(&p);
            match (a.pos.get(1).map(|s| s.as_str()), a.pos.get(2), a.pos.get(3)) {
                (Some("on"), _, _) => c.autoswitch.enabled = true,
                (Some("off"), _, _) => c.autoswitch.enabled = false,
                (Some("add"), Some(m), Some(n)) => {
                    let n = profile_arg(n)? + 1;
                    c.autoswitch.rules.retain(|r| &r.pattern != m);
                    c.autoswitch.rules.push(Rule {
                        pattern: m.clone(),
                        profile: n,
                    });
                }
                (Some("remove"), Some(m), _) => c.autoswitch.rules.retain(|r| &r.pattern != m),
                (Some("default"), Some(n), _) if n == "off" => c.autoswitch.default = None,
                (Some("default"), Some(n), _) => c.autoswitch.default = Some(profile_arg(n)? + 1),
                (None, _, _) | (Some("list"), _, _) => {
                    println!(
                        "Auto-Switch: {}",
                        if c.autoswitch.enabled { "an" } else { "aus" }
                    );
                    for r in &c.autoswitch.rules {
                        println!("  {:<30} -> Profil {}", r.pattern, r.profile);
                    }
                    if let Some(d) = c.autoswitch.default {
                        println!("  sonst                          -> Profil {d}");
                    }
                    return Ok(());
                }
                _ => {
                    return Err(
                        "autoswitch on|off|list|add MUSTER N|remove MUSTER|default N".into(),
                    )
                }
            }
            c.save(&p)?;
            return Ok(());
        }
        "export" => {
            let f = a.pos.get(1).ok_or("Zieldatei fehlt")?;
            Store::load_or_factory(&path)?.save(std::path::Path::new(f))?;
            return Ok(());
        }
        "import" => {
            let f = a.pos.get(1).ok_or("Datei fehlt")?;
            Store::load(std::path::Path::new(f))?.save(&path)?;
            return Ok(());
        }
        _ => {}
    }

    let mut kb = Vulcan2::new(HidTransport::open()?);
    let mut store = Store::load_or_factory(&path)?;
    match cmd {
        "info" => {
            let i = kb.info()?;
            let p = kb.active_profile()?;
            println!(
                "Firmware {}\nLayout   {:?}\nProfil   {} ({})",
                i.firmware_string(),
                i.layout,
                p + 1,
                store.profiles[p as usize].name
            );
        }
        "profile" => match a.pos.get(1) {
            Some(n) => kb.set_active_profile(profile_arg(n)?)?,
            None => println!("{}", kb.active_profile()? + 1),
        },
        "read" => {
            for s in slots(&a, &mut kb)? {
                kb.read_profile_into(&mut store.profiles[s as usize])?;
                println!("Profil {} gelesen", s + 1);
            }
            store.save(&path)?;
        }
        "write" => {
            for s in slots(&a, &mut kb)? {
                kb.write_profile(&store.profiles[s as usize])?;
                println!("Profil {} geschrieben", s + 1);
            }
        }
        "diff" => {
            for s in slots(&a, &mut kb)? {
                let mut dev = store.profiles[s as usize].clone();
                kb.read_profile_into(&mut dev)?;
                let d = readable_diff(&store.profiles[s as usize], &dev);
                println!(
                    "Profil {}: {}",
                    s + 1,
                    if d.is_empty() {
                        "gleich".to_string()
                    } else {
                        format!("anders: {}", d.join(", "))
                    }
                );
            }
        }
        "reset" => {
            let s = profile_arg(a.pos.get(1).ok_or("Profil fehlt")?)?;
            let p = &mut store.profiles[s as usize];
            p.reset_keys();
            for r in p.reports().into_iter().filter(|r| r[0] != 0x11) {
                kb.write_report(&r)?;
            }
            store.save(&path)?;
            println!("Tastenbelegung von Profil {} zurückgesetzt", s + 1);
        }
        "effect" => {
            let s = chosen(&a, &mut kb)?;
            let e = a
                .pos
                .get(1)
                .and_then(|n| Effect::parse(n))
                .ok_or("unbekannter Effekt")?;
            let p = &mut store.profiles[s as usize];
            p.lighting.effect = e;
            if let Some(v) = a.num("speed", SPEED_MAX)? {
                p.lighting.speed = v.max(1);
            }
            if let Some(v) = a.num("brightness", BRIGHTNESS_MAX)? {
                p.lighting.brightness = v;
            }
            if let Some(c) = a.opt("color") {
                let c = Rgb::parse_hex(c).ok_or("keine Farbe")?;
                p.lighting.colors = vec![c; LED_COUNT];
            }
            kb.write_lighting(&p.lighting)?;
            store.save(&path)?;
        }
        "key" => {
            let s = chosen(&a, &mut kb)?;
            let key = a.pos.get(1).ok_or("Taste fehlt")?.to_lowercase();
            let act = target(a.pos.get(2).ok_or("Ziel fehlt")?)?;
            let p = &mut store.profiles[s as usize];
            let rep = match a.opt("layer").unwrap_or("game") {
                "standard" | "game" => {
                    let t = if a.opt("layer") == Some("standard") {
                        &mut p.standard
                    } else {
                        &mut p.game
                    };
                    let usage = match act {
                        Action::Key(u) => u,
                        _ => 0,
                    };
                    t.set(&key, usage)?;
                    t.encode()
                }
                "fn" => {
                    let t = if p.mzone.kind.keys().contains(&key.as_str()) {
                        &mut p.mzone
                    } else {
                        &mut p.fn_table
                    };
                    t.set(&key, true, act)?;
                    t.encode()
                }
                "easyshift" => {
                    p.easy_shift.set(&key, false, act)?;
                    p.easy_shift.encode()
                }
                l => return Err(format!("unbekannte Ebene: {l}").into()),
            };
            kb.write_report(&rep)?;
            store.save(&path)?;
        }
        "macro" => {
            let s = chosen(&a, &mut kb)?;
            let key = a.pos.get(1).ok_or("Taste fehlt")?.to_lowercase();
            let text = a.pos.get(2).ok_or("Text fehlt")?;
            let delay = a
                .opt("delay")
                .map(|d| d.parse::<u32>())
                .transpose()?
                .unwrap_or(40);
            let layer = match a.opt("layer").unwrap_or("easyshift") {
                "easyshift" => MacroLayer::EasyShift,
                "game" => MacroLayer::Game,
                "fn" => MacroLayer::Fn,
                l => return Err(format!("unbekannte Ebene: {l}").into()),
            };
            let events = vulcan2_core::macros::type_text(text, delay)?;
            let repeat = a
                .opt("repeat")
                .map(|r| r.parse::<u16>())
                .transpose()?
                .unwrap_or(1);
            let p = &mut store.profiles[s as usize];
            let mut reps = p.set_macro(&key, layer, text, events)?;
            if let Some(m) = p.macro_for(&key, layer) {
                m.set_repeat(repeat);
                reps[0] = m.encode();
            }
            for r in reps {
                kb.write_report(&r)?;
            }
            store.save(&path)?;
        }
        "target" => {
            let s = chosen(&a, &mut kb)?;
            let key = a.pos.get(1).ok_or("Taste fehlt")?.to_lowercase();
            let t = a.pos.get(2).map(|s| s.as_str()).unwrap_or("");
            let layer = a.opt("layer").unwrap_or("fn");
            let p = vulcan2_core::daemon_cfg::DaemonConfig::path();
            let mut c = vulcan2_core::daemon_cfg::DaemonConfig::load(&p);
            c.set_target(s + 1, layer, &key, t);
            c.save(&p)?;
        }
        "caps" => {
            let s = chosen(&a, &mut kb)?;
            let act = match a.pos.get(1).map(|x| x.as_str()) {
                Some("easyshift") => Action::EasyShift,
                Some("capslock") => Action::Key(0x39),
                _ => return Err("caps easyshift oder caps capslock".into()),
            };
            let p = &mut store.profiles[s as usize];
            p.caps.set("caps", false, act)?;
            kb.write_report(&p.caps.encode())?;
            store.save(&path)?;
        }
        "light" => {
            let mut m = kb.misc()?;
            match a.pos.get(1).map(|x| x.as_str()) {
                Some("on") => m.set_lights(true),
                Some("off") => m.set_lights(false),
                _ => {
                    println!("{}", if m.lights_on() { "an" } else { "aus" });
                    return Ok(());
                }
            }
            kb.write_misc(&m)?;
        }
        "show" => kb.show(&parse_show(&a.pos[1..])?)?,
        "off" => kb.leave_direct()?,
        other => return Err(format!("unbekannter Befehl: {other}\n\n{USAGE}").into()),
    }
    Ok(())
}

fn main() -> ExitCode {
    // Wie andere Unix-Werkzeuge still beenden, wenn die Ausgabe abgeschnitten wird (z. B. `| head`)
    // SAFETY: wird vor allen Threads aufgerufen und setzt nur die Standardbehandlung wieder ein.
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn base_color_with_key_overrides() {
        let c = parse_show(&s(&["#000010", "w=#ff0000", "ä=00ff00"])).unwrap();
        assert_eq!(c[0x0f], Rgb::new(0xff, 0, 0));
        assert_eq!(c[0x44], Rgb::new(0, 0xff, 0));
        assert_eq!(c[0x02], Rgb::new(0, 0, 0x10));
    }

    #[test]
    fn rejects_unknown_key_and_bad_color() {
        assert!(parse_show(&s(&["#000000", "xyz=#ff0000"])).is_err());
        assert!(parse_show(&s(&["rot"])).is_err());
        assert!(parse_show(&[]).is_err());
    }

    #[test]
    fn targets() {
        assert_eq!(target("b"), Ok(Action::Key(0x05)));
        assert_eq!(target("F13"), Ok(Action::Key(0x68)));
        assert_eq!(target("f24"), Ok(Action::Key(0x73)));
        assert_eq!(target("off"), Ok(Action::Disabled));
        assert!(target("f25").is_err());
        assert_eq!(target("volume-up"), Ok(Action::Raw([0, 0, 0x07, 0x03])));
        assert_eq!(target("profile-2"), Ok(Action::Raw([0, 0, 0x05, 0x08])));
        assert_eq!(
            target("strg+shift+t"),
            Ok(Action::Hotkey(vulcan2_core::tables::Mods(0x03), 0x17))
        );
        assert!(target("hyper+t").is_err());
    }

    #[test]
    fn profile_numbers_are_one_based() {
        assert_eq!(profile_arg("1"), Ok(0));
        assert_eq!(profile_arg("5"), Ok(4));
        assert!(profile_arg("0").is_err() && profile_arg("6").is_err());
    }
}
