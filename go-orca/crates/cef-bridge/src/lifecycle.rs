//! CEF lifecycle management.
//!
//! In production (feature `cef_native`), wraps cef::App and manages
//! browser subprocess lifecycle. Without the feature, provides stubs
//! for compilation and testing.

use thiserror::Error;

/// Errors that can occur during CEF lifecycle management.
#[derive(Debug, Error)]
pub enum CefLifecycleError {
    /// CEF has already been initialized.
    #[error("CEF already initialized")]
    AlreadyInitialized,
    /// CEF has not been initialized yet.
    #[error("CEF not initialized")]
    NotInitialized,
    /// CEF initialization failed.
    #[error("CEF init failed: {0}")]
    InitFailed(String),
}

/// CEF lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CefState {
    /// CEF has not been initialized.
    Uninitialized,
    /// CEF has been initialized but is not running.
    Initialized,
    /// CEF message loop is running.
    Running,
    /// CEF has been shut down.
    Shutdown,
}

/// Manages CEF browser lifecycle.
/// Stubs for now; real implementation when cef_native feature is enabled.
pub struct CefLifecycle {
    state: CefState,
}

impl CefLifecycle {
    /// Create a new CEF lifecycle in the `Uninitialized` state.
    pub fn new() -> Self {
        Self { state: CefState::Uninitialized }
    }

    /// Returns the current CEF lifecycle state.
    pub fn state(&self) -> CefState {
        self.state
    }

    /// Initialize CEF. Must be called before [`run`](CefLifecycle::run).
    ///
    /// # Errors
    /// Returns `AlreadyInitialized` if CEF is already initialized or running.
    pub fn init(&mut self) -> Result<(), CefLifecycleError> {
        if self.state != CefState::Uninitialized {
            return Err(CefLifecycleError::AlreadyInitialized);
        }
        #[cfg(feature = "cef_native")]
        {
            // TODO: call cef::App initialization
        }
        self.state = CefState::Initialized;
        Ok(())
    }

    /// Run the CEF message loop. Requires prior [`init`](CefLifecycle::init).
    ///
    /// # Errors
    /// Returns `NotInitialized` if CEF has not been initialized.
    pub fn run(&mut self) -> Result<(), CefLifecycleError> {
        if self.state != CefState::Initialized {
            return Err(CefLifecycleError::NotInitialized);
        }
        #[cfg(feature = "cef_native")]
        {
            // TODO: call cef message loop
        }
        self.state = CefState::Running;
        Ok(())
    }

    /// Shut down CEF. Can be called from `Initialized` or `Running` state.
    ///
    /// # Errors
    /// Returns `NotInitialized` if CEF has not been initialized.
    pub fn shutdown(&mut self) -> Result<(), CefLifecycleError> {
        if self.state == CefState::Uninitialized {
            return Err(CefLifecycleError::NotInitialized);
        }
        #[cfg(feature = "cef_native")]
        {
            // TODO: call cef shutdown
        }
        self.state = CefState::Shutdown;
        Ok(())
    }
}

impl Default for CefLifecycle {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cef_lifecycle_init_run_shutdown() {
        let mut lc = CefLifecycle::new();
        assert_eq!(lc.state(), CefState::Uninitialized);
        lc.init().unwrap();
        assert_eq!(lc.state(), CefState::Initialized);
        lc.run().unwrap();
        assert_eq!(lc.state(), CefState::Running);
        lc.shutdown().unwrap();
        assert_eq!(lc.state(), CefState::Shutdown);
    }

    #[test]
    fn cef_double_init_fails() {
        let mut lc = CefLifecycle::new();
        lc.init().unwrap();
        assert!(matches!(lc.init(), Err(CefLifecycleError::AlreadyInitialized)));
    }

    #[test]
    fn cef_run_without_init_fails() {
        let mut lc = CefLifecycle::new();
        assert!(matches!(lc.run(), Err(CefLifecycleError::NotInitialized)));
    }

    // ── Edge-case tests ──

    #[test]
    fn test_edge_cef_shutdown_without_init() {
        // Calling shutdown before init should fail gracefully
        let mut lc = CefLifecycle::new();
        assert!(matches!(lc.shutdown(), Err(CefLifecycleError::NotInitialized)));
    }

    #[test]
    fn test_edge_cef_run_after_shutdown() {
        // After init→shutdown, run should fail (not re-initialized)
        let mut lc = CefLifecycle::new();
        lc.init().unwrap();
        lc.shutdown().unwrap();
        assert!(matches!(lc.run(), Err(CefLifecycleError::NotInitialized)));
    }

    #[test]
    fn test_edge_cef_double_shutdown() {
        // Double shutdown after init — second is idempotent (state already Shutdown, not Uninitialized)
        let mut lc = CefLifecycle::new();
        lc.init().unwrap();
        lc.shutdown().unwrap();
        // Second shutdown succeeds (Shutdown != Uninitialized, so the guard passes)
        lc.shutdown().unwrap();
        assert_eq!(lc.state(), CefState::Shutdown);
    }

    #[test]
    fn test_edge_cef_init_shutdown_reinit_cycle() {
        // init → shutdown → re-init fails because state is Shutdown (not Uninitialized)
        let mut lc = CefLifecycle::new();
        lc.init().unwrap();
        lc.shutdown().unwrap();
        // Re-init should fail — lifecycle cannot be reused after shutdown
        assert!(matches!(lc.init(), Err(CefLifecycleError::AlreadyInitialized)));
    }
}
