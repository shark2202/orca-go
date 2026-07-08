use std::path::PathBuf;

/// Configuration for launching a browser instance.
#[derive(Debug, Clone)]
pub struct BrowserConfig {
    /// Run in headless mode (default: true).
    pub headless: bool,

    /// Path to Chrome/Chromium binary. None = auto-detect.
    pub chrome_path: Option<PathBuf>,

    /// User data directory for profile isolation.
    /// None = auto-generate per-project under $ORCA_HOME/browsers/<project>.
    pub user_data_dir: Option<PathBuf>,

    /// Additional Chrome command-line arguments.
    pub extra_args: Vec<String>,

    /// Window width for headful mode (default: 1280).
    pub window_width: u32,

    /// Window height for headful mode (default: 720).
    pub window_height: u32,
}

impl Default for BrowserConfig {
    fn default() -> Self {
        Self {
            headless: true,
            chrome_path: None,
            user_data_dir: None,
            extra_args: Vec::new(),
            window_width: 1280,
            window_height: 720,
        }
    }
}

impl BrowserConfig {
    /// Create a headless config.
    pub fn headless() -> Self {
        Self::default()
    }

    /// Create a headful config with default window size.
    pub fn headful() -> Self {
        Self {
            headless: false,
            ..Self::default()
        }
    }

    /// Set the Chrome binary path.
    pub fn with_chrome_path(mut self, path: PathBuf) -> Self {
        self.chrome_path = Some(path);
        self
    }

    /// Set the user data directory.
    pub fn with_user_data_dir(mut self, dir: PathBuf) -> Self {
        self.user_data_dir = Some(dir);
        self
    }

    /// Add extra Chrome arguments.
    pub fn with_extra_args(mut self, args: Vec<String>) -> Self {
        self.extra_args = args;
        self
    }

    /// Set window dimensions for headful mode.
    pub fn with_window_size(mut self, width: u32, height: u32) -> Self {
        self.window_width = width;
        self.window_height = height;
        self
    }

    /// Build the Chrome launch arguments from this config.
    pub fn launch_args(&self) -> Vec<String> {
        let mut args = Vec::new();

        // Anti-detection flags (from design doc)
        args.push("--disable-blink-features=AutomationControlled".to_string());
        args.push("--exclude-switches=enable-automation".to_string());

        if self.headless {
            args.push("--headless=new".to_string());
        }

        // Window size
        args.push(format!(
            "--window-size={},{}",
            self.window_width, self.window_height
        ));

        // Disable unnecessary features for automation
        args.push("--disable-gpu".to_string());
        args.push("--no-sandbox".to_string());
        args.push("--disable-dev-shm-usage".to_string());

        // User data dir
        if let Some(ref dir) = self.user_data_dir {
            args.push(format!("--user-data-dir={}", dir.display()));
        }

        // Extra args
        args.extend(self.extra_args.iter().cloned());

        args
    }

    /// Resolve the user data directory for a project.
    ///
    /// If `user_data_dir` is explicitly set, use that.
    /// Otherwise, auto-generate: `$ORCA_HOME/browsers/<project>`.
    pub fn resolve_user_data_dir(&self, orca_home: &std::path::Path, project: &str) -> std::path::PathBuf {
        self.user_data_dir
            .clone()
            .unwrap_or_else(|| orca_home.join("browsers").join(project))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_headless() {
        let config = BrowserConfig::default();
        assert!(config.headless);
        assert!(config.chrome_path.is_none());
        assert!(config.user_data_dir.is_none());
        assert!(config.extra_args.is_empty());
        assert_eq!(config.window_width, 1280);
        assert_eq!(config.window_height, 720);
    }

    #[test]
    fn headless_config() {
        let config = BrowserConfig::headless();
        assert!(config.headless);
    }

    #[test]
    fn headful_config() {
        let config = BrowserConfig::headful();
        assert!(!config.headless);
    }

    #[test]
    fn with_chrome_path() {
        let config = BrowserConfig::default().with_chrome_path(PathBuf::from("/usr/bin/chromium"));
        assert_eq!(config.chrome_path, Some(PathBuf::from("/usr/bin/chromium")));
    }

    #[test]
    fn with_user_data_dir() {
        let config = BrowserConfig::default().with_user_data_dir(PathBuf::from("/tmp/orca-browser"));
        assert_eq!(config.user_data_dir, Some(PathBuf::from("/tmp/orca-browser")));
    }

    #[test]
    fn with_window_size() {
        let config = BrowserConfig::default().with_window_size(1920, 1080);
        assert_eq!(config.window_width, 1920);
        assert_eq!(config.window_height, 1080);
    }

    #[test]
    fn launch_args_headless() {
        let config = BrowserConfig::headless();
        let args = config.launch_args();
        assert!(args.contains(&"--headless=new".to_string()));
        assert!(args.contains(&"--disable-blink-features=AutomationControlled".to_string()));
        assert!(args.contains(&"--exclude-switches=enable-automation".to_string()));
        assert!(args.contains(&"--window-size=1280,720".to_string()));
        assert!(args.contains(&"--disable-gpu".to_string()));
        assert!(args.contains(&"--no-sandbox".to_string()));
    }

    #[test]
    fn launch_args_headful() {
        let config = BrowserConfig::headful();
        let args = config.launch_args();
        assert!(!args.contains(&"--headless=new".to_string()));
        assert!(args.contains(&"--window-size=1280,720".to_string()));
    }

    #[test]
    fn launch_args_with_user_data_dir() {
        let config = BrowserConfig::default()
            .with_user_data_dir(PathBuf::from("/tmp/profile"));
        let args = config.launch_args();
        assert!(args.iter().any(|a| a.starts_with("--user-data-dir=")));
    }

    #[test]
    fn launch_args_with_extra_args() {
        let config = BrowserConfig::default()
            .with_extra_args(vec!["--disable-extensions".to_string()]);
        let args = config.launch_args();
        assert!(args.contains(&"--disable-extensions".to_string()));
    }
}
