use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;

use crate::handler::{DaemonState, Handler};
use crate::rpc::RpcError;

/// RPC handler for status.* methods.
pub struct StatusHandler {
    state: Arc<DaemonState>,
}

impl StatusHandler {
    /// Create a status handler backed by the given daemon state.
    pub fn new(state: Arc<DaemonState>) -> Self {
        Self { state }
    }
}

#[async_trait]
impl Handler for StatusHandler {
    async fn handle(&self, method: &str, _params: Value) -> Result<Value, RpcError> {
        if method != "status" {
            return Err(RpcError::method_not_found(method));
        }

        let pid = std::process::id();
        let uptime = self.state.uptime_secs();
        let active = self
            .state
            .active_connections
            .load(std::sync::atomic::Ordering::Relaxed);

        Ok(serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "pid": pid,
            "uptime_secs": uptime,
            "active_connections": active,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handler::Handler;
    use std::sync::Arc;

    fn make_state() -> Arc<DaemonState> {
        let dir = std::env::temp_dir().join("test_status_handler");
        let pm = project::ProjectManager::new(dir);
        Arc::new(DaemonState::new(pm))
    }

    #[test]
    fn status_handler_new() {
        let state = make_state();
        let _handler = StatusHandler::new(state);
    }

    #[tokio::test]
    async fn status_handler_status_method() {
        let state = make_state();
        let handler = StatusHandler::new(state);
        let result = handler.handle("status", Value::Null).await;
        assert!(result.is_ok(), "status method should succeed");
        let val = result.unwrap();
        assert!(val.get("version").is_some(), "should contain version");
        assert!(val.get("pid").is_some(), "should contain pid");
        assert!(val.get("uptime_secs").is_some(), "should contain uptime_secs");
        assert!(val.get("active_connections").is_some(), "should contain active_connections");
    }

    #[tokio::test]
    async fn status_handler_unknown_method() {
        let state = make_state();
        let handler = StatusHandler::new(state);
        let result = handler.handle("status.unknown", Value::Null).await;
        assert!(result.is_err(), "unknown method should error");
        assert_eq!(result.unwrap_err().code, crate::rpc::RpcErrorCode::MethodNotFound);
    }
}
