//! Profile (0–4) mit allen Reports und lokaler Speicher.
//!
//! Die Tastatur gibt nur normale Belegung, M-Zone, Easy Shift und Licht zurück. Game Mode, FN,
//! Caps Lock und Makros kennt nur der Speicher, genau wie bei Swarm.

use crate::layout::LED_COUNT;
use crate::lighting::{Effect, Lighting, Rgb};
use crate::macros::{Macro, MacroEvent, MacroLayer};
use crate::protocol::PROFILES;
use crate::report;
use crate::tables::{KeyLayer, KeyTable, SpecialTable, NEW_MACRO};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

// Werkszustand der Sondertabellen (Profil 0, aus Swarms Profildatei)
const FACTORY_FN: &str = "0abd0000003a0c00003b0c00003c0c00003d0c00003e0c00003f0c0000400c0000410c0000420c0000430c0000440c0000450c0000460c0000470c0000480c0000560c0000570c0000520c0000500c0000510c00004f0c0000e30c0000e40c000004080000050800000608000007080000020b0000080b00001003000009030000420c0000430c0000440c0000450c0000460c0000470c0000480c00000e0800000f080000090800000c0800000a0800000d0800000b080000a208420d";
const FACTORY_MZONE: &str = "0b35000000490c00004a0c00004b0c00004c0c00004d0c00004e0c0000490c00004a0c00004b0c00004c0c00004d0c00004e0c5a04";
const FACTORY_EASY_SHIFT: &str = "0c590000001e0c00001f0c0000200c0000210c0000220c0000140c00001a0c0000080c0000150c0000170c0000040c0000160c0000070c0000090c00000a0c00001d0c00001b0c0000060c0000190c0000050c00002c0c1f03";
const FACTORY_CAPS: &str = "070b0000000b0a00002700";

/// `$XDG_DATA_HOME/vulcan2`, sonst `~/.local/share/vulcan2`
pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("vulcan2")
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

fn factory_special(h: &str, profile: u8) -> SpecialTable {
    let mut t = SpecialTable::decode(&unhex(h).unwrap()).expect("Werkstabelle");
    t.profile = profile;
    t
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub slot: u8,
    pub name: String,
    pub standard: KeyTable,
    pub game: KeyTable,
    pub fn_table: SpecialTable,
    pub mzone: SpecialTable,
    pub easy_shift: SpecialTable,
    pub caps: SpecialTable,
    pub lighting: Lighting,
    pub macros: Vec<Macro>,
}

impl Profile {
    pub fn factory(slot: u8) -> Profile {
        Profile {
            slot,
            name: format!("PROFIL {}", slot + 1),
            standard: KeyTable::default_for(slot, KeyLayer::Standard),
            game: KeyTable::default_for(slot, KeyLayer::Game),
            fn_table: factory_special(FACTORY_FN, slot),
            mzone: factory_special(FACTORY_MZONE, slot),
            easy_shift: factory_special(FACTORY_EASY_SHIFT, slot),
            caps: factory_special(FACTORY_CAPS, slot),
            lighting: Lighting::new(
                slot,
                Effect::Colorwave,
                6,
                0x45,
                vec![Rgb::BLACK; LED_COUNT],
            ),
            macros: Vec::new(),
        }
    }

    /// Alle Reports, die sich schreiben lassen, in Swarms Reihenfolge (Makros zuletzt).
    /// Die normale Ebene (0x06, Ebene 00) lehnt die Tastatur ab, sie ist nur lesbar.
    pub fn reports(&self) -> Vec<Vec<u8>> {
        let mut v = vec![
            self.game.encode(),
            self.fn_table.encode(),
            self.mzone.encode(),
            self.easy_shift.encode(),
            self.caps.encode(),
            self.lighting.encode(),
        ];
        v.extend(
            self.macros
                .iter()
                .filter(|m| self.macro_in_use(m))
                .map(|m| m.encode()),
        );
        v
    }

    /// Makro einer Taste und Ebene zum Bearbeiten (z. B. Wiederholungen)
    pub fn macro_for(&mut self, key: &str, layer: MacroLayer) -> Option<&mut Macro> {
        let slot = Macro::slot_of(key)?;
        self.macros
            .iter_mut()
            .find(|m| m.key_index == slot && m.layer == layer)
    }

    /// Verweist eine Taste der passenden Ebene noch auf dieses Makro?
    pub fn macro_in_use(&self, m: &Macro) -> bool {
        let (table, fn_half) = match m.layer {
            MacroLayer::EasyShift => (&self.easy_shift, false),
            MacroLayer::Fn => (&self.fn_table, true),
            MacroLayer::Game => return true,
        };
        table
            .kind
            .keys()
            .iter()
            .chain(self.mzone.kind.keys())
            .any(|k| {
                Macro::slot_of(k) == Some(m.key_index)
                    && matches!(
                        if self.mzone.kind.keys().contains(k) && fn_half {
                            self.mzone.get(k, true)
                        } else {
                            table.get(k, fn_half)
                        },
                        Some(crate::tables::Action::Macro(_))
                    )
            })
    }

    /// Setzt einen Report aus der Tastatur oder einer Datei ein. Falsches Profil oder unbekannte ID: Fehler.
    pub fn apply_report(&mut self, r: &[u8]) -> Result<(), String> {
        let e = |x: report::ReportError| x.to_string();
        if r.is_empty() {
            return Err("leerer Report".into());
        }
        match r[0] {
            0x06 => {
                let t = KeyTable::decode(r).map_err(e)?;
                match t.layer {
                    KeyLayer::Standard => self.standard = t,
                    KeyLayer::Game => self.game = t,
                }
            }
            0x07 => self.caps = SpecialTable::decode(r).map_err(e)?,
            0x0a => self.fn_table = SpecialTable::decode(r).map_err(e)?,
            0x0b => self.mzone = SpecialTable::decode(r).map_err(e)?,
            0x0c => self.easy_shift = SpecialTable::decode(r).map_err(e)?,
            0x11 => self.lighting = Lighting::decode(r).map_err(e)?,
            0x08 => {
                let m = Macro::decode(r).map_err(e)?;
                self.macros
                    .retain(|x| (x.key_index, x.layer) != (m.key_index, m.layer));
                self.macros.push(m);
            }
            id => return Err(format!("Report 0x{id:02x} gehört nicht zu einem Profil")),
        }
        if report::profile_of(r) != self.slot {
            return Err(format!(
                "Report für Profil {} statt {}",
                report::profile_of(r) + 1,
                self.slot + 1
            ));
        }
        Ok(())
    }

    /// Legt ein Makro auf eine Taste der Easy-Shift- oder FN-Ebene und liefert die zu schreibenden Reports.
    pub fn set_macro(
        &mut self,
        key: &str,
        layer: MacroLayer,
        name: &str,
        events: Vec<MacroEvent>,
    ) -> Result<Vec<Vec<u8>>, String> {
        let m = Macro::new(self.slot, key, layer, name, events)
            .ok_or_else(|| format!("{key} kann kein Makro tragen"))?;
        if !m.fits() {
            return Err("Makro zu lang".into());
        }
        let table = match layer {
            MacroLayer::EasyShift => &mut self.easy_shift,
            MacroLayer::Fn if self.mzone.kind.keys().contains(&key) => &mut self.mzone,
            MacroLayer::Fn => &mut self.fn_table,
            MacroLayer::Game => {
                return Err("Makros im Game Mode werden noch nicht unterstützt".into())
            }
        };
        table.set(key, layer == MacroLayer::Fn, NEW_MACRO)?;
        let reports = vec![m.encode(), table.encode()];
        self.macros
            .retain(|x| (x.key_index, x.layer) != (m.key_index, m.layer));
        self.macros.push(m);
        Ok(reports)
    }

    /// Alle Belegungen und Makros auf Werkszustand, Name und Licht bleiben.
    pub fn reset_keys(&mut self) {
        let f = Profile::factory(self.slot);
        self.standard = f.standard;
        self.game = f.game;
        self.fn_table = f.fn_table;
        self.mzone = f.mzone;
        self.easy_shift = f.easy_shift;
        self.caps = f.caps;
        self.macros.clear();
    }

    /// Profilnummer in allen Reports setzen, z. B. nach dem Kopieren auf einen anderen Platz
    pub fn move_to(&mut self, slot: u8) {
        self.slot = slot;
        self.standard.profile = slot;
        self.game.profile = slot;
        for t in [
            &mut self.fn_table,
            &mut self.mzone,
            &mut self.easy_shift,
            &mut self.caps,
        ] {
            t.profile = slot;
        }
        self.lighting.profile = slot;
        for m in &mut self.macros {
            m.profile = slot;
        }
    }
}

#[derive(Serialize, Deserialize)]
struct ProfileFile {
    name: String,
    reports: Vec<String>,
}

#[derive(Serialize, Deserialize)]
struct StoreFile {
    version: u32,
    profiles: Vec<ProfileFile>,
}

/// Alle fünf Profile, gespeichert als JSON mit den rohen Reports (verlustfrei).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Store {
    pub profiles: Vec<Profile>,
}

impl Store {
    pub fn factory() -> Store {
        Store {
            profiles: (0..PROFILES).map(Profile::factory).collect(),
        }
    }

    pub fn default_path() -> PathBuf {
        data_dir().join("profiles.json")
    }

    pub fn load(path: &Path) -> Result<Store, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let f: StoreFile =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut s = Store::factory();
        for (i, pf) in f.profiles.into_iter().enumerate().take(PROFILES as usize) {
            let p = &mut s.profiles[i];
            p.name = pf.name;
            for h in pf.reports {
                let r =
                    unhex(&h).ok_or_else(|| format!("kaputter Report in {}", path.display()))?;
                p.apply_report(&r)?;
            }
        }
        Ok(s)
    }

    /// Lädt den Speicher, ohne Datei gibt es den Werkszustand.
    pub fn load_or_factory(path: &Path) -> Result<Store, String> {
        if path.exists() {
            Store::load(path)
        } else {
            Ok(Store::factory())
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        let f = StoreFile {
            version: 1,
            profiles: self
                .profiles
                .iter()
                .map(|p| ProfileFile {
                    name: p.name.clone(),
                    reports: std::iter::once(p.standard.encode())
                        .chain(p.reports())
                        .map(|r| hex(&r))
                        .collect(),
                })
                .collect(),
        };
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&f).unwrap())
            .map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}
