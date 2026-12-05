use vulcan2_core::layout::{self, Layout};
use vulcan2_core::lighting::{direct_packets, mode_report, Effect, Rgb};
use vulcan2_core::protocol::{checksum, Info};

#[test]
fn parses_firmware_and_layout_from_report_09() {
    // Gelesen am 05.12.2026 von Toms Tastatur (captures/state-before-swarm.txt)
    let raw = [0x09, 0x09, 0x6d, 0x65, 0x65, 0x00, 0x01, 0x00, 0x01];
    let info = Info::parse(&raw).unwrap();
    assert_eq!(info.firmware, 109);
    assert_eq!(info.firmware_string(), "1.09");
    assert_eq!(info.layout, Layout::De);
}

#[test]
fn rejects_short_or_foreign_info_report() {
    assert!(Info::parse(&[0x09, 0x09]).is_none());
    assert!(Info::parse(&[0x0a, 0x09, 0x6d, 0, 0, 0, 1, 0, 1]).is_none());
}

#[test]
fn checksum_is_little_endian_byte_sum() {
    assert_eq!(checksum(&[0x11, 0x79, 0x01, 0xff, 0xff]), (0x11 + 0x79 + 0x01 + 0xff + 0xff) as u16);
}

#[test]
fn mode_report_has_header_effect_and_checksum() {
    let mut colors = vec![Rgb::BLACK; layout::LED_COUNT];
    colors[0x02] = Rgb::new(0xaa, 0xbb, 0xcc); // Esc
    let r = mode_report(Effect::Static, 6, 0x45, &colors);
    assert_eq!(r.len(), 377);
    assert_eq!(&r[..9], &[0x11, 0x79, 0x01, 0x00, 0x01, 0x06, 0x45, 0x00, 0x00]);
    // LED n liegt bei 9 + 3n als R, G, B
    assert_eq!(&r[9 + 6..9 + 9], &[0xaa, 0xbb, 0xcc]);
    let sum = checksum(&r[..375]);
    assert_eq!(r[375], sum as u8);
    assert_eq!(r[376], (sum >> 8) as u8);
}

#[test]
fn direct_packets_split_396_bytes_into_seven_frames() {
    let mut colors = vec![Rgb::BLACK; layout::LED_COUNT];
    colors[0] = Rgb::new(1, 2, 3);
    colors[20] = Rgb::new(4, 5, 6); // liegt bei Offset 60, also im zweiten Paket
    let p = direct_packets(&colors, false);
    assert_eq!(p.len(), 7);
    for (i, f) in p.iter().enumerate() {
        assert_eq!(f.len(), 65);
        assert_eq!(f[0], 0x00, "Report-ID des LED-Interfaces");
        assert_eq!(f[1], 0xa1);
        assert_eq!(f[2], i as u8 + 1);
    }
    // Länge 396 = 0x018c, Firmware < 1.16 schreibt sie little-endian
    assert_eq!(&p[0][3..5], &[0x8c, 0x01]);
    assert_eq!(&p[0][5..8], &[1, 2, 3]);
    assert_eq!(&p[1][5..8], &[4, 5, 6]);
    assert_eq!(&direct_packets(&colors, true)[0][3..5], &[0x01, 0x8c]);
}

#[test]
fn german_layout_names_map_to_led_ids() {
    let de = Layout::De;
    assert_eq!(de.led("esc"), Some(0x02));
    assert_eq!(de.led("z"), Some(0x25), "Z sitzt auf dem Platz des englischen Y");
    assert_eq!(de.led("y"), Some(0x0b));
    assert_eq!(de.led("ä"), Some(0x44));
    assert_eq!(de.led("<"), Some(0x06));
    assert_eq!(de.led("numenter"), Some(0x75));
    assert_eq!(de.led("gibtsnicht"), None);
    // Keine LED doppelt belegt
    let mut ids: Vec<u8> = de.keys().map(|(_, id)| id).collect();
    let n = ids.len();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), n);
    assert!(ids.iter().all(|&i| (i as usize) < layout::LED_COUNT));
}
