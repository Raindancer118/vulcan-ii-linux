//! Echter Zugriff über hidraw (hidapi). Die Tastatur hat vier HID-Interfaces, gebraucht werden 1 und 3.

use crate::device::{Error, Transport};
use crate::protocol::{CTRL_INTERFACE, LED_INTERFACE, PID, VID};
use hidapi::{HidApi, HidDevice};
use std::io;

pub struct HidTransport {
    ctrl: HidDevice,
    led: HidDevice,
}

fn io_err(e: hidapi::HidError) -> io::Error {
    let s = e.to_string();
    let kind = if s.contains("ermission") {
        io::ErrorKind::PermissionDenied
    } else {
        io::ErrorKind::Other
    };
    io::Error::new(kind, s)
}

impl HidTransport {
    pub fn open() -> Result<Self, Error> {
        let api = HidApi::new().map_err(io_err)?;
        let find = |iface: i32| {
            api.device_list()
                .find(|d| {
                    d.vendor_id() == VID && d.product_id() == PID && d.interface_number() == iface
                })
                .ok_or(Error::NoDevice)
                .and_then(|d| d.open_device(&api).map_err(|e| Error::Io(io_err(e))))
        };
        Ok(HidTransport {
            ctrl: find(CTRL_INTERFACE)?,
            led: find(LED_INTERFACE)?,
        })
    }
}

impl Transport for HidTransport {
    fn get_feature(&mut self, id: u8, len: usize) -> io::Result<Vec<u8>> {
        let mut buf = vec![0u8; len];
        buf[0] = id;
        let n = self.ctrl.get_feature_report(&mut buf).map_err(io_err)?;
        buf.truncate(n);
        Ok(buf)
    }

    fn set_feature(&mut self, data: &[u8]) -> io::Result<()> {
        self.ctrl.send_feature_report(data).map_err(io_err)
    }

    fn read_input(&mut self, timeout_ms: i32) -> io::Result<Option<Vec<u8>>> {
        let mut buf = [0u8; 64];
        let n = self
            .ctrl
            .read_timeout(&mut buf, timeout_ms)
            .map_err(io_err)?;
        Ok((n > 0).then(|| buf[..n].to_vec()))
    }

    fn write_led(&mut self, frame: &[u8; 65]) -> io::Result<()> {
        self.led.write(frame).map_err(io_err)?;
        Ok(())
    }
}
