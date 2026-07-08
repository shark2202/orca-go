//! JavaScript↔Rust bridge for CEF browser communication.
//!
//! Provides message passing between the embedded CEF browser
//! and the Rust application. Stubs for Round 1.

use thiserror::Error;

#[derive(Debug, Error)]
pub enum JsBridgeError {
    #[error("bridge not connected")]
    NotConnected,
    #[error("JavaScript execution failed: {0}")]
    JsExecFailed(String),
}

/// A message from JS to Rust.
#[derive(Debug, Clone)]
pub struct JsMessage {
    pub name: String,
    pub args: serde_json::Value,
}

/// A message from Rust to JS.
#[derive(Debug, Clone)]
pub struct RustMessage {
    pub name: String,
    pub payload: serde_json::Value,
}

/// Manages JS↔Rust communication via CEF's V8 bindings.
/// Stub for now; real implementation when cef_native feature is enabled.
pub struct JsBridge {
    connected: bool,
    pending_js: Vec<JsMessage>,
}

impl JsBridge {
    pub fn new() -> Self {
        Self { connected: false, pending_js: Vec::new() }
    }

    pub fn connect(&mut self) {
        self.connected = true;
    }

    pub fn disconnect(&mut self) {
        self.connected = false;
        self.pending_js.clear();
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Send a message from Rust to JS (would call CEF ExecuteJavaScript).
    pub fn send_to_js(&self, msg: RustMessage) -> Result<(), JsBridgeError> {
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
}
