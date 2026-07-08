use serde_json::Value;

use crate::handler::Handler;
use crate::rpc::{RpcError, RpcErrorCode};

/// RPC handler for gui.* methods.
///
/// The GUI crate requires a native windowing runtime (wxdragon)
/// that cannot be driven via RPC in the same process. For now,
/// all gui.* methods return `NotImplemented`. This will be
/// replaced once the GUI event loop can be bridged.
pub struct GuiHandler;

impl GuiHandler {
    pub fn new() -> Self {
        Self
    }
}

#[async_trait::async_trait]
impl Handler for GuiHandler {
    async fn handle(&self, method: &str, _params: Value) -> Result<Value, RpcError> {
        Err(RpcError::new(
            RpcErrorCode::NotImplemented,
            &format!(
                "{} — GUI requires native windowing runtime; not available via RPC yet",
                method
            ),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handler::DaemonState;
    use project::ProjectManager;
    use std::path::PathBuf;
    use std::sync::Arc;

    fn make_state() -> Arc<DaemonState> {
        let pm = ProjectManager::new(PathBuf::from("/tmp/orca-test"));
        Arc::new(DaemonState::with_home(pm, PathBuf::from("/tmp/orca-test")))
    }

    #[tokio::test]
    async fn gui_handler_returns_not_implemented() {
        let handler = GuiHandler::new();
        let result = handler.handle("gui.init", Value::Null).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, RpcErrorCode::NotImplemented);
    }
}
