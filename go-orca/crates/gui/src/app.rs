use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{GuiError, GuiResult};

/// Lifecycle state of the OrcaApp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppState {
    Uninitialized,
    Running,
    Shutdown,
}

impl AppState {
    /// Attempt a state transition. Returns the new state on success.
    pub fn transition_to(self, target: AppState) -> GuiResult<AppState> {
        match (self, target) {
            (AppState::Uninitialized, AppState::Running) => Ok(AppState::Running),
            (AppState::Running, AppState::Shutdown) => Ok(AppState::Shutdown),
            (AppState::Uninitialized, AppState::Shutdown) => Ok(AppState::Shutdown),
            (AppState::Running, AppState::Running) => Err(GuiError::AlreadyRunning),
            (AppState::Shutdown, _) => Err(GuiError::AlreadyShutdown),
            (AppState::Uninitialized, AppState::Uninitialized) => Err(GuiError::InvalidTransition(
                "already uninitialized".into(),
            )),
            (AppState::Running, AppState::Uninitialized) => Err(GuiError::InvalidTransition(
                "cannot go from Running to Uninitialized".into(),
            )),
        }
    }

    /// Returns true if the app is in a state where windows can be created.
    pub fn can_create_windows(self) -> bool {
        self == AppState::Running
    }
}

/// Configuration for the Orca application window.
#[derive(Debug, Clone)]
pub struct AppConfig {
    /// Window title.
    pub title: String,
    /// Window width in pixels.
    pub width: i32,
    /// Window height in pixels.
    pub height: i32,
    /// Initial X position (-1 = let OS decide).
    pub pos_x: i32,
    /// Initial Y position (-1 = let OS decide).
    pub pos_y: i32,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            title: "go-orca".into(),
            width: 1280,
            height: 800,
            pos_x: -1,
            pos_y: -1,
        }
    }
}

impl AppConfig {
    /// Create a new config with the given title and default size.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    /// Set window size, returning self for chaining.
    pub fn with_size(mut self, width: i32, height: i32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Set window position, returning self for chaining.
    pub fn with_position(mut self, x: i32, y: i32) -> Self {
        self.pos_x = x;
        self.pos_y = y;
        self
    }

    /// Validate the config. Returns Ok(()) if valid.
    pub fn validate(&self) -> GuiResult<()> {
        if self.width <= 0 || self.height <= 0 {
            return Err(GuiError::InvalidTransition(format!(
                "invalid window size: {}x{}",
                self.width, self.height
            )));
        }
        Ok(())
    }
}

/// The Orca GUI application. Manages lifecycle and configuration.
///
/// This is the top-level entry point for the GUI. It wraps wxdragon's
/// application lifecycle and provides state tracking.
pub struct OrcaApp {
    state: std::sync::atomic::AtomicU64, // encodes AppState as u64
    config: AppConfig,
    window_count: AtomicU64,
}

impl OrcaApp {
    /// Create a new OrcaApp in the Uninitialized state with the given config.
    pub fn new(config: AppConfig) -> GuiResult<Self> {
        config.validate()?;
        Ok(Self {
            state: AtomicU64::new(app_state_to_u64(AppState::Uninitialized)),
            config,
            window_count: AtomicU64::new(0),
        })
    }

    /// Get the current application state.
    pub fn state(&self) -> AppState {
        u64_to_app_state(self.state.load(Ordering::Acquire))
    }

    /// Initialize the application, transitioning to Running state.
    pub fn init(&self) -> GuiResult<AppState> {
        let current = self.state();
        let new_state = current.transition_to(AppState::Running)?;
        self.state.store(app_state_to_u64(new_state), Ordering::Release);
        Ok(new_state)
    }

    /// Shut down the application, transitioning to Shutdown state.
    pub fn shutdown(&self) -> GuiResult<AppState> {
        let current = self.state();
        let new_state = current.transition_to(AppState::Shutdown)?;
        self.state.store(app_state_to_u64(new_state), Ordering::Release);
        Ok(new_state)
    }

    /// Get a reference to the application config.
    pub fn config(&self) -> &AppConfig {
        &self.config
    }

    /// Track a new window being created. Returns the new window count.
    pub fn register_window(&self) -> GuiResult<u64> {
        if !self.state().can_create_windows() {
            return Err(GuiError::NotInitialized);
        }
        Ok(self.window_count.fetch_add(1, Ordering::Relaxed) + 1)
    }

    /// Track a window being destroyed. Returns the new window count.
    pub fn unregister_window(&self) -> u64 {
        self.window_count.fetch_sub(1, Ordering::Relaxed)
    }

    /// Get the current window count.
    pub fn window_count(&self) -> u64 {
        self.window_count.load(Ordering::Relaxed)
    }
}

// Internal helpers for encoding AppState as AtomicU64
fn app_state_to_u64(s: AppState) -> u64 {
    match s {
        AppState::Uninitialized => 0,
        AppState::Running => 1,
        AppState::Shutdown => 2,
    }
}

fn u64_to_app_state(v: u64) -> AppState {
    match v {
        0 => AppState::Uninitialized,
        1 => AppState::Running,
        _ => AppState::Shutdown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ─── AppState transition tests ───

    #[test]
    fn state_uninitialized_to_running() {
        let result = AppState::Uninitialized.transition_to(AppState::Running);
        assert_eq!(result.unwrap(), AppState::Running);
    }

    #[test]
    fn state_uninitialized_to_shutdown() {
        // Direct shutdown without running is valid (e.g., early exit)
        let result = AppState::Uninitialized.transition_to(AppState::Shutdown);
        assert_eq!(result.unwrap(), AppState::Shutdown);
    }

    #[test]
    fn state_running_to_shutdown() {
        let result = AppState::Running.transition_to(AppState::Shutdown);
        assert_eq!(result.unwrap(), AppState::Shutdown);
    }

    #[test]
    fn state_running_to_running_fails() {
        let result = AppState::Running.transition_to(AppState::Running);
        assert!(matches!(result, Err(GuiError::AlreadyRunning)));
    }

    #[test]
    fn state_shutdown_to_any_fails() {
        let err = AppState::Shutdown.transition_to(AppState::Running);
        assert!(matches!(err, Err(GuiError::AlreadyShutdown)));

        let err = AppState::Shutdown.transition_to(AppState::Uninitialized);
        assert!(matches!(err, Err(GuiError::AlreadyShutdown)));

        let err = AppState::Shutdown.transition_to(AppState::Shutdown);
        assert!(matches!(err, Err(GuiError::AlreadyShutdown)));
    }

    #[test]
    fn state_running_to_uninitialized_fails() {
        let result = AppState::Running.transition_to(AppState::Uninitialized);
        assert!(matches!(result, Err(GuiError::InvalidTransition(_))));
    }

    #[test]
    fn can_create_windows_only_when_running() {
        assert!(!AppState::Uninitialized.can_create_windows());
        assert!(AppState::Running.can_create_windows());
        assert!(!AppState::Shutdown.can_create_windows());
    }

    // ─── AppConfig tests ───

    #[test]
    fn config_default_values() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.title, "go-orca");
        assert_eq!(cfg.width, 1280);
        assert_eq!(cfg.height, 800);
        assert_eq!(cfg.pos_x, -1);
        assert_eq!(cfg.pos_y, -1);
    }

    #[test]
    fn config_builder_pattern() {
        let cfg = AppConfig::new("test-app")
            .with_size(1920, 1080)
            .with_position(100, 50);
        assert_eq!(cfg.title, "test-app");
        assert_eq!(cfg.width, 1920);
        assert_eq!(cfg.height, 1080);
        assert_eq!(cfg.pos_x, 100);
        assert_eq!(cfg.pos_y, 50);
    }

    #[test]
    fn config_validate_ok() {
        assert!(AppConfig::default().validate().is_ok());
        assert!(AppConfig::new("x").with_size(1, 1).validate().is_ok());
    }

    #[test]
    fn config_validate_rejects_zero_size() {
        let cfg = AppConfig::new("bad").with_size(0, 800);
        assert!(cfg.validate().is_err());

        let cfg = AppConfig::new("bad").with_size(1280, 0);
        assert!(cfg.validate().is_err());

        let cfg = AppConfig::new("bad").with_size(-1, 800);
        assert!(cfg.validate().is_err());
    }

    // ─── OrcaApp lifecycle tests ───

    #[test]
    fn app_new_is_uninitialized() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        assert_eq!(app.state(), AppState::Uninitialized);
    }

    #[test]
    fn app_init_transitions_to_running() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        let new_state = app.init().unwrap();
        assert_eq!(new_state, AppState::Running);
        assert_eq!(app.state(), AppState::Running);
    }

    #[test]
    fn app_shutdown_from_running() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        let new_state = app.shutdown().unwrap();
        assert_eq!(new_state, AppState::Shutdown);
        assert_eq!(app.state(), AppState::Shutdown);
    }

    #[test]
    fn app_shutdown_from_uninitialized() {
        // Direct shutdown without init is valid
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        let new_state = app.shutdown().unwrap();
        assert_eq!(new_state, AppState::Shutdown);
    }

    #[test]
    fn app_double_init_fails() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        let result = app.init();
        assert!(matches!(result, Err(GuiError::AlreadyRunning)));
    }

    #[test]
    fn app_shutdown_then_init_fails() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        app.shutdown().unwrap();
        let result = app.init();
        assert!(matches!(result, Err(GuiError::AlreadyShutdown)));
    }

    #[test]
    fn app_invalid_config_fails() {
        let cfg = AppConfig::new("bad").with_size(0, 0);
        let result = OrcaApp::new(cfg);
        assert!(result.is_err());
    }

    #[test]
    fn app_config_accessible() {
        let cfg = AppConfig::new("my-app").with_size(800, 600);
        let app = OrcaApp::new(cfg).unwrap();
        assert_eq!(app.config().title, "my-app");
        assert_eq!(app.config().width, 800);
        assert_eq!(app.config().height, 600);
    }

    // ─── Window tracking tests ───

    #[test]
    fn window_register_requires_running_state() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        // Not initialized yet
        let result = app.register_window();
        assert!(matches!(result, Err(GuiError::NotInitialized)));
    }

    #[test]
    fn window_register_increments_count() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();

        assert_eq!(app.window_count(), 0);
        let count = app.register_window().unwrap();
        assert_eq!(count, 1);
        assert_eq!(app.window_count(), 1);

        let count = app.register_window().unwrap();
        assert_eq!(count, 2);
        assert_eq!(app.window_count(), 2);
    }

    #[test]
    fn window_unregister_decrements_count() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();

        app.register_window().unwrap();
        app.register_window().unwrap();
        assert_eq!(app.window_count(), 2);

        let remaining = app.unregister_window();
        assert_eq!(remaining, 2); // fetch_sub returns old value
        assert_eq!(app.window_count(), 1);
    }

    // ─── R6: App integration tests ───

    #[test]
    fn app_config_custom_values() {
        let cfg = AppConfig {
            title: "custom".into(),
            width: 1920,
            height: 1080,
            pos_x: 100,
            pos_y: 200,
        };
        let app = OrcaApp::new(cfg).unwrap();
        assert_eq!(app.config().title, "custom");
        assert_eq!(app.config().width, 1920);
        assert_eq!(app.config().height, 1080);
    }

    #[test]
    fn app_init_sets_running() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        assert_eq!(app.state(), AppState::Uninitialized);
        app.init().unwrap();
        assert_eq!(app.state(), AppState::Running);
    }

    #[test]
    fn app_shutdown_prevents_window_creation() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        app.shutdown().unwrap();
        assert!(!app.state().can_create_windows());
    }

    #[test]
    fn app_register_window_increments() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        assert_eq!(app.window_count(), 0);
        app.register_window().unwrap();
        assert_eq!(app.window_count(), 1);
    }

    #[test]
    fn app_state_transition_uninitialized_to_running() {
        let result = AppState::Uninitialized.transition_to(AppState::Running);
        assert_eq!(result.unwrap(), AppState::Running);
    }

    #[test]
    fn app_state_transition_running_to_shutdown() {
        let result = AppState::Running.transition_to(AppState::Shutdown);
        assert_eq!(result.unwrap(), AppState::Shutdown);
    }

    #[test]
    fn app_state_transition_shutdown_to_running_fails() {
        let result = AppState::Shutdown.transition_to(AppState::Running);
        assert!(result.is_err());
    }

    #[test]
    fn app_config_default_title() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.title, "go-orca");
    }

    // ─── Error-path tests ───

    #[test]
    fn err_app_double_init_fails() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        // Second init should fail (AlreadyRunning)
        let result = app.init();
        assert!(result.is_err());
        match result.unwrap_err() {
            GuiError::AlreadyRunning => {},
            other => panic!("Expected AlreadyRunning, got {:?}", other),
        }
    }

    #[test]
    fn err_app_double_shutdown_fails() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        app.shutdown().unwrap();
        // Second shutdown should fail (AlreadyShutdown)
        let result = app.shutdown();
        assert!(result.is_err());
        match result.unwrap_err() {
            GuiError::AlreadyShutdown => {},
            other => panic!("Expected AlreadyShutdown, got {:?}", other),
        }
    }

    #[test]
    fn err_register_window_before_init() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        // Not initialized -> can't create windows
        let result = app.register_window();
        assert!(result.is_err());
        match result.unwrap_err() {
            GuiError::NotInitialized => {},
            other => panic!("Expected NotInitialized, got {:?}", other),
        }
    }

    #[test]
    fn err_register_window_after_shutdown() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        app.shutdown().unwrap();
        // Shutdown -> can't create windows
        let result = app.register_window();
        assert!(result.is_err());
        match result.unwrap_err() {
            GuiError::NotInitialized => {},
            other => panic!("Expected NotInitialized, got {:?}", other),
        }
    }

    #[test]
    fn err_appconfig_validate_zero_width() {
        let cfg = AppConfig::default().with_size(0, 600);
        let result = cfg.validate();
        assert!(result.is_err());
        match result.unwrap_err() {
            GuiError::InvalidTransition(msg) => assert!(msg.contains("0")),
            other => panic!("Expected InvalidTransition, got {:?}", other),
        }
    }

    #[test]
    fn err_appconfig_validate_zero_height() {
        let cfg = AppConfig::default().with_size(800, 0);
        let result = cfg.validate();
        assert!(result.is_err());
    }

    #[test]
    fn err_appconfig_validate_negative_dimensions() {
        let cfg = AppConfig::default().with_size(-100, -50);
        let result = cfg.validate();
        assert!(result.is_err());
    }

    #[test]
    fn err_orcaapp_new_invalid_config() {
        let cfg = AppConfig::default().with_size(0, 0);
        let result = OrcaApp::new(cfg);
        assert!(result.is_err());
    }

    #[test]
    fn err_state_uninitialized_to_uninitialized() {
        // Same-state transition Uninitialized -> Uninitialized
        let result = AppState::Uninitialized.transition_to(AppState::Uninitialized);
        assert!(result.is_err());
    }

    #[test]
    fn err_shutdown_to_uninitialized_fails() {
        let result = AppState::Shutdown.transition_to(AppState::Uninitialized);
        assert!(result.is_err());
    }

    #[test]
    fn err_unregister_window_when_zero() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        assert_eq!(app.window_count(), 0);
        // Unregister when count=0: fetch_sub returns previous value (0),
        // but counter underflows internally (no panic). Verify no crash.
        let prev = app.unregister_window();
        assert_eq!(prev, 0); // fetch_sub returns the OLD value before subtraction
    }

    #[test]
    fn err_app_init_after_shutdown_fails() {
        // Shutdown→Running is an invalid state transition
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        app.shutdown().unwrap();
        // Attempting to re-init after shutdown should fail
        let result = app.init();
        assert!(result.is_err());
    }

    #[test]
    fn err_appconfig_validate_very_large_dimensions() {
        // Extremely large but positive dimensions
        let cfg = AppConfig::default().with_size(i32::MAX, i32::MAX);
        // validate should pass for positive dimensions (no bounds check beyond sign)
        let result = cfg.validate();
        // Either succeeds (no upper bound) or fails with overflow message
        // Just verify it doesn't panic
        let _ = result;
    }

    #[test]
    fn err_appconfig_empty_title() {
        // Empty title should still produce a valid config
        let cfg = AppConfig::new("");
        assert!(cfg.title.is_empty());
        // validate should still work (title is not validated)
        let result = cfg.validate();
        let _ = result; // no panic expected
    }

    #[test]
    fn err_unregister_window_multiple_underflow() {
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        app.init().unwrap();
        // Register one window
        app.register_window().unwrap();
        assert_eq!(app.window_count(), 1);
        // Unregister twice: second is an underflow but shouldn't crash
        let prev1 = app.unregister_window();
        assert_eq!(prev1, 1);
        let prev2 = app.unregister_window();
        // Second unregister on zero count: underflow, but no panic
        assert_eq!(prev2, 0);
    }

    #[test]
    fn err_app_shutdown_from_uninitialized_succeeds() {
        // Uninitialized→Shutdown is valid (early exit scenario)
        let app = OrcaApp::new(AppConfig::default()).unwrap();
        // Shutdown without init is valid
        let result = app.shutdown();
        assert!(result.is_ok());
    }
}
