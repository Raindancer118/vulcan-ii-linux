//! Hochlevel-Zugriff auf die Tastatur, unabhängig vom Transport (hidraw oder Mock).

use crate::lighting::{direct_packets, Lighting, Rgb};
use crate::macros::{Macro, MacroLayer};
use crate::profile::Profile;
use crate::protocol::{report, select, Info, PROFILES};
use crate::tables::Action;
use std::fmt;
use std::io;
use std::thread::sleep;
use std::time::Duration;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    NoDevice,
    /// Die Tastatur bleibt beschäftigt (Status 0x03).
    NotReady,
    BadReply(u8),
    /// Die Tastatur hat den Report abgelehnt (Status 0x02 nach dem Schreiben).
    Rejected(u8),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) if e.kind() == io::ErrorKind::PermissionDenied => write!(
                f,
                "Kein Zugriff auf die Tastatur ({e}). Die udev-Regel aus packaging/70-vulcan2.rules installieren."
            ),
            Error::Io(e) => write!(f, "Geräte-Fehler: {e}"),
            Error::NoDevice => write!(f, "Keine ROCCAT Vulcan II gefunden (USB 1e7d:2f4e)."),
            Error::NotReady => write!(f, "Die Tastatur meldet sich nicht bereit."),
            Error::BadReply(id) => write!(f, "Unerwartete Antwort auf Report 0x{id:02x}."),
            Error::Rejected(id) => write!(f, "Die Tastatur hat Report 0x{id:02x} abgelehnt."),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

pub trait Transport {
    /// Liest Feature-Report `id` mit `len` Byte (inklusive Report-ID).
    fn get_feature(&mut self, id: u8, len: usize) -> io::Result<Vec<u8>>;
    fn set_feature(&mut self, data: &[u8]) -> io::Result<()>;
    /// Output-Report auf dem LED-Interface, Byte 0 ist die Report-ID 0.
    fn write_led(&mut self, frame: &[u8; 65]) -> io::Result<()>;
    /// Wartet höchstens `timeout_ms` auf einen Input-Report des Steuer-Interfaces
    fn read_input(&mut self, _timeout_ms: i32) -> io::Result<Option<Vec<u8>>> {
        Ok(None)
    }
}

const READY_POLLS: usize = 100;
const READY_DELAY: Duration = Duration::from_millis(25);
const READ_ATTEMPTS: usize = 4;
const STATUS_DONE: u8 = 0x01;
const POST_WRITE_DELAY: Duration = Duration::from_millis(150);
const STATUS_REJECTED: u8 = 0x02;
/// So oft muss 0x02 nach einem Schreiben stehen bleiben, bis es als Ablehnung gilt (Swarm wartet 150 ms)
const REJECT_POLLS: usize = 12;
const STATUS_BUSY: u8 = 0x03;

pub struct Vulcan2<T> {
    transport: T,
    info: Option<Info>,
    direct: bool,
}

impl<T: Transport> Vulcan2<T> {
    pub fn new(transport: T) -> Self {
        Vulcan2 {
            transport,
            info: None,
            direct: false,
        }
    }

    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// Nächste Meldung der Tastatur (Profil per Taste, PC-Funktion …), `None` nach Ablauf
    pub fn next_event(
        &mut self,
        timeout_ms: i32,
    ) -> Result<Option<crate::events::DeviceEvent>, Error> {
        Ok(self
            .transport
            .read_input(timeout_ms)?
            .and_then(|r| crate::events::parse(&r)))
    }

    pub fn info(&mut self) -> Result<Info, Error> {
        if let Some(i) = self.info {
            return Ok(i);
        }
        let raw = self.transport.get_feature(report::INFO, report::INFO_LEN)?;
        let info = Info::parse(&raw).ok_or(Error::BadReply(report::INFO))?;
        self.info = Some(info);
        Ok(info)
    }

    /// Wartet, bis die Tastatur nicht mehr beschäftigt ist, und liefert den Status:
    /// 0x01 erledigt, 0x02 letzte Anfrage abgelehnt (bleibt stehen, bis die nächste kommt), 0x03 beschäftigt.
    pub fn wait_ready(&mut self) -> Result<u8, Error> {
        for i in 0..READY_POLLS {
            if i > 0 {
                sleep(READY_DELAY);
            }
            let r = self.transport.get_feature(report::STATUS, 3)?;
            match r.get(1) {
                Some(&STATUS_BUSY) => continue,
                Some(&s) => return Ok(s),
                None => continue,
            }
        }
        Err(Error::NotReady)
    }

    /// Zeigt Farben sofort an, ohne etwas im Gerät zu speichern.
    pub fn show(&mut self, colors: &[Rgb]) -> Result<(), Error> {
        let be = self.info()?.big_endian_direct();
        if !self.direct {
            self.set_direct(true)?;
        }
        for f in direct_packets(colors, be) {
            self.transport.write_led(&f)?;
        }
        Ok(())
    }

    /// Gibt die Beleuchtung an den im Gerät gespeicherten Effekt zurück.
    pub fn leave_direct(&mut self) -> Result<(), Error> {
        self.set_direct(false)
    }

    /// Schreibt den Beleuchtungseffekt eines Profils in die Tastatur.
    pub fn write_lighting(&mut self, l: &Lighting) -> Result<(), Error> {
        self.write_report(&l.encode())
    }

    /// Schreibt einen fertigen Report (mit Prüfsumme) und wartet, bis die Tastatur ihn verarbeitet hat.
    pub fn write_report(&mut self, r: &[u8]) -> Result<(), Error> {
        self.leave_direct_if_active()?;
        self.wait_ready()?;
        self.transport.set_feature(r)?;
        // Direkt danach meldet die Tastatur oft noch das alte „fertig“; Swarm fragt erst nach 150 ms.
        sleep(POST_WRITE_DELAY);
        let mut stale = 0;
        for i in 0..READY_POLLS {
            if i > 0 {
                sleep(READY_DELAY);
            }
            match self.transport.get_feature(report::STATUS, 3)?.get(1) {
                Some(&STATUS_DONE) => return Ok(()),
                Some(&STATUS_REJECTED) => {
                    stale += 1;
                    if stale >= REJECT_POLLS {
                        return Err(Error::Rejected(r.first().copied().unwrap_or(0)));
                    }
                }
                _ => {}
            }
        }
        Err(Error::NotReady)
    }

    /// Wählt mit Report 0x04 aus, was als Nächstes gelesen wird, und liest es.
    /// Das Lesen scheitert gelegentlich mit EPIPE, obwohl die Tastatur bereit meldet; dann neu auswählen.
    pub fn read_selected(
        &mut self,
        profile: u8,
        code: u8,
        id: u8,
        len: usize,
    ) -> Result<Vec<u8>, Error> {
        self.leave_direct_if_active()?;
        let mut last = None;
        for attempt in 0..READ_ATTEMPTS {
            if attempt > 0 {
                sleep(READY_DELAY * 4);
            }
            self.wait_ready()?;
            self.transport
                .set_feature(&[report::STATUS, profile, code, 0x00])?;
            self.wait_ready()?;
            match self.transport.get_feature(id, len) {
                Ok(r) if r.len() == len => return Ok(r),
                Ok(_) => last = Some(Error::BadReply(id)),
                Err(e) => last = Some(Error::Io(e)),
            }
        }
        Err(last.unwrap_or(Error::BadReply(id)))
    }

    /// Liest alle Tabellen und das Licht eines Profils aus der Tastatur und setzt sie in `p` ein.
    /// Makros und Profilname bleiben wie in `p`.
    pub fn read_profile_into(&mut self, p: &mut Profile) -> Result<(), Error> {
        let slot = p.slot;
        for (code, id, len) in [
            (select::STANDARD_KEYS, 0x06, 134),
            (select::GAME_KEYS, 0x06, 134),
            (select::CAPS_LOCK, 0x07, 11),
            (select::FN, 0x0a, 189),
            (select::MZONE, 0x0b, 53),
            (select::EASY_SHIFT, 0x0c, 89),
            (select::LIGHTING, 0x11, crate::lighting::MODE_LEN),
        ] {
            let mut r = self.read_selected(slot, code, id, len)?;
            // Firmware 1.09 meldet beim Licht von Profil 1 das Profilbyte 01 (Swarm sieht dasselbe).
            if r.len() == len && crate::report::profile_of(&r) != slot {
                let at = crate::report::body_start(len) - 1;
                r[at] = slot;
                crate::report::seal(&mut r);
            }
            p.apply_report(&r).map_err(|_| Error::BadReply(id))?;
        }
        // Makros der Tasten, die laut Tabellen eins tragen
        let mut wanted = Vec::new();
        for (table, layer) in [
            (&p.easy_shift, MacroLayer::EasyShift),
            (&p.fn_table, MacroLayer::Fn),
        ] {
            let fn_half = layer == MacroLayer::Fn;
            for k in table.kind.keys() {
                if let Some(Action::Macro(_)) = table.get(k, fn_half) {
                    if let Some(slot) = Macro::slot_of(k) {
                        wanted.push((slot, layer));
                    }
                }
            }
        }
        for (slot, layer) in wanted {
            let r = self.read_macro(p.slot, slot, layer)?;
            p.apply_report(&r).map_err(|_| Error::BadReply(0x08))?;
        }
        Ok(())
    }

    /// Liest ein Makro: Auswahl `[04 profil platz ebene]`, dann Report 0x08
    pub fn read_macro(
        &mut self,
        profile: u8,
        slot: u8,
        layer: MacroLayer,
    ) -> Result<Vec<u8>, Error> {
        self.leave_direct_if_active()?;
        for attempt in 0..READ_ATTEMPTS {
            if attempt > 0 {
                sleep(READY_DELAY * 4);
            }
            self.wait_ready()?;
            self.transport
                .set_feature(&[report::STATUS, profile, slot, layer as u8])?;
            self.wait_ready()?;
            if let Ok(r) = self.transport.get_feature(0x08, crate::macros::LEN) {
                if r.len() == crate::macros::LEN {
                    return Ok(r);
                }
            }
        }
        Err(Error::BadReply(0x08))
    }

    /// Schreibt alle Reports eines Profils in die Tastatur.
    pub fn write_profile(&mut self, p: &Profile) -> Result<(), Error> {
        for r in p.reports() {
            self.write_report(&r)?;
        }
        Ok(())
    }

    pub fn misc(&mut self) -> Result<crate::misc::MiscSettings, Error> {
        let r = self
            .transport
            .get_feature(crate::misc::ID, crate::misc::LEN)?;
        crate::misc::MiscSettings::decode(&r).ok_or(Error::BadReply(crate::misc::ID))
    }

    pub fn write_misc(&mut self, m: &crate::misc::MiscSettings) -> Result<(), Error> {
        self.write_report(&m.encode())
    }

    pub fn active_profile(&mut self) -> Result<u8, Error> {
        let r = self.transport.get_feature(report::PROFILE, 4)?;
        r.get(2)
            .copied()
            .filter(|&p| p < PROFILES)
            .ok_or(Error::BadReply(report::PROFILE))
    }

    pub fn set_active_profile(&mut self, profile: u8) -> Result<(), Error> {
        if profile >= PROFILES {
            return Err(Error::BadReply(report::PROFILE));
        }
        self.write_report(&[report::PROFILE, 0x04, profile, PROFILES])
    }

    fn leave_direct_if_active(&mut self) -> Result<(), Error> {
        if self.direct {
            self.set_direct(false)?;
        }
        Ok(())
    }

    /// Ohne Bereit-Abfrage: Im Direct-Mode meldet Report 0x04 dauerhaft 0x02.
    fn set_direct(&mut self, on: bool) -> Result<(), Error> {
        self.transport
            .set_feature(&[report::DIRECT, 0x05, on as u8, 0x00, 0x00])?;
        self.direct = on;
        Ok(())
    }
}
