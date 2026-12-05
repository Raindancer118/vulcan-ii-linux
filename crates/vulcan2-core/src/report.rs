//! Rahmen langer Feature-Reports: `[id, länge (1 Byte, ab 256 Byte 2 Byte LE), …, prüfsumme LE16]`.

use crate::protocol::checksum;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportError {
    Length { id: u8, want: usize, got: usize },
    WrongId { want: u8, got: u8 },
    Checksum(u8),
}

impl std::fmt::Display for ReportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReportError::Length { id, want, got } => {
                write!(f, "Report 0x{id:02x}: {got} statt {want} Byte")
            }
            ReportError::WrongId { want, got } => {
                write!(f, "Report 0x{got:02x} statt 0x{want:02x}")
            }
            ReportError::Checksum(id) => write!(f, "Report 0x{id:02x}: Prüfsumme falsch"),
        }
    }
}

impl std::error::Error for ReportError {}

/// Leerer Report mit ID, Längenfeld und Profilbyte an der richtigen Stelle.
pub fn new(id: u8, len: usize, profile: u8) -> Vec<u8> {
    let mut r = vec![0u8; len];
    r[0] = id;
    if len > 255 {
        r[1..3].copy_from_slice(&(len as u16).to_le_bytes());
        r[3] = profile;
    } else {
        r[1] = len as u8;
        r[2] = profile;
    }
    r
}

/// Index des Profilbytes, ab dem die Nutzdaten folgen
pub fn body_start(len: usize) -> usize {
    if len > 255 {
        4
    } else {
        3
    }
}

pub fn seal(r: &mut [u8]) {
    let n = r.len();
    let s = checksum(&r[..n - 2]);
    r[n - 2..].copy_from_slice(&s.to_le_bytes());
}

pub fn check(r: &[u8], id: u8, len: usize) -> Result<(), ReportError> {
    if r.len() != len {
        return Err(ReportError::Length {
            id,
            want: len,
            got: r.len(),
        });
    }
    if r[0] != id {
        return Err(ReportError::WrongId {
            want: id,
            got: r[0],
        });
    }
    if checksum(&r[..len - 2]).to_le_bytes() != r[len - 2..] {
        return Err(ReportError::Checksum(id));
    }
    Ok(())
}

pub fn profile_of(r: &[u8]) -> u8 {
    r[body_start(r.len()) - 1]
}
