use std::process::ExitCode;
use vulcan2_core::device::Vulcan2;
use vulcan2_core::hid::HidTransport;
use vulcan2_core::keys;
use vulcan2_core::layout::{Layout, LED_COUNT};
use vulcan2_core::lighting::{Effect, Rgb, BRIGHTNESS_MAX, SPEED_MAX};
use vulcan2_core::macros::{Macro, MacroEvent, MacroLayer};
use vulcan2_core::profile::{Profile, Store};
use vulcan2_core::protocol::PROFILES;
use vulcan2_core::swarm;
use vulcan2_core::tables::{Action, NEW_MACRO};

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
  macro TASTE \"TEXT\" [--layer easyshift|game|fn] [--delay MS]
  show FARBE [TASTE=FARBE…]     Farben sofort zeigen (nichts wird gespeichert)
  off                           zurück zum gespeicherten Effekt

Optionen: --profile N (Standard: aktives Profil). Effekte: aimo, colorwave, fullylit, snake,
heartbeat, breathe, fadefx, ripple, custom. ZIEL: Tastenname, f13–f24 oder off.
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
    match keys::by_name(&l) {
        Some(k) if k.usage != 0 => Ok(Action::Key(k.usage)),
        _ => Err(format!("unbekanntes Ziel: {s}")),
    }
}

/// Tippt Text als Makro: je Zeichen Drücken/Loslassen, Großbuchstaben mit Umschalt.
fn text_macro(text: &str, delay: u32) -> Result<Vec<MacroEvent>, String> {
    let mut ev = Vec::new();
    for c in text.chars() {
        let lower: String = c.to_lowercase().collect();
        let name = if c == ' ' { "space".to_string() } else { lower };
        let k = keys::by_name(&name)
            .filter(|k| k.usage != 0)
            .ok_or_else(|| format!("Zeichen nicht tippbar: {c}"))?;
        let shift = c.is_uppercase();
        if shift {
            ev.extend([MacroEvent::Press(0xe1), MacroEvent::Delay(delay)]);
        }
        ev.extend([
            MacroEvent::Press(k.usage),
            MacroEvent::Delay(delay),
            MacroEvent::Release(k.usage),
        ]);
        if shift {
            ev.extend([MacroEvent::Delay(delay), MacroEvent::Release(0xe1)]);
        }
        ev.push(MacroEvent::Delay(delay));
    }
    ev.pop();
    Ok(ev)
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
            let m = Macro::new(s, &key, layer, text, text_macro(text, delay)?)
                .ok_or("Taste nicht makrofähig")?;
            if !m.fits() {
                return Err("Makro zu lang".into());
            }
            let p = &mut store.profiles[s as usize];
            let table = match layer {
                MacroLayer::EasyShift => &mut p.easy_shift,
                MacroLayer::Fn => &mut p.fn_table,
                MacroLayer::Game => {
                    return Err("Makros im Game Mode sind noch nicht unterstützt".into())
                }
            };
            table.set(&key, layer == MacroLayer::Fn, NEW_MACRO)?;
            let rep = table.encode();
            kb.write_report(&m.encode())?;
            kb.write_report(&rep)?;
            p.apply_report(&m.encode())?;
            store.save(&path)?;
        }
        "show" => kb.show(&parse_show(&a.pos[1..])?)?,
        "off" => kb.leave_direct()?,
        other => return Err(format!("unbekannter Befehl: {other}\n\n{USAGE}").into()),
    }
    Ok(())
}

fn main() -> ExitCode {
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
    }

    #[test]
    fn text_macro_types_with_shift() {
        let e = text_macro("Ab", 40).unwrap();
        assert_eq!(
            e,
            vec![
                MacroEvent::Press(0xe1),
                MacroEvent::Delay(40),
                MacroEvent::Press(0x04),
                MacroEvent::Delay(40),
                MacroEvent::Release(0x04),
                MacroEvent::Delay(40),
                MacroEvent::Release(0xe1),
                MacroEvent::Delay(40),
                MacroEvent::Press(0x05),
                MacroEvent::Delay(40),
                MacroEvent::Release(0x05),
            ]
        );
        assert!(text_macro("€", 40).is_err());
    }

    #[test]
    fn profile_numbers_are_one_based() {
        assert_eq!(profile_arg("1"), Ok(0));
        assert_eq!(profile_arg("5"), Ok(4));
        assert!(profile_arg("0").is_err() && profile_arg("6").is_err());
    }
}
