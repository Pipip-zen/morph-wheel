//! Config load/save (RON). E5-T01.
//!
//! Morph is a single portable binary, so config lives next to the executable
//! as `config.ron`. A missing or unreadable file falls back to defaults rather
//! than failing the app.

use std::path::PathBuf;

/// User-adjustable settings.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Config {
    /// Hold duration (ms) before the wheel appears. PRD F1 default: 150.
    pub trigger_hold_ms: u64,
    /// Show the converted folder after a successful conversion.
    pub reveal_output: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            trigger_hold_ms: 150,
            reveal_output: false,
        }
    }
}

/// Path of the config file next to the executable.
pub fn config_path() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("config.ron")))
}

/// Loads config, falling back to defaults when missing or malformed.
pub fn load() -> Config {
    let Some(path) = config_path() else {
        return Config::default();
    };
    match std::fs::read_to_string(&path) {
        Ok(text) => ron::from_str(&text).unwrap_or_default(),
        Err(_) => Config::default(),
    }
}

/// Writes `config` to the config file (best effort).
#[allow(dead_code)]
pub fn save(config: &Config) -> std::io::Result<()> {
    let Some(path) = config_path() else {
        return Ok(());
    };
    let text = ron::to_string(config).unwrap_or_default();
    std::fs::write(path, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_prd() {
        let c = Config::default();
        assert_eq!(c.trigger_hold_ms, 150);
        assert!(!c.reveal_output);
    }

    #[test]
    fn ron_roundtrip_preserves_fields() {
        let c = Config {
            trigger_hold_ms: 250,
            reveal_output: true,
        };
        let text = ron::to_string(&c).expect("serialize");
        let back: Config = ron::from_str(&text).expect("deserialize");
        assert_eq!(back.trigger_hold_ms, 250);
        assert!(back.reveal_output);
    }

    #[test]
    fn malformed_text_falls_back_to_default() {
        let c: Config = ron::from_str("this is not ron").unwrap_or_default();
        assert_eq!(c, Config::default());
    }
}
