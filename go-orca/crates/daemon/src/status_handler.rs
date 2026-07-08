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
