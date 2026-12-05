//! Makros (Report 0x08, 1044 Byte), eins je Taste und Ebene.
//!
//! Aufbau: `[08, 14 04, profil, platz, ebene]`, Gruppenname (40 B), Makroname (32 B),
//! zwei Kopf-Wörter, dann Ereignisse. Ein Ereignis ist `[rest | 0x80 beim Loslassen, usage]`,
//! dazwischen Pausen `[00 01 ticks_lo ticks_hi]` mit 20-ms-Ticks. Die Restmillisekunden der Pause
//! stehen im folgenden Ereignis; ein Ereignis ohne Pause davor trägt Rest 1 (so schreibt es Swarm).

use crate::keys;
use crate::report::{self, ReportError};
use crate::tables::KeyTable;

pub const LEN: usize = 1044;
const GROUP: usize = 6;
const GROUP_LEN: usize = 40;
const NAME: usize = GROUP + GROUP_LEN;
const NAME_LEN: usize = 32;
const HEAD: usize = NAME + NAME_LEN;
const EVENTS: usize = HEAD + 4;
const TICK_MS: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroLayer {
    EasyShift = 1,
    Fn = 2,
    Game = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacroEvent {
    Press(u8),
    Release(u8),
    Delay(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Macro {
    pub profile: u8,
    /// Platz der Zieltaste (Matrixindex + 0x10)
    pub key_index: u8,
    pub layer: MacroLayer,
    pub group: String,
    pub name: String,
    /// Kopf-Wörter vor den Ereignissen, bei Swarm immer 1 und 1 (vermutlich Wiederholungen)
    pub head: [u16; 2],
    pub events: Vec<MacroEvent>,
}

fn text(b: &[u8]) -> String {
    b.iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as char)
        .collect()
}

impl Macro {
    /// Platz einer Taste im Makro-Report. Beobachtet an S (0x25) und D (0x2c): Matrixindex + 0x10.
    pub fn slot_of(name: &str) -> Option<u8> {
        KeyTable::index_of(name).map(|i| i as u8 + 0x10)
    }

    pub fn new(
        profile: u8,
        key: &str,
        layer: MacroLayer,
        name: &str,
        events: Vec<MacroEvent>,
    ) -> Option<Macro> {
        Some(Macro {
            profile,
            key_index: Self::slot_of(key)?,
            layer,
            group: "VULCAN2".into(),
            name: name
                .chars()
                .filter(|c| c.is_ascii() && !c.is_control())
                .take(NAME_LEN - 1)
                .collect(),
            head: [1, 1],
            events,
        })
    }

    /// Wiederholungen (zweites Kopf-Wort, Swarm: „REPEAT MACRO“)
    pub fn repeat(&self) -> u16 {
        self.head[1]
    }

    pub fn set_repeat(&mut self, n: u16) {
        self.head[1] = n.max(1);
    }

    pub fn decode(r: &[u8]) -> Result<Macro, ReportError> {
        report::check(r, 0x08, LEN)?;
        let layer = match r[5] {
            2 => MacroLayer::Fn,
            3 => MacroLayer::Game,
            _ => MacroLayer::EasyShift,
        };
        let head = [
            u16::from_le_bytes([r[HEAD], r[HEAD + 1]]),
            u16::from_le_bytes([r[HEAD + 2], r[HEAD + 3]]),
        ];
        let mut events = Vec::new();
        let mut i = EVENTS;
        let mut pending: Option<u32> = None;
        while i + 1 < LEN - 2 {
            let (a, b) = (r[i], r[i + 1]);
            if a == 0 && b == 0 {
                break;
            }
            // Pause: Einheit 1 = 20 ms, 2 = 50 ms, 3 = 100 ms
            if a == 0 && (1..=3).contains(&b) {
                let unit = [0, TICK_MS, 50, 100][b as usize];
                pending = Some(u16::from_le_bytes([r[i + 2], r[i + 3]]) as u32 * unit);
                i += 4;
                continue;
            }
            let rest = (a & 0x7f) as u32;
            if let Some(ms) = pending.take() {
                events.push(MacroEvent::Delay(ms + rest));
            }
            events.push(if a & 0x80 != 0 {
                MacroEvent::Release(b)
            } else {
                MacroEvent::Press(b)
            });
            i += 2;
        }
        Ok(Macro {
            profile: r[3],
            key_index: r[4],
            layer,
            group: text(&r[GROUP..GROUP + GROUP_LEN]),
            name: text(&r[NAME..NAME + NAME_LEN]),
            head,
            events,
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut r = report::new(0x08, LEN, self.profile);
        r[4] = self.key_index;
        r[5] = self.layer as u8;
        for (dst, src, max) in [
            (GROUP, &self.group, GROUP_LEN),
            (NAME, &self.name, NAME_LEN),
        ] {
            let b = src.as_bytes();
            let n = b.len().min(max - 1);
            r[dst..dst + n].copy_from_slice(&b[..n]);
        }
        r[HEAD..HEAD + 2].copy_from_slice(&self.head[0].to_le_bytes());
        r[HEAD + 2..HEAD + 4].copy_from_slice(&self.head[1].to_le_bytes());
        let mut i = EVENTS;
        let mut rest: u8 = 1;
        for e in &self.events {
            if i + 4 > LEN - 2 {
                break;
            }
            match *e {
                MacroEvent::Delay(ms) => {
                    let ticks = (ms / TICK_MS).min(u16::MAX as u32) as u16;
                    r[i] = 0;
                    r[i + 1] = 1;
                    r[i + 2..i + 4].copy_from_slice(&ticks.to_le_bytes());
                    rest = (ms % TICK_MS) as u8;
                    i += 4;
                }
                MacroEvent::Press(u) | MacroEvent::Release(u) => {
                    let up = matches!(e, MacroEvent::Release(_));
                    r[i] = rest | if up { 0x80 } else { 0 };
                    r[i + 1] = u;
                    rest = 1;
                    i += 2;
                }
            }
        }
        report::seal(&mut r);
        r
    }

    /// Wie viele Ereignisse in einen Report passen (je Taste 2 Byte, je Pause 4 Byte)
    pub fn fits(&self) -> bool {
        let n: usize = self
            .events
            .iter()
            .map(|e| {
                if matches!(e, MacroEvent::Delay(_)) {
                    4
                } else {
                    2
                }
            })
            .sum();
        EVENTS + n <= LEN - 2
    }
}

/// Tippt Text als Makro: je Zeichen Drücken/Loslassen, Großbuchstaben mit Umschalt.
pub fn type_text(text: &str, delay: u32) -> Result<Vec<MacroEvent>, String> {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_macro_types_with_shift() {
        let e = type_text("Ab", 40).unwrap();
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
        assert!(type_text("€", 40).is_err());
    }
}
