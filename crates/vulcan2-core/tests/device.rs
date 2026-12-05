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
    assert_eq!(kb.transport().calls.iter().filter(|c| matches!(c, Call::GetFeature(0x09, _))).count(), 1);
}

#[test]
fn waits_until_status_reports_ready() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(0x04, vec![vec![0x04, 0x02, 0x00], vec![0x04, 0x02, 0x00], vec![0x04, 0x01, 0x00]]);
    let mut kb = Vulcan2::new(m);
    kb.wait_ready().unwrap();
    assert_eq!(kb.transport().calls.len(), 3);
}

#[test]
fn gives_up_when_device_never_gets_ready() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(0x04, vec![vec![0x04, 0x02, 0x00]; 200]);
    let mut kb = Vulcan2::new(m);
    assert!(matches!(kb.wait_ready(), Err(Error::NotReady)));
}

#[test]
fn show_enables_direct_mode_once_then_streams_frames() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(0x09, vec![info_reply()]);
    m.feature_replies.insert(0x04, vec![vec![0x04, 0x01, 0x00]; 4]);
    let mut kb = Vulcan2::new(m);
    let colors = vec![Rgb::new(9, 8, 7); LED_COUNT];
    kb.show(&colors).unwrap();
    kb.show(&colors).unwrap();
    let calls = &kb.transport().calls;
    let enables: Vec<_> = calls.iter().filter(|c| matches!(c, Call::SetFeature(d) if d[0] == 0x0e)).collect();
    assert_eq!(enables.len(), 1);
    assert!(matches!(enables[0], Call::SetFeature(d) if d == &vec![0x0e, 0x05, 0x01, 0x00, 0x00]));
    assert_eq!(calls.iter().filter(|c| matches!(c, Call::WriteLed(_))).count(), 14);
    // Im Direct-Mode meldet Report 0x04 dauerhaft 0x02, daher keine Bereit-Abfrage beim Umschalten
    assert!(!calls.iter().any(|c| matches!(c, Call::GetFeature(0x04, _))));
}

#[test]
fn leaving_direct_mode_sends_off() {
    let mut m = MockTransport::default();
    m.feature_replies.insert(0x09, vec![info_reply()]);
    m.feature_replies.insert(0x04, vec![vec![0x04, 0x01, 0x00]; 4]);
    let mut kb = Vulcan2::new(m);
    kb.show(&vec![Rgb::BLACK; LED_COUNT]).unwrap();
    kb.leave_direct().unwrap();
    let last_set = kb.transport().calls.iter().rev().find(|c| matches!(c, Call::SetFeature(_)));
    assert_eq!(last_set, Some(&Call::SetFeature(vec![0x0e, 0x05, 0x00, 0x00, 0x00])));
}
