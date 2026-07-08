//! JavaScript↔Rust bridge for CEF browser communication.
//!
//! Provides message passing between the embedded CEF browser
//! and the Rust application. Stubs for Round 1.

use thiserror::Error;

/// Errors that can occur during JS↔Rust bridge communication.
#[derive(Debug, Error)]
pub enum JsBridgeError {
    /// The bridge has not been connected yet.
    #[error("bridge not connected")]
    NotConnected,
    /// JavaScript execution within the CEF browser failed.
    #[error("JavaScript execution failed: {0}")]
    JsExecFailed(String),
}

/// A message from JS to Rust.
#[derive(Debug, Clone)]
pub struct JsMessage {
    /// The message name, e.g. `"click"` or `"keydown"`.
    pub name: String,
    /// JSON arguments accompanying the message.
    pub args: serde_json::Value,
}

/// A message from Rust to JS.
#[derive(Debug, Clone)]
pub struct RustMessage {
    /// The message name to dispatch in JS.
    pub name: String,
    /// JSON payload to send to JS.
    pub payload: serde_json::Value,
}

/// Manages JS↔Rust communication via CEF's V8 bindings.
/// Stub for now; real implementation when cef_native feature is enabled.
pub struct JsBridge {
    connected: bool,
    pending_js: Vec<JsMessage>,
}

impl JsBridge {
    /// Create a disconnected JsBridge with no pending messages.
    pub fn new() -> Self {
        Self {
            connected: false,
            pending_js: Vec::new(),
        }
    }

    /// Mark the bridge as connected, enabling message exchange.
    pub fn connect(&mut self) {
        self.connected = true;
    }

    /// Disconnect the bridge and clear any pending JS messages.
    pub fn disconnect(&mut self) {
        self.connected = false;
        self.pending_js.clear();
    }

    /// Returns `true` if the bridge is currently connected.
    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Send a message from Rust to JS (would call CEF ExecuteJavaScript).
    pub fn send_to_js(&self, _msg: RustMessage) -> Result<(), JsBridgeError> {
        if !self.connected {
            return Err(JsBridgeError::NotConnected);
        }
        #[cfg(feature = "cef_native")]
        {
            // TODO: call cef browser ExecuteJavaScript
        }
        Ok(())
    }

    /// Receive a message from JS (would be called from CEF V8 handler).
    pub fn receive_from_js(&mut self, msg: JsMessage) -> Result<(), JsBridgeError> {
        if !self.connected {
            return Err(JsBridgeError::NotConnected);
        }
        self.pending_js.push(msg);
        Ok(())
    }

    /// Drain pending JS messages.
    pub fn drain_pending(&mut self) -> Vec<JsMessage> {
        std::mem::take(&mut self.pending_js)
    }
}

impl Default for JsBridge {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn js_bridge_connect_disconnect() {
        let mut br = JsBridge::new();
        assert!(!br.is_connected());
        br.connect();
        assert!(br.is_connected());
        br.disconnect();
        assert!(!br.is_connected());
    }

    #[test]
    fn js_bridge_send_not_connected() {
        let br = JsBridge::new();
        let msg = RustMessage { name: "test".into(), payload: json!(null) };
        assert!(matches!(br.send_to_js(msg), Err(JsBridgeError::NotConnected)));
    }

    #[test]
    fn js_bridge_receive_and_drain() {
        let mut br = JsBridge::new();
        br.connect();
        let msg = JsMessage { name: "click".into(), args: json!({"x": 10}) };
        br.receive_from_js(msg).unwrap();
        let pending = br.drain_pending();
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].name, "click");
        // Drain clears
        assert!(br.drain_pending().is_empty());
    }

    // ── Edge-case tests ──

    #[test]
    fn test_edge_bridge_send_before_connect() {
        // send_to_js before connect should return NotConnected error
        let br = JsBridge::new();
        let msg = RustMessage { name: "click".into(), payload: json!({}) };
        assert!(matches!(br.send_to_js(msg), Err(JsBridgeError::NotConnected)));
    }

    #[test]
    fn test_edge_bridge_receive_before_connect() {
        // receive_from_js before connect should return NotConnected error
        let mut br = JsBridge::new();
        let msg = JsMessage { name: "event".into(), args: json!({}) };
        assert!(matches!(br.receive_from_js(msg), Err(JsBridgeError::NotConnected)));
    }

    #[test]
    fn test_edge_bridge_double_connect() {
        // Connecting twice should succeed (idempotent) or return error —
        // current impl is idempotent, just verify no panic
        let mut br = JsBridge::new();
        br.connect();
        br.connect(); // second connect — should not panic
        let msg = RustMessage { name: "test".into(), payload: json!({}) };
        assert!(br.send_to_js(msg).is_ok());
    }

    #[test]
    fn test_edge_bridge_rapid_connect_disconnect_cycle() {
        // Rapid connect/disconnect cycles should not leave stale state
        let mut br = JsBridge::new();
        for _ in 0..10 {
            br.connect();
            br.disconnect();
        }
        // After final disconnect, send should fail
        let msg = RustMessage { name: "x".into(), payload: json!({}) };
        assert!(matches!(br.send_to_js(msg), Err(JsBridgeError::NotConnected)));
    }

    #[test]
    fn test_edge_bridge_drain_pending_when_empty() {
        // drain_pending on empty queue should return empty vec
        let mut br = JsBridge::new();
        br.connect();
        assert!(br.drain_pending().is_empty());
    }
}
