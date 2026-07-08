//! CEF lifecycle management.
//!
//! In production (feature `cef_native`), wraps cef::App and manages
//! browser subprocess lifecycle. Without the feature, provides stubs
//! for compilation and testing.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CefLifecycleError {
    #[error("CEF already initialized")]
    AlreadyInitialized,
    #[error("CEF not initialized")]
    NotInitialized,
    #[error("CEF init failed: {0}")]
    InitFailed(String),
}

/// CEF lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CefState {
    Uninitialized,
    Initialized,
    Running,
    Shutdown,
}

/// Manages CEF browser lifecycle.
/// Stubs for now; real implementation when cef_native feature is enabled.
pub struct CefLifecycle {
    state: CefState,
}

impl CefLifecycle {
    pub fn new() -> Self {
        Self { state: CefState::Uninitialized }
    }

    pub fn state(&self) -> CefState {
        self.state
    }

    pub fn init(&mut self) -> Result<(), CefLifecycleError> {
        if self.state != CefState::Uninitialized && self.state != CefState::Shutdown {
            return Err(CefLifecycleError::AlreadyInitialized);
        }
        #[cfg(feature = "cef_native")]
        {
            // TODO: call cef::App initialization
        }
        self.state = CefState::Initialized;
        Ok(())
    }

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
}
