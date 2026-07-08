use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use serde_json::Value;
use tokio::sync::RwLock;

#[allow(unused_imports)]
use crate::rpc::{RpcError, RpcRequest, RpcResponse};

/// A handler processes a single RPC method group.
#[async_trait::async_trait]
pub trait Handler: Send + Sync {
    async fn handle(&self, method: &str, params: Value) -> Result<Value, RpcError>;
}

/// Two-layer routing: exact match first, then prefix match.
pub struct HandlerRegistry {
    exact: HashMap<String, Arc<dyn Handler>>,
    prefix: Vec<(String, Arc<dyn Handler>)>,
}

impl HandlerRegistry {
    /// Create an empty handler registry.
    pub fn new() -> Self {
        Self {
            exact: HashMap::new(),
            prefix: Vec::new(),
        }
    }

    /// Register a handler for an exact method name match.
    pub fn register_exact(&mut self, method: &str, handler: Arc<dyn Handler>) {
        self.exact.insert(method.to_string(), handler);
    }

    /// Register a handler for all methods starting with the given prefix.
    pub fn register_prefix(&mut self, prefix: &str, handler: Arc<dyn Handler>) {
        self.prefix.push((prefix.to_string(), handler));
    }

    fn route(&self, method: &str) -> Option<&Arc<dyn Handler>> {
        if let Some(h) = self.exact.get(method) {
            return Some(h);
        }
        for (prefix, handler) in &self.prefix {
            if method.starts_with(prefix.as_str()) {
                return Some(handler);
            }
        }
        None
    }

    /// Dispatch an incoming request to the appropriate handler.
    pub async fn dispatch(&self, request: RpcRequest) -> RpcResponse {
        let id = request.id.clone();
        let method = request.method.clone();

        match self.route(&method) {
            Some(handler) => match handler.handle(&method, request.params).await {
                Ok(result) => RpcResponse::success(id, result),
                Err(err) => RpcResponse::error(id, err),
            },
            None => RpcResponse::error(id, RpcError::method_not_found(&method)),
        }
    }
}

/// Placeholder handler for unimplemented command groups (terminal.*, browser.*, etc.)
pub struct PlaceholderHandler {
    pub group: String,
}

#[async_trait::async_trait]
impl Handler for PlaceholderHandler {
    async fn handle(&self, method: &str, _params: Value) -> Result<Value, RpcError> {
        Err(RpcError::not_implemented(&format!(
            "{} (planned for future change: {})",
            method, self.group
        )))
    }
}

/// Shared daemon state accessible to handlers.
pub struct DaemonState {
    pub started_at: chrono::DateTime<chrono::Utc>,
    pub active_connections: std::sync::atomic::AtomicU64,
    pub projects: RwLock<project::ProjectManager>,
    /// Active browser instances keyed by project name.
    pub browser_sessions: RwLock<HashMap<String, Arc<browser::BrowserProcess>>>,
    /// Active terminal sessions keyed by session ID.
    pub terminal_sessions: std::sync::Mutex<HashMap<String, std::sync::Mutex<terminal::TerminalSession>>>,
    /// Root directory for project data.
    pub orca_home: PathBuf,
}

impl DaemonState {
    /// Create daemon state with the given project manager.
    #[allow(dead_code)]
    pub fn new(projects: project::ProjectManager) -> Self {
        Self {
            projects: RwLock::new(projects),
            started_at: chrono::Utc::now(),
            active_connections: AtomicU64::new(0),
            browser_sessions: RwLock::new(HashMap::new()),
            terminal_sessions: std::sync::Mutex::new(HashMap::new()),
            orca_home: PathBuf::new(),
        }
    }

    /// Create daemon state with orca home path.
    pub fn with_home(projects: project::ProjectManager, orca_home: PathBuf) -> Self {
        Self {
            projects: RwLock::new(projects),
            started_at: chrono::Utc::now(),
            active_connections: AtomicU64::new(0),
            browser_sessions: RwLock::new(HashMap::new()),
            terminal_sessions: std::sync::Mutex::new(HashMap::new()),
            orca_home,
        }
    }

    /// Return seconds since the daemon started.
    pub fn uptime_secs(&self) -> u64 {
        let now = chrono::Utc::now();
        (now - self.started_at).num_seconds().max(0) as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rpc::RpcErrorCode;
    use serde_json::Value;

    /// A simple mock handler for testing routing.
    struct EchoHandler {
        name: String,
    }

    #[async_trait::async_trait]
    impl Handler for EchoHandler {
        async fn handle(&self, method: &str, _params: Value) -> Result<Value, RpcError> {
            Ok(serde_json::json!({"handler": self.name, "method": method}))
        }
    }

    // --- HandlerRegistry::new ---

    #[tokio::test]
    async fn handler_registry_new_is_empty() {
        let reg = HandlerRegistry::new();
        let req = RpcRequest {
            id: Value::from(1),
            method: "anything".into(),
            params: Value::Null,
        };
        let resp = reg.dispatch(req).await;
        assert!(resp.error.is_some(), "empty registry should return error");
        assert_eq!(
            resp.error.as_ref().unwrap().code,
            RpcErrorCode::MethodNotFound
        );
    }

    // --- register_exact ---

    #[tokio::test]
    async fn handler_register_exact_routes_correctly() {
        let mut reg = HandlerRegistry::new();
        reg.register_exact(
            "status",
            Arc::new(EchoHandler {
                name: "status_h".into(),
            }),
        );
        let req = RpcRequest {
            id: Value::from(1),
            method: "status".into(),
            params: Value::Null,
        };
        let resp = reg.dispatch(req).await;
        assert!(resp.result.is_some(), "exact match should succeed");
        let result = resp.result.unwrap();
        assert_eq!(result["handler"], "status_h");
    }

    // --- register_prefix ---

    #[tokio::test]
    async fn handler_register_prefix_routes_correctly() {
        let mut reg = HandlerRegistry::new();
        reg.register_prefix(
            "project.",
            Arc::new(EchoHandler {
                name: "project_h".into(),
            }),
        );
        let req = RpcRequest {
            id: Value::from(2),
            method: "project.create".into(),
            params: Value::Null,
        };
        let resp = reg.dispatch(req).await;
        assert!(resp.result.is_some(), "prefix match should succeed");
        let result = resp.result.unwrap();
        assert_eq!(result["handler"], "project_h");
    }

    // --- dispatch: exact takes priority over prefix ---

    #[tokio::test]
    async fn handler_dispatch_exact_over_prefix() {
        let mut reg = HandlerRegistry::new();
        reg.register_prefix(
            "x.",
            Arc::new(EchoHandler {
                name: "prefix_h".into(),
            }),
        );
        reg.register_exact(
            "x.special",
            Arc::new(EchoHandler {
                name: "exact_h".into(),
            }),
        );
        let req = RpcRequest {
            id: Value::from(3),
            method: "x.special".into(),
            params: Value::Null,
        };
        let resp = reg.dispatch(req).await;
        let result = resp.result.unwrap();
        assert_eq!(result["handler"], "exact_h", "exact should win over prefix");
    }

    // --- dispatch: method not found ---

    #[tokio::test]
    async fn handler_dispatch_method_not_found() {
        let reg = HandlerRegistry::new();
        let req = RpcRequest {
            id: Value::from(4),
            method: "nonexistent".into(),
            params: Value::Null,
        };
        let resp = reg.dispatch(req).await;
        assert!(resp.error.is_some());
        assert_eq!(
            resp.error.as_ref().unwrap().code,
            RpcErrorCode::MethodNotFound
        );
        assert!(resp.error.as_ref().unwrap().message.contains("nonexistent"));
    }

    // --- EDGE CASE: duplicate exact registration overwrites ---

    #[tokio::test]
    async fn handler_register_exact_duplicate_overwrites() {
        let mut reg = HandlerRegistry::new();
        reg.register_exact(
            "cmd",
            Arc::new(EchoHandler {
                name: "first".into(),
            }),
        );
        reg.register_exact(
            "cmd",
            Arc::new(EchoHandler {
                name: "second".into(),
            }),
        );
        let req = RpcRequest {
            id: Value::from(5),
            method: "cmd".into(),
            params: Value::Null,
        };
        let resp = reg.dispatch(req).await;
        let result = resp.result.unwrap();
        assert_eq!(
            result["handler"], "second",
            "duplicate exact registration should overwrite"
        );
    }

    // --- EDGE CASE: empty method string ---

    #[tokio::test]
    async fn handler_dispatch_empty_method() {
        let reg = HandlerRegistry::new();
        let req = RpcRequest {
            id: Value::from(6),
            method: "".into(),
            params: Value::Null,
        };
        let resp = reg.dispatch(req).await;
        assert!(resp.error.is_some(), "empty method should return error");
    }

    // --- PlaceholderHandler ---

    #[tokio::test]
    async fn placeholder_handler_returns_not_implemented() {
        let ph = PlaceholderHandler {
            group: "future_group".into(),
        };
        let result = ph.handle("some.method", Value::Null).await;
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.code, RpcErrorCode::NotImplemented);
        assert!(err.message.contains("future_group"));
    }

    // --- DaemonState::new ---

    #[test]
    fn daemon_state_new_initializes() {
        let pm = project::ProjectManager::new(
            std::env::temp_dir().join("test_daemon_new"),
        );
        let state = DaemonState::new(pm);
        assert_eq!(
            state.active_connections.load(std::sync::atomic::Ordering::Relaxed),
            0
        );
    }

    // --- DaemonState::uptime_secs ---

    #[test]
    fn daemon_state_uptime_secs_non_negative() {
        let pm = project::ProjectManager::new(
            std::env::temp_dir().join("test_daemon_uptime"),
        );
        let state = DaemonState::new(pm);
        // uptime should be >= 0 immediately after creation
        assert!(state.uptime_secs() < 5, "uptime should be near zero right after creation");
    }

    // --- DaemonState::active_connections ---

    #[test]
    fn daemon_state_active_connections_default_zero() {
        let pm = project::ProjectManager::new(
            std::env::temp_dir().join("test_daemon_active_conn"),
        );
        let state = DaemonState::new(pm);
        assert_eq!(
            state.active_connections.load(std::sync::atomic::Ordering::Relaxed),
            0,
            "active_connections should start at 0"
        );
    }

    #[test]
    fn daemon_state_active_connections_increment() {
        let pm = project::ProjectManager::new(
            std::env::temp_dir().join("test_daemon_active_conn_inc"),
        );
        let state = DaemonState::new(pm);
        state.active_connections.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(
            state.active_connections.load(std::sync::atomic::Ordering::Relaxed),
            1,
            "active_connections should be 1 after increment"
        );
        state.active_connections.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(
            state.active_connections.load(std::sync::atomic::Ordering::Relaxed),
            0,
            "active_connections should be 0 after decrement"
        );
    }
}
