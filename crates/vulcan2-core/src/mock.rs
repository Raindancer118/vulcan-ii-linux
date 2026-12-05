//! Transport für Tests: zeichnet Aufrufe auf und spielt vorbereitete Antworten ab.

use crate::device::Transport;
use std::collections::HashMap;
use std::io;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Call {
    GetFeature(u8, usize),
    SetFeature(Vec<u8>),
    WriteLed(Vec<u8>),
}

#[derive(Debug, Default)]
pub struct MockTransport {
    pub calls: Vec<Call>,
    /// Antworten je Report-ID, werden der Reihe nach verbraucht
    pub feature_replies: HashMap<u8, Vec<Vec<u8>>>,
}

impl Transport for MockTransport {
    fn get_feature(&mut self, id: u8, len: usize) -> io::Result<Vec<u8>> {
        self.calls.push(Call::GetFeature(id, len));
        let q = self.feature_replies.get_mut(&id).filter(|q| !q.is_empty());
        match q {
            Some(q) => Ok(q.remove(0)),
            None => Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                format!("keine Antwort für 0x{id:02x}"),
            )),
        }
    }

    fn set_feature(&mut self, data: &[u8]) -> io::Result<()> {
        self.calls.push(Call::SetFeature(data.to_vec()));
        Ok(())
    }

    fn write_led(&mut self, frame: &[u8; 65]) -> io::Result<()> {
        self.calls.push(Call::WriteLed(frame.to_vec()));
        Ok(())
    }
}
