//! cef-bridge: CEF (Chromium Embedded Framework) integration layer for orca GUI.
//!
//! Provides browser tab embedding via CEF SetAsChild, lifecycle management,
//! and JavaScript↔Rust bridge. Depends on C3 (browser-chromiumoxide) for
//! CDP-level control; this crate handles native window embedding only.

pub mod lifecycle;
pub mod bridge;

pub use lifecycle::CefLifecycle;
pub use bridge::JsBridge;
