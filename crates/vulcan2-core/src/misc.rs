//! Report 0x0d (16 Byte, Swarm: „SMiscSetting“). Byte 6 = 1 schaltet die Beleuchtung aus.
//! Die übrigen Bytes fasst Swarm nicht an, sie werden unverändert zurückgeschrieben.

pub const ID: u8 = 0x0d;
pub const LEN: usize = 16;
const LIGHTS_OFF: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MiscSettings {
    pub raw: [u8; LEN],
}

impl MiscSettings {
    pub fn decode(r: &[u8]) -> Option<MiscSettings> {
        (r.len() == LEN && r[0] == ID).then(|| MiscSettings {
            raw: r.try_into().unwrap(),
        })
    }

    pub fn encode(&self) -> Vec<u8> {
        self.raw.to_vec()
    }

    pub fn lights_on(&self) -> bool {
        self.raw[LIGHTS_OFF] == 0
    }

    pub fn set_lights(&mut self, on: bool) {
        self.raw[LIGHTS_OFF] = (!on) as u8;
    }
}
