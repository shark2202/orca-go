use thiserror::Error;

/// Errors for browser operations.
#[derive(Debug, Error)]
pub enum BrowserError {
    #[error("failed to launch browser: {0}")]
    LaunchFailed(String),

    #[error("browser not running")]
    NotRunning,

    #[error("CDP connection error: {0}")]
    CdpError(String),

    #[error("page not found: {0}")]
    PageNotFound(String),

    #[error("navigation error: {0}")]
    NavigationError(String),

    #[error("snapshot error: {0}")]
    SnapshotError(String),

    #[error("interaction error: {0}")]
    InteractionError(String),

    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}
