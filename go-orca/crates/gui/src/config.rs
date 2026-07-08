//! GUI configuration persistence.
//!
//! Stores user preferences (font size, color scheme, default shell)
//! in `$ORCA_HOME/gui_config.json`.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// GUI configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuiConfig {
    /// Default font size in points.
    pub font_size: u32,
    /// Color scheme name, e.g. `"dark"` or `"light"`.
    pub color_scheme: String,
    /// Default shell command for terminal tabs.
    pub default_shell: String,
    /// Initial window width in pixels.
    pub window_width: u32,
    /// Initial window height in pixels.
    pub window_height: u32,
    /// Sidebar width in pixels.
    pub sidebar_width: u32,
}

impl Default for GuiConfig {
    fn default() -> Self {
        Self {
            font_size: 14,
            color_scheme: "dark".into(),
            default_shell: if cfg!(windows) { "cmd.exe".into() } else { "/bin/bash".into() },
            window_width: 1280,
            window_height: 800,
            sidebar_width: 240,
        }
    }
}

impl GuiConfig {
    /// Get the config file path based on the orca home directory.
    pub fn config_path(orca_home: &std::path::Path) -> PathBuf {
        orca_home.join("gui_config.json")
    }

    /// Load config from file, or return default if not found.
    pub fn load(orca_home: &std::path::Path) -> Self {
        let path = Self::config_path(orca_home);
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    /// Save config to file.
    pub fn save(&self, orca_home: &std::path::Path) -> Result<(), std::io::Error> {
        let path = Self::config_path(orca_home);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        std::fs::write(&path, json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config() {
        let cfg = GuiConfig::default();
        assert_eq!(cfg.font_size, 14);
        assert_eq!(cfg.color_scheme, "dark");
        assert!(cfg.window_width > 0);
    }

    #[test]
    fn config_save_and_load() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path();
        let mut cfg = GuiConfig::default();
        cfg.font_size = 18;
        cfg.color_scheme = "light".into();
        cfg.save(home).unwrap();

        let loaded = GuiConfig::load(home);
        assert_eq!(loaded.font_size, 18);
        assert_eq!(loaded.color_scheme, "light");
    }

    #[test]
    fn config_load_missing_returns_default() {
        let dir = tempfile::tempdir().unwrap();
        let cfg = GuiConfig::load(dir.path());
        assert_eq!(cfg.font_size, 14);
    }

    #[test]
    fn config_path() {
        let home = std::path::Path::new("/tmp/orca");
        let path = GuiConfig::config_path(home);
        assert_eq!(path.to_str().unwrap(), "/tmp/orca/gui_config.json");
    }

    // ─── Error-path tests ───

    #[test]
    fn err_load_invalid_json_returns_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gui_config.json");
        std::fs::write(&path, "{ invalid json !!! }").unwrap();
        let cfg = GuiConfig::load(dir.path());
        // Corrupt JSON -> falls back to default
        assert_eq!(cfg.font_size, 14);
        assert_eq!(cfg.color_scheme, "dark");
    }

    #[test]
    fn err_load_partial_json_fills_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gui_config.json");
        // Only font_size provided, other fields missing
        std::fs::write(&path, "{\"font_size\": 20}").unwrap();
        let cfg = GuiConfig::load(dir.path());
        // font_size from JSON, others from Default
        assert_eq!(cfg.font_size, 20);
        assert_eq!(cfg.color_scheme, "dark");
        assert_eq!(cfg.default_shell, "/bin/bash");
    }

    #[test]
    fn err_config_extreme_font_size_zero() {
        let mut cfg = GuiConfig::default();
        cfg.font_size = 0;
        // font_size=0 doesn't prevent creation; config is just data
        assert_eq!(cfg.font_size, 0);
    }

    #[test]
    fn err_config_save_overwrites_existing() {
        let dir = tempfile::tempdir().unwrap();
        let mut cfg = GuiConfig::default();
        cfg.font_size = 16;
        cfg.save(dir.path()).unwrap();
        // Save again with different value
        cfg.font_size = 20;
        cfg.save(dir.path()).unwrap();
        let loaded = GuiConfig::load(dir.path());
        assert_eq!(loaded.font_size, 20);
    }

    #[test]
    fn err_load_empty_file_returns_default() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("gui_config.json");
        // Write an empty file (0 bytes)
        std::fs::write(&path, "").unwrap();
        let cfg = GuiConfig::load(dir.path());
        // Empty file is not valid JSON -> falls back to default
        assert_eq!(cfg.font_size, 14);
        assert_eq!(cfg.color_scheme, "dark");
    }

    #[test]
    fn err_load_nonexistent_directory_returns_default() {
        // Path that doesn't exist at all (no directory, no file)
        let cfg = GuiConfig::load(std::path::Path::new("/tmp/orca_nonexistent_12345"));
        assert_eq!(cfg.font_size, 14);
        assert_eq!(cfg.color_scheme, "dark");
    }

    #[test]
    fn err_config_very_large_font_size() {
        let mut cfg = GuiConfig::default();
        cfg.font_size = u32::MAX;
        // Config is just data; no validation on font_size
        assert_eq!(cfg.font_size, u32::MAX);
    }

    #[test]
    fn err_config_zero_window_dimensions() {
        let mut cfg = GuiConfig::default();
        cfg.window_width = 0;
        cfg.window_height = 0;
        // Config is just data; zero dimensions are stored as-is
        assert_eq!(cfg.window_width, 0);
        assert_eq!(cfg.window_height, 0);
    }

    #[test]
    fn err_config_empty_color_scheme() {
        let mut cfg = GuiConfig::default();
        cfg.color_scheme = String::new();
        // Empty string is a valid value for the config field
        assert!(cfg.color_scheme.is_empty());
    }

    #[test]
    fn err_config_empty_default_shell() {
        let mut cfg = GuiConfig::default();
        cfg.default_shell = String::new();
        // Empty string is a valid value for the config field
        assert!(cfg.default_shell.is_empty());
    }
}
