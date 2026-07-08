use thiserror::Error;

/// Errors that can occur in the GUI layer.
#[derive(Debug, Error)]
pub enum GuiError {
    #[error("application not initialized")]
    NotInitialized,

    #[error("application already running")]
    AlreadyRunning,

    #[error("application already shut down")]
    AlreadyShutdown,

    #[error("invalid state transition: {0}")]
    InvalidTransition(String),

    #[error("window not found: {0}")]
    WindowNotFound(String),

    #[error("wxdragon error: {0}")]
    Wxdragon(String),

    #[error("invalid operation: {0}")]
    InvalidOperation(String),
}

/// Convenience alias for `Result<T, GuiError>`.
pub type GuiResult<T> = Result<T, GuiError>;
