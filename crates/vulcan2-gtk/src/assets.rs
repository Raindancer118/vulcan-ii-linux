//! Swarm-Grafiken, falls lokal vorhanden (tools/extract_assets.py). Sie gehören Turtle Beach und liegen nie im Repo.

use std::path::PathBuf;
use vulcan2_core::lighting::Effect;

pub fn dir() -> PathBuf {
    let base = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share")
        });
    base.join("vulcan2")
}

fn existing(p: PathBuf) -> Option<PathBuf> {
    p.exists().then_some(p)
}

pub fn effect_image(e: Effect) -> Option<PathBuf> {
    let name = match e {
        Effect::Aimo => "aimo",
        Effect::Colorwave => "colorwave",
        Effect::FullyLit => "fully lit",
        Effect::Snake => "snake",
        Effect::Heartbeat => "heartbeat",
        Effect::Breath => "breath",
        Effect::FadeFx => "fade fx",
        Effect::Ripple => "ripple",
        Effect::Custom => "custom",
        Effect::Other(_) => return None,
    };
    existing(dir().join(format!(
        "assets/Turtle_Beach_Swarm_II.exe/effects/resource/graphic/effects/{name}_grid.png"
    )))
}

/// Produktfoto aus Swarms Gerätedaten
pub fn device_photo() -> Option<PathBuf> {
    existing(dir().join("swarm/MetaData_VULCAN_II/Graphics/EU/BLK-VULCAN_II.png"))
}

pub fn available() -> bool {
    effect_image(Effect::Colorwave).is_some()
}
