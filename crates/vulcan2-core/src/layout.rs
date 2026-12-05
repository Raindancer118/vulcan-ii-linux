//! Tastaturlayout laut Report 0x09 und Zugriff auf LED-Nummern über den Tastenkatalog.

use crate::keys;

/// LEDs 0x00..=0x79, nicht jede Nummer ist belegt.
pub const LED_COUNT: usize = 0x7a;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    Us,
    De,
    Uk,
    Fr,
    Jp,
    Other(u8),
}

impl Layout {
    pub fn from_code(c: u8) -> Layout {
        match c {
            0 => Layout::Us,
            1 => Layout::De,
            2 => Layout::Uk,
            3 => Layout::Fr,
            6 => Layout::Jp,
            x => Layout::Other(x),
        }
    }

    /// Tastenname zu LED-Nummer. Der Katalog beschreibt ISO/DE, für andere Layouts stimmen die Namen nur teilweise.
    pub fn led(self, name: &str) -> Option<u8> {
        keys::by_name(name)?.led
    }
}
