//! Hochlevel-Zugriff auf die Tastatur, unabhängig vom Transport (hidraw oder Mock).

use crate::lighting::{direct_packets, mode_report, Effect, Rgb};
use crate::protocol::{report, Info};
use std::fmt;
use std::io;
use std::thread::sleep;
use std::time::Duration;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    NoDevice,
    /// Die Tastatur meldet nach 100 Abfragen nicht „bereit“.
    NotReady,
    BadReply(u8),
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
}

const READY_POLLS: usize = 100;
const READY_DELAY: Duration = Duration::from_millis(25);

pub struct Vulcan2<T> {
    transport: T,
    info: Option<Info>,
    direct: bool,
}

impl<T: Transport> Vulcan2<T> {
    pub fn new(transport: T) -> Self {
        Vulcan2 { transport, info: None, direct: false }
    }

    pub fn transport(&self) -> &T {
        &self.transport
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

    pub fn wait_ready(&mut self) -> Result<(), Error> {
        for i in 0..READY_POLLS {
            if i > 0 {
                sleep(READY_DELAY);
            }
            let r = self.transport.get_feature(report::STATUS, 3)?;
            if r.get(1) == Some(&1) {
                return Ok(());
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

    /// Schreibt den Effekt in das aktive Profil der Tastatur.
    pub fn set_effect(&mut self, effect: Effect, speed: u8, brightness: u8, colors: &[Rgb]) -> Result<(), Error> {
        self.wait_ready()?;
        self.transport.set_feature(&mode_report(effect, speed, brightness, colors))?;
        self.wait_ready()
    }

    /// Ohne Bereit-Abfrage: Im Direct-Mode meldet Report 0x04 dauerhaft 0x02.
    fn set_direct(&mut self, on: bool) -> Result<(), Error> {
        self.transport.set_feature(&[report::DIRECT, 0x05, on as u8, 0x00, 0x00])?;
        self.direct = on;
        Ok(())
    }
}
