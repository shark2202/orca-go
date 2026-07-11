use serde_json::Value;
use std::sync::Arc;

use crate::handler::{DaemonState, Handler};
use crate::rpc::{RpcError, RpcErrorCode};
use terminal::{PtySize, TerminalSession};

/// RPC handler for terminal.* methods.
///
/// TerminalSession is synchronous (portable-pty), so we use
/// `std::sync::Mutex` for the session map and perform operations
/// within short-lived locks.
pub struct TerminalHandler {
    state: Arc<DaemonState>,
}

impl TerminalHandler {
    pub fn new(state: Arc<DaemonState>) -> Self {
        Self { state }
    }
}

#[async_trait::async_trait]
impl Handler for TerminalHandler {
    async fn handle(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        match method {
            "terminal.create" => self.create(params),
            "terminal.write" => self.write(params),
            "terminal.read" => self.read(params),
            "terminal.resize" => self.resize(params),
            "terminal.dump" => self.dump(params),
            "terminal.kill" => self.kill(params),
            "terminal.alive" => self.alive(params),
            "terminal.list" => self.list(),
            _ => Err(RpcError::new(
                RpcErrorCode::MethodNotFound,
                format!("unknown method: {method}"),
            )),
        }
    }
}

impl TerminalHandler {
    /// terminal.create — spawn a new PTY session.
    /// Params: { "rows"?: u16, "cols"?: u16, "cmd"?: string, "args"?: [string] }
    fn create(&self, params: Value) -> Result<Value, RpcError> {
        let rows = params.get("rows").and_then(|v| v.as_u64()).unwrap_or(24) as u16;
        let cols = params.get("cols").and_then(|v| v.as_u64()).unwrap_or(80) as u16;
        let size = PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        };

        let session = if let Some(cmd) = params.get("cmd").and_then(|v| v.as_str()) {
            let args: Vec<&str> = params
                .get("args")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_str())
                        .collect()
                })
                .unwrap_or_default();
            TerminalSession::with_command(cmd, &args, size)
                .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?
        } else {
            TerminalSession::new(size)
                .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?
        };

        let session_id = format!("pty-{}", uuid::Uuid::new_v4().as_simple());
        let mut terminals = self.state.terminal_sessions.lock().unwrap();
        terminals.insert(session_id.clone(), std::sync::Mutex::new(session));

        Ok(serde_json::json!({
            "session_id": session_id,
            "rows": rows,
            "cols": cols
        }))
    }

    /// terminal.write — write data to the PTY stdin.
    /// Params: { "session_id": string, "data": string }
    fn write(&self, params: Value) -> Result<Value, RpcError> {
        let session_id = params
            .get("session_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'session_id'"))?;

        let data = params
            .get("data")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'data'"))?;

        let terminals = self.state.terminal_sessions.lock().unwrap();
        let session_mutex = terminals
            .get(session_id)
            .ok_or_else(|| RpcError::new(
                RpcErrorCode::InvalidParams,
                format!("session not found: {session_id}"),
            ))?;

        let mut session = session_mutex.lock().unwrap();
        session
            .write_str(data)
            .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?;

        Ok(serde_json::json!({ "status": "ok" }))
    }

    /// terminal.read — read and process output from the PTY, return content.
    /// Params: { "session_id": string }
    fn read(&self, params: Value) -> Result<Value, RpcError> {
        let session_id = params
            .get("session_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'session_id'"))?;

        let terminals = self.state.terminal_sessions.lock().unwrap();
        let session_mutex = terminals
            .get(session_id)
            .ok_or_else(|| RpcError::new(
                RpcErrorCode::InvalidParams,
                format!("session not found: {session_id}"),
            ))?;

        let mut session = session_mutex.lock().unwrap();
        let n = session
            .process_output()
            .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?;
        let content = session.grid().to_string_contents();

        Ok(serde_json::json!({ "bytes_read": n, "content": content }))
    }

    /// terminal.dump — return current grid content without reading new output.
    /// Params: { "session_id": string }
    fn dump(&self, params: Value) -> Result<Value, RpcError> {
        let session_id = params
            .get("session_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'session_id'"))?;

        let terminals = self.state.terminal_sessions.lock().unwrap();
        let session_mutex = terminals
            .get(session_id)
            .ok_or_else(|| RpcError::new(
                RpcErrorCode::InvalidParams,
                format!("session not found: {session_id}"),
            ))?;

        let session = session_mutex.lock().unwrap();
        let content = session.grid().to_string_contents();
        let (rows, cols) = session.grid().size();

        Ok(serde_json::json!({ "content": content, "rows": rows, "cols": cols }))
    }

    /// terminal.resize — resize the PTY and grid.
    /// Params: { "session_id": string, "rows": u16, "cols": u16 }
    fn resize(&self, params: Value) -> Result<Value, RpcError> {
        let session_id = params
            .get("session_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'session_id'"))?;

        let rows = params
            .get("rows")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'rows'"))? as u16;

        let cols = params
            .get("cols")
            .and_then(|v| v.as_u64())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'cols'"))? as u16;

        let size = PtySize {
            rows,
            cols,
            pixel_width: 0,
            pixel_height: 0,
        };

        let terminals = self.state.terminal_sessions.lock().unwrap();
        let session_mutex = terminals
            .get(session_id)
            .ok_or_else(|| RpcError::new(
                RpcErrorCode::InvalidParams,
                format!("session not found: {session_id}"),
            ))?;

        let mut session = session_mutex.lock().unwrap();
        session
            .resize(size)
            .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?;

        Ok(serde_json::json!({ "rows": rows, "cols": cols }))
    }

    /// terminal.kill — kill the PTY process and remove the session.
    /// Params: { "session_id": string }
    fn kill(&self, params: Value) -> Result<Value, RpcError> {
        let session_id = params
            .get("session_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'session_id'"))?
            .to_string();

        let mut terminals = self.state.terminal_sessions.lock().unwrap();

        // Kill the process first
        {
            let session_mutex = terminals
                .get(&session_id)
                .ok_or_else(|| RpcError::new(
                    RpcErrorCode::InvalidParams,
                    format!("session not found: {session_id}"),
                ))?;
            let mut session = session_mutex.lock().unwrap();
            session
                .kill()
                .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?;
        }

        // Then remove from map
        terminals.remove(&session_id);

        Ok(serde_json::json!({ "status": "killed" }))
    }

    /// terminal.alive — check if the PTY process is still alive.
    /// Params: { "session_id": string }
    fn alive(&self, params: Value) -> Result<Value, RpcError> {
        let session_id = params
            .get("session_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'session_id'"))?;

        let terminals = self.state.terminal_sessions.lock().unwrap();
        let session_mutex = terminals
            .get(session_id)
            .ok_or_else(|| RpcError::new(
                RpcErrorCode::InvalidParams,
                format!("session not found: {session_id}"),
            ))?;

        let mut session = session_mutex.lock().unwrap();
        let alive = session.is_alive();

        Ok(serde_json::json!({ "alive": alive }))
    }

    /// terminal.list — list all active terminal sessions.
    fn list(&self) -> Result<Value, RpcError> {
        let terminals = self.state.terminal_sessions.lock().unwrap();
        let ids: Vec<&String> = terminals.keys().collect();
        Ok(serde_json::json!({ "sessions": ids }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use project::ProjectManager;
    use std::path::PathBuf;

    fn make_state() -> Arc<DaemonState> {
        let pm = ProjectManager::new(PathBuf::from("/tmp/orca-test"));
        Arc::new(DaemonState::with_home(pm, PathBuf::from("/tmp/orca-test")))
    }

    #[tokio::test]
    async fn terminal_handler_routes_create() {
        let state = make_state();
        let handler = TerminalHandler::new(state);
        let result = handler.handle("terminal.create", serde_json::json!({"rows": 24, "cols": 80})).await;
        assert!(result.is_ok(), "create should succeed: {:?}", result.err());
        let v = result.unwrap();
        assert!(v.get("session_id").is_some());
    }

    #[tokio::test]
    async fn terminal_handler_unknown_method() {
        let state = make_state();
        let handler = TerminalHandler::new(state);
        let result = handler.handle("terminal.foobar", Value::Null).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, RpcErrorCode::MethodNotFound);
    }
}
