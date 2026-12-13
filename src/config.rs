//! Config load/save (RON). E5-T01.
//!
//! Morph is a single portable binary, so config lives next to the executable
//! as `config.ron`. A missing file is created with defaults; a malformed file
//! falls back to defaults rather than failing the app.

use std::path::{Path, PathBuf};

use crate::converter::targets::SliceConfig;

/// Mouse button that triggers the wheel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum TriggerButton {
    #[default]
    Middle,
    Left,
    Right,
}

/// User-adjustable settings.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Config {
    /// Hold duration (ms) before the wheel appears. PRD F1 default: 150.
    pub trigger_hold_ms: u64,
    /// Mouse button used for the gesture.
    pub trigger_button: TriggerButton,
    /// Target formats offered per source category.
    pub slices: SliceConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trigger_hold_ms: 150,
            trigger_button: TriggerButton::Middle,
            slices: SliceConfig::default(),
        }
    }
}

/// Path of the config file next to the executable.
pub fn config_path() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("config.ron")))
}

/// Loads config, falling back to defaults when missing or malformed. A missing
/// file is written with defaults so the user has something to edit.
pub fn load() -> Config {
    let Some(path) = config_path() else {
        return Config::default();
    };
    load_or_create(&path)
}

/// Loads `path`, creating it with defaults when absent.
pub fn load_or_create(path: &Path) -> Config {
    match std::fs::read_to_string(path) {
        Ok(text) => ron::from_str(&text).unwrap_or_else(|e| {
            eprintln!("config: invalid ({}), using defaults", e);
            Config::default()
        }),
        Err(_) => {
            let config = Config::default();
            if let Err(e) = write(path, &config) {
                eprintln!("config: cannot write defaults ({}), using in-memory", e);
            }
            config
        }
    }
}

/// Writes `config` to `path` (best effort).
pub fn write(path: &Path, config: &Config) -> std::io::Result<()> {
    let text = ron::ser::to_string_pretty(config, ron::ser::PrettyConfig::default())
        .unwrap_or_else(|_| ron::to_string(config).unwrap_or_default());
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_prd() {
        let c = Config::default();
        assert_eq!(c.trigger_hold_ms, 150);
        assert_eq!(c.trigger_button, TriggerButton::Middle);
        assert!(c.slices.image.contains(&"png".to_string()));
        assert!(c.slices.pdf.contains(&"txt".to_string()));
    }

    #[test]
    fn ron_roundtrip_preserves_fields() {
        let mut c = Config {
            trigger_hold_ms: 250,
            trigger_button: TriggerButton::Right,
            slices: SliceConfig::default(),
        };
        c.slices.audio = vec!["flac".to_string()];
        let text = ron::to_string(&c).expect("serialize");
        let back: Config = ron::from_str(&text).expect("deserialize");
        assert_eq!(back, c);
    }

    #[test]
    fn malformed_text_falls_back_to_default() {
        let c: Config = ron::from_str("this is not ron").unwrap_or_default();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn missing_file_is_created_with_defaults() {
        let dir = std::env::temp_dir().join("morph_config_create_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.ron");

        let loaded = load_or_create(&path);
        let created = std::fs::read_to_string(&path).expect("config file created");
        let _ = std::fs::remove_dir_all(&dir);

        assert_eq!(loaded, Config::default());
        assert!(created.contains("trigger_hold_ms"));
        assert!(created.contains("trigger_button"));
    }

    #[test]
    fn existing_file_is_read() {
        let dir = std::env::temp_dir().join("morph_config_read_test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("config.ron");
        let c = Config {
            trigger_hold_ms: 321,
            ..Config::default()
        };
        write(&path, &c).unwrap();

        let loaded = load_or_create(&path);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(loaded.trigger_hold_ms, 321);
    }
}
