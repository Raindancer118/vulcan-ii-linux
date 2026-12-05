//! Meldungen der Tastatur an den PC: Input-Report 3 auf Interface 1, `[03 b1 typ d3 d4 d5 d6 d7]`.
//!
//! Aufbau aus Swarms Gerätemodul. Swarm wertet damit Tastendrücke aus, die am PC etwas tun sollen
//! (Typ f1), und zeigt Profil-, Licht- und Effektwechsel an, die per FN-Taste passiert sind.

use crate::lighting::Effect;

pub const REPORT_ID: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceEvent {
    ProfileChanged(u8),
    Brightness {
        level: u8,
        up: bool,
    },
    Lights(bool),
    EffectChanged {
        effect: Effect,
        color: u8,
    },
    /// Funktion vom Typ 0x0b, die der PC ausführen soll
    HostFunction {
        code: u8,
        key: u8,
        layer: u8,
    },
    Other(u8),
}

pub fn parse(r: &[u8]) -> Option<DeviceEvent> {
    if r.len() < 8 || r[0] != REPORT_ID {
        return None;
    }
    let (typ, d3, d4, d5, d6) = (r[2], r[3], r[4], r[5], r[6]);
    Some(match typ {
        0x01 => DeviceEvent::ProfileChanged(d3),
        0x0c => DeviceEvent::Brightness {
            level: d3,
            up: d4 == 1,
        },
        0x11 => DeviceEvent::Lights(d3 == 1),
        0xce => DeviceEvent::EffectChanged {
            effect: Effect::from_code(d3),
            color: d4,
        },
        // d6 == 1 ignoriert Swarm, vermutlich das Loslassen
        0xf1 if d6 == 1 => return None,
        0xf1 => DeviceEvent::HostFunction {
            code: d3,
            key: d4,
            layer: d5,
        },
        other => DeviceEvent::Other(other),
    })
}
