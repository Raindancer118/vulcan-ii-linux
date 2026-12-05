use std::process::ExitCode;
use vulcan2_core::device::{Error, Vulcan2};
use vulcan2_core::hid::HidTransport;
use vulcan2_core::layout::{Layout, LED_COUNT};
use vulcan2_core::lighting::Rgb;

const USAGE: &str = "\
vulcan2 – ROCCAT Vulcan II unter Linux

  vulcan2 info                     Firmware und Layout
  vulcan2 show FARBE [TASTE=FARBE…] Farben sofort zeigen (nichts wird gespeichert)
  vulcan2 off                      zurück zum gespeicherten Effekt

FARBE ist #rrggbb, TASTE ein Name wie esc, w, ä, f1, numenter.";

/// Baut die Farbliste für `show`, getrennt vom Gerät, damit es testbar bleibt.
fn parse_show(args: &[String], layout: Layout) -> Result<Vec<Rgb>, String> {
    let (base, rest) = args.split_first().ok_or("show braucht mindestens eine Farbe")?;
    let base = Rgb::parse_hex(base).ok_or_else(|| format!("keine Farbe: {base}"))?;
    let mut colors = vec![base; LED_COUNT];
    for a in rest {
        let (key, col) = a.split_once('=').ok_or_else(|| format!("erwartet TASTE=FARBE: {a}"))?;
        let id = layout.led(key).ok_or_else(|| format!("unbekannte Taste: {key}"))?;
        colors[id as usize] = Rgb::parse_hex(col).ok_or_else(|| format!("keine Farbe: {col}"))?;
    }
    Ok(colors)
}

fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let Some(cmd) = args.first() else {
        println!("{USAGE}");
        return Ok(());
    };
    if cmd == "help" || cmd == "--help" || cmd == "-h" {
        println!("{USAGE}");
        return Ok(());
    }
    let mut kb = Vulcan2::new(HidTransport::open()?);
    match cmd.as_str() {
        "info" => {
            let i = kb.info()?;
            println!("Firmware {}\nLayout   {:?}", i.firmware_string(), i.layout);
        }
        "show" => {
            let colors = parse_show(&args[1..], kb.info()?.layout)?;
            kb.show(&colors)?;
        }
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
            match e.downcast_ref::<Error>() {
                Some(e) => eprintln!("{e}"),
                None => eprintln!("{e}"),
            }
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
        let c = parse_show(&s(&["#000010", "w=#ff0000", "ä=00ff00"]), Layout::De).unwrap();
        assert_eq!(c[0x0f], Rgb::new(0xff, 0, 0));
        assert_eq!(c[0x44], Rgb::new(0, 0xff, 0));
        assert_eq!(c[0x02], Rgb::new(0, 0, 0x10));
    }

    #[test]
    fn rejects_unknown_key_and_bad_color() {
        assert!(parse_show(&s(&["#000000", "xyz=#ff0000"]), Layout::De).is_err());
        assert!(parse_show(&s(&["rot"]), Layout::De).is_err());
        assert!(parse_show(&[], Layout::De).is_err());
    }
}
