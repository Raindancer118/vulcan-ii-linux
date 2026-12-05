//! Einstellungen des Hintergrunddienstes `vulcan2d` (JSON neben dem Profilspeicher).
//!
//! - Ziele für „öffnen“-Funktionen (Programm, Datei, Ordner, Webseite) je Profil, Ebene und Taste
//! - Regeln für den automatischen Profilwechsel nach aktivem Fenster
//! - Benachrichtigungen bei Wechseln per Taste

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Target {
    /// 1–5
    pub profile: u8,
    /// "easyshift" oder "fn"
    pub layer: String,
    pub key: String,
    /// Programmaufruf, Pfad oder URL
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rule {
    /// Teil der Fensterklasse oder des Titels, ohne Groß-/Kleinschreibung
    #[serde(rename = "match")]
    pub pattern: String,
    /// 1–5
    pub profile: u8,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AutoSwitch {
    #[serde(default)]
    pub enabled: bool,
    /// Profil, wenn keine Regel passt (1–5); ohne Angabe bleibt das aktuelle
    #[serde(default)]
    pub default: Option<u8>,
    #[serde(default)]
    pub rules: Vec<Rule>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonConfig {
    #[serde(default)]
    pub targets: Vec<Target>,
    #[serde(default = "default_autoswitch")]
    pub autoswitch: AutoSwitch,
    #[serde(default = "yes")]
    pub notify: bool,
}

fn yes() -> bool {
    true
}

fn default_autoswitch() -> AutoSwitch {
    AutoSwitch {
        enabled: false,
        default: None,
        rules: Vec::new(),
    }
}

impl Default for DaemonConfig {
    fn default() -> Self {
        DaemonConfig {
            targets: Vec::new(),
            autoswitch: default_autoswitch(),
            notify: true,
        }
    }
}

impl DaemonConfig {
    pub fn path() -> PathBuf {
        crate::profile::data_dir().join("daemon.json")
    }

    pub fn load(path: &Path) -> DaemonConfig {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(d) = path.parent() {
            std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
        }
        std::fs::write(path, serde_json::to_string_pretty(self).unwrap()).map_err(|e| e.to_string())
    }

    pub fn set_target(&mut self, profile: u8, layer: &str, key: &str, target: &str) {
        self.targets
            .retain(|t| !(t.profile == profile && t.layer == layer && t.key == key));
        if !target.is_empty() {
            self.targets.push(Target {
                profile,
                layer: layer.into(),
                key: key.into(),
                target: target.into(),
            });
        }
    }

    pub fn target_for(&self, profile: u8, layer: &str, key: &str) -> Option<&str> {
        self.targets
            .iter()
            .find(|t| t.profile == profile && t.layer == layer && t.key == key)
            .map(|t| t.target.as_str())
    }

    /// Profil (1–5) für ein Fenster: erste passende Regel, sonst `default`
    pub fn profile_for_window(&self, class: &str, title: &str) -> Option<u8> {
        let (c, t) = (class.to_lowercase(), title.to_lowercase());
        self.autoswitch
            .rules
            .iter()
            .find(|r| {
                let p = r.pattern.to_lowercase();
                !p.is_empty() && (c.contains(&p) || t.contains(&p))
            })
            .map(|r| r.profile)
            .or(self.autoswitch.default)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_match_class_or_title_case_insensitive() {
        let mut c = DaemonConfig::default();
        c.autoswitch.rules.push(Rule {
            pattern: "steam_app_730".into(),
            profile: 2,
        });
        c.autoswitch.rules.push(Rule {
            pattern: "Blender".into(),
            profile: 4,
        });
        assert_eq!(
            c.profile_for_window("steam_app_730", "Counter-Strike 2"),
            Some(2)
        );
        assert_eq!(
            c.profile_for_window("org.x", "Projekt.blend - blender"),
            Some(4)
        );
        assert_eq!(c.profile_for_window("kitty", "zsh"), None);
        c.autoswitch.default = Some(1);
        assert_eq!(c.profile_for_window("kitty", "zsh"), Some(1));
    }

    #[test]
    fn targets_replace_and_roundtrip() {
        let mut c = DaemonConfig::default();
        c.set_target(3, "fn", "f9", "firefox");
        c.set_target(3, "fn", "f9", "chromium");
        assert_eq!(c.targets.len(), 1);
        assert_eq!(c.target_for(3, "fn", "f9"), Some("chromium"));
        let json = serde_json::to_string(&c).unwrap();
        assert_eq!(serde_json::from_str::<DaemonConfig>(&json).unwrap(), c);
        c.set_target(3, "fn", "f9", "");
        assert!(c.targets.is_empty());
        // fehlende Felder in älteren Dateien
        let old: DaemonConfig = serde_json::from_str("{}").unwrap();
        assert!(old.notify && !old.autoswitch.enabled);
    }
}
