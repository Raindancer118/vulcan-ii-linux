//! Import aus Swarms Profildatei `RP_VULCAN_II_ISO.ini` (QSettings, je Schlüssel eine QList<QByteArray> mit fünf Reports).

use crate::profile::Store;
use crate::protocol::PROFILES;
use crate::report;

const KEYS: [&str; 6] = [
    "StandardKeySettings",
    "GameModKeyeSettings",
    "FNSettings",
    "MZoneSettings",
    "EasyShiftZoneSettings",
    "CapsLockSettings",
];

fn unescape(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c != '\\' {
            let mut buf = [0u8; 4];
            // QSettings schreibt Bytes >= 0x80 als \x, alles andere ist ASCII
            out.extend(c.encode_utf8(&mut buf).as_bytes());
            continue;
        }
        match it.next()? {
            '0' => out.push(0),
            'a' => out.push(7),
            'b' => out.push(8),
            't' => out.push(9),
            'n' => out.push(10),
            'v' => out.push(11),
            'f' => out.push(12),
            'r' => out.push(13),
            '"' => out.push(b'"'),
            '\\' => out.push(b'\\'),
            'x' => {
                let mut h = String::new();
                while h.len() < 2 && it.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                    h.push(it.next()?);
                }
                out.push(u8::from_str_radix(&h, 16).ok()?);
            }
            _ => return None,
        }
    }
    Some(out)
}

fn qlist(raw: &[u8]) -> Option<Vec<Vec<u8>>> {
    let be = |p: usize| {
        raw.get(p..p + 4)
            .map(|b| u32::from_be_bytes(b.try_into().unwrap()) as usize)
    };
    let n = be(0)?;
    let mut pos = 4;
    let mut items = Vec::with_capacity(n);
    for _ in 0..n {
        let ln = be(pos)?;
        items.push(raw.get(pos + 4..pos + 4 + ln)?.to_vec());
        pos += 4 + ln;
    }
    (pos == raw.len()).then_some(items)
}

/// Liest die Tastenbelegungen aller Profile. Licht und Makros speichert Swarm anders, die bleiben im Werkszustand.
pub fn import_ini(text: &str) -> Result<Store, String> {
    let mut store = Store::factory();
    let mut found = 0;
    for line in text.lines() {
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if !KEYS.contains(&k) {
            continue;
        }
        let v = v.trim_matches('"');
        let inner = v
            .strip_prefix("@ByteArray(")
            .and_then(|x| x.strip_suffix(')'))
            .ok_or(format!("{k}: kein ByteArray"))?;
        let raw = unescape(inner).ok_or(format!("{k}: Escapes kaputt"))?;
        let items = qlist(&raw).ok_or(format!("{k}: Liste kaputt"))?;
        for (i, r) in items.iter().enumerate().take(PROFILES as usize) {
            // Swarm speichert geänderte Einträge mit veralteter Prüfsumme und rechnet sie erst beim Senden neu
            let mut r = r.clone();
            if r.len() > 2 {
                report::seal(&mut r);
            }
            store.profiles[i]
                .apply_report(&r)
                .map_err(|e| format!("{k}, Profil {}: {e}", i + 1))?;
        }
        found += 1;
    }
    if found == 0 {
        return Err("keine Swarm-Profildaten gefunden (RP_VULCAN_II_ISO.ini?)".into());
    }
    Ok(store)
}
