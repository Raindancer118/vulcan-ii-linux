use vulcan2_core::device::{Error, Vulcan2};
use vulcan2_core::layout::{Layout, LED_COUNT};
use vulcan2_core::lighting::Rgb;
use vulcan2_core::mock::{Call, MockTransport};

fn info_reply() -> Vec<u8> {
    vec![0x09, 0x09, 0x6d, 0x65, 0x65, 0x00, 0x01, 0x00, 0x01]
}

#[test]
fn reads_info_once_and_caches_it() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(0x09, vec![info_reply()]);
    let mut kb = Vulcan2::new(m);
    let info = kb.info().unwrap();
    assert_eq!(info.layout, Layout::De);
    kb.info().unwrap();
    assert_eq!(
        kb.transport()
            .calls
            .iter()
            .filter(|c| matches!(c, Call::GetFeature(0x09, _)))
            .count(),
        1
    );
}

#[test]
fn waits_until_status_reports_ready() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(
        0x04,
        vec![
            vec![0x04, 0x03, 0x00],
            vec![0x04, 0x03, 0x00],
            vec![0x04, 0x01, 0x00],
        ],
    );
    let mut kb = Vulcan2::new(m);
    kb.wait_ready().unwrap();
    assert_eq!(kb.transport().calls.len(), 3);
}

#[test]
fn gives_up_when_device_never_gets_ready() {
    let mut m = MockTransport::default();
    m.feature_replies
        .insert(0x04, vec![vec![0x04, 0x03, 0x00]; 200]);
    let mut kb = Vulcan2::new(m);
    assert!(matches!(kb.wait_ready(), Err(Error::NotReady)));
}

#[test]
fn show_enables_direct_mode_once_then_streams_frames() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(0x09, vec![info_reply()]);
    m.feature_replies
        .insert(0x04, vec![vec![0x04, 0x01, 0x00]; 4]);
    let mut kb = Vulcan2::new(m);
    let colors = vec![Rgb::new(9, 8, 7); LED_COUNT];
    kb.show(&colors).unwrap();
    kb.show(&colors).unwrap();
    let calls = &kb.transport().calls;
    let enables: Vec<_> = calls
        .iter()
        .filter(|c| matches!(c, Call::SetFeature(d) if d[0] == 0x0e))
        .collect();
    assert_eq!(enables.len(), 1);
    assert!(matches!(enables[0], Call::SetFeature(d) if d == &vec![0x0e, 0x05, 0x01, 0x00, 0x00]));
    assert_eq!(
        calls
            .iter()
            .filter(|c| matches!(c, Call::WriteLed(_)))
            .count(),
        14
    );
    // Im Direct-Mode meldet Report 0x04 dauerhaft 0x02, daher keine Bereit-Abfrage beim Umschalten
    assert!(!calls.iter().any(|c| matches!(c, Call::GetFeature(0x04, _))));
}

#[test]
fn leaving_direct_mode_sends_off() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(0x09, vec![info_reply()]);
    m.feature_replies
        .insert(0x04, vec![vec![0x04, 0x01, 0x00]; 4]);
    let mut kb = Vulcan2::new(m);
    kb.show(&vec![Rgb::BLACK; LED_COUNT]).unwrap();
    kb.leave_direct().unwrap();
    let last_set = kb
        .transport()
        .calls
        .iter()
        .rev()
        .find(|c| matches!(c, Call::SetFeature(_)));
    assert_eq!(
        last_set,
        Some(&Call::SetFeature(vec![0x0e, 0x05, 0x00, 0x00, 0x00]))
    );
}

fn ready() -> Vec<u8> {
    vec![0x04, 0x01, 0x00, 0x00]
}

#[test]
fn write_report_waits_before_and_after() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(
        0x04,
        vec![
            vec![0x04, 0x03, 0, 0],
            ready(),
            vec![0x04, 0x03, 0, 0],
            ready(),
        ],
    );
    let mut kb = Vulcan2::new(m);
    kb.write_report(&[0x0c, 0x59, 0x02]).unwrap();
    let c = &kb.transport().calls;
    assert_eq!(c.len(), 5);
    assert_eq!(c[2], Call::SetFeature(vec![0x0c, 0x59, 0x02]));
}

#[test]
fn reading_a_table_selects_it_first() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(0x04, vec![ready(); 2]);
    let mut table = vec![0u8; 89];
    table[..3].copy_from_slice(&[0x0c, 0x59, 0x02]);
    m.feature_replies.insert(0x0c, vec![table.clone()]);
    let mut kb = Vulcan2::new(m);
    let r = kb.read_selected(2, 0xa5, 0x0c, 89).unwrap();
    assert_eq!(r, table);
    let c = &kb.transport().calls;
    assert_eq!(c[1], Call::SetFeature(vec![0x04, 0x02, 0xa5, 0x00]));
    assert_eq!(c.last(), Some(&Call::GetFeature(0x0c, 89)));
}

#[test]
fn active_profile_read_and_switch() {
    let mut m = MockTransport::default();
    m.feature_replies
        .insert(0x05, vec![vec![0x05, 0x04, 0x02, 0x05]]);
    m.feature_replies.insert(0x04, vec![ready(); 2]);
    let mut kb = Vulcan2::new(m);
    assert_eq!(kb.active_profile().unwrap(), 2);
    kb.set_active_profile(4).unwrap();
    assert!(kb
        .transport()
        .calls
        .contains(&Call::SetFeature(vec![0x05, 0x04, 0x04, 0x05])));
    assert!(kb.set_active_profile(5).is_err());
}

#[test]
fn failed_read_is_retried_with_a_fresh_selection() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(0x04, vec![ready(); 4]);
    // erste Antwort fehlt (EPIPE im Mock), zweite passt
    m.feature_replies.insert(0x0b, vec![]);
    let mut kb = Vulcan2::new(m);
    assert!(
        kb.read_selected(0, 0xa4, 0x0b, 53).is_err(),
        "ohne Antwort bleibt es ein Fehler"
    );
    let sets = kb
        .transport()
        .calls
        .iter()
        .filter(|c| matches!(c, Call::SetFeature(d) if d[0] == 0x04))
        .count();
    assert!(sets >= 2, "neu ausgewählt");
}

#[test]
fn status_02_does_not_block_but_rejects_a_write() {
    let mut m = MockTransport::default();
    // 02 vor dem Schreiben (Rest einer früheren Anfrage) stört nicht, 02 danach heißt abgelehnt
    let mut replies = vec![vec![0x04, 0x02, 0, 0]];
    replies.extend(vec![vec![0x04, 0x02, 0, 0]; 20]);
    m.feature_replies.insert(0x04, replies);
    let mut kb = Vulcan2::new(m);
    assert!(matches!(
        kb.write_report(&[0x0c, 0x59, 0x00]),
        Err(Error::Rejected(0x0c))
    ));
}

#[test]
fn stale_status_02_right_after_a_write_is_not_a_rejection() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(
        0x04,
        vec![
            vec![0x04, 0x02, 0, 0],
            vec![0x04, 0x02, 0, 0],
            vec![0x04, 0x03, 0, 0],
            vec![0x04, 0x01, 0, 0],
        ],
    );
    let mut kb = Vulcan2::new(m);
    kb.write_report(&[0x0c, 0x59, 0x00]).unwrap();
}

#[test]
fn misc_settings_light_switch_is_byte_6() {
    use vulcan2_core::misc::MiscSettings;
    let raw = [0x0d, 0x10, 0, 0, 0x05, 0x0f, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut m = MiscSettings::decode(&raw).unwrap();
    assert!(m.lights_on());
    m.set_lights(false);
    assert!(!m.lights_on());
    let e = m.encode();
    assert_eq!(e[6], 1);
    assert_eq!(&e[..6], &raw[..6], "übrige Bytes bleiben");
    assert!(MiscSettings::decode(&[0x0d, 0x10]).is_none());
}

#[test]
fn stale_done_right_after_a_write_is_not_trusted() {
    // Echte Folge nach einem Makro-Report: erst altes 01, dann 03 (Flash schreibt), dann 01
    let mut m = MockTransport::default();
    m.feature_replies.insert(
        0x04,
        vec![
            ready(),
            ready(),
            vec![0x04, 0x03, 0, 0],
            vec![0x04, 0x03, 0, 0],
            ready(),
        ],
    );
    let mut kb = Vulcan2::new(m);
    let t = std::time::Instant::now();
    kb.write_report(&[0x08, 0x14, 0x04]).unwrap();
    assert!(
        t.elapsed() >= std::time::Duration::from_millis(150),
        "wartet wie Swarm vor der ersten Abfrage"
    );
}
