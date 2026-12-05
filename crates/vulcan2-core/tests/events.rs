use vulcan2_core::events::{parse, DeviceEvent};
use vulcan2_core::lighting::Effect;

#[test]
fn parses_known_event_types() {
    assert_eq!(
        parse(&[3, 0, 0x01, 2, 0, 0, 0, 0]),
        Some(DeviceEvent::ProfileChanged(2))
    );
    assert_eq!(
        parse(&[3, 0, 0x11, 0, 0, 0, 0, 0]),
        Some(DeviceEvent::Lights(false))
    );
    assert_eq!(
        parse(&[3, 0, 0x11, 1, 0, 0, 0, 0]),
        Some(DeviceEvent::Lights(true))
    );
    assert_eq!(
        parse(&[3, 0, 0x0c, 0x20, 1, 0, 0, 0]),
        Some(DeviceEvent::Brightness {
            level: 0x20,
            up: true
        })
    );
    assert_eq!(
        parse(&[3, 0, 0xce, 0x0a, 0x0b, 0, 0, 0]),
        Some(DeviceEvent::EffectChanged {
            effect: Effect::Colorwave,
            color: 0x0b
        })
    );
    assert_eq!(
        parse(&[3, 0, 0xf1, 0x25, 0x15, 1, 0, 0]),
        Some(DeviceEvent::HostFunction {
            code: 0x25,
            key: 0x15,
            layer: 1
        })
    );
}

#[test]
fn ignores_other_reports_and_noise() {
    assert_eq!(parse(&[1, 0, 0, 0]), None, "Maus-Report");
    assert_eq!(parse(&[0x42, 0xe9, 0]), None, "Consumer-Report");
    assert_eq!(parse(&[3, 0]), None, "zu kurz");
    // f1 mit d6 = 1 verwirft Swarm (Loslassen)
    assert_eq!(parse(&[3, 0, 0xf1, 0x25, 0x15, 1, 1, 0]), None);
    assert!(matches!(
        parse(&[3, 0, 0x77, 1, 2, 3, 4, 5]),
        Some(DeviceEvent::Other(0x77))
    ));
}
