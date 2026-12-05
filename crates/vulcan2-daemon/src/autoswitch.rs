//! Aktives Fenster beobachten (Hyprland, Ereignis-Socket 2) und das passende Profil wählen.

use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;

/// `activewindow>>class,title` → (class, title)
pub fn parse_active_window(line: &str) -> Option<(String, String)> {
    let rest = line.strip_prefix("activewindow>>")?;
    let (class, title) = rest.split_once(',').unwrap_or((rest, ""));
    Some((class.to_string(), title.to_string()))
}

fn socket_path() -> Option<PathBuf> {
    let sig = std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE")?;
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    let p = runtime.join("hypr").join(sig).join(".socket2.sock");
    p.exists().then_some(p)
}

pub fn available() -> bool {
    socket_path().is_some()
}

/// Ruft `on_window(class, title)` bei jedem Fensterwechsel auf. Kehrt zurück, wenn der Socket endet.
pub fn watch<F: FnMut(&str, &str)>(mut on_window: F) -> std::io::Result<()> {
    let p = socket_path().ok_or_else(|| std::io::Error::other("kein Hyprland-Socket"))?;
    let reader = BufReader::new(UnixStream::connect(p)?);
    for line in reader.lines() {
        if let Some((c, t)) = parse_active_window(&line?) {
            on_window(&c, &t);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hyprland_window_events() {
        assert_eq!(
            parse_active_window("activewindow>>firefox,Vulcan II, Swarm – Mozilla"),
            Some(("firefox".into(), "Vulcan II, Swarm – Mozilla".into()))
        );
        assert_eq!(
            parse_active_window("activewindow>>,"),
            Some((String::new(), String::new()))
        );
        assert_eq!(parse_active_window("workspace>>2"), None);
    }
}
