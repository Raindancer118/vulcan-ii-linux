//! Startet die Oberfläche im Demo-Modus, sie schließt sich nach 1,5 s selbst. GLib-Criticals lassen den Test scheitern.

use std::process::Command;

#[test]
fn window_opens_and_closes_cleanly() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("kein Display, Smoke-Test übersprungen (in der CI läuft er unter xvfb)");
        return;
    }
    let tmp = std::env::temp_dir().join(format!("vulcan2-smoke-{}", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_vulcan2-gtk"))
        .arg("--smoke")
        .env("G_DEBUG", "fatal-criticals")
        .env("XDG_DATA_HOME", &tmp)
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&tmp);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}
