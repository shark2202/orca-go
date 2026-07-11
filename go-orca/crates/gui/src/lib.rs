//! orca GUI — wxdragon-based native GUI terminal workbench.
//!
//! Uses wxWidgets via wxdragon for native widget HWNDs,
//! enabling CEF child-window embedding for Chromium browser tabs.

pub mod error;
pub mod orca_gui_app;
pub mod cef_child;
pub mod testing;

// Legacy stub modules — kept for test compatibility
#[allow(dead_code)]
pub mod app;
#[allow(dead_code)]
pub mod event;
#[allow(dead_code)]
pub mod main_window;
#[allow(dead_code)]
pub mod menu;
#[allow(dead_code)]
pub mod render;
#[allow(dead_code)]
pub mod sidebar;
#[allow(dead_code)]
pub mod tab;
#[allow(dead_code)]
pub mod tab_bar;
#[allow(dead_code)]
pub mod window;

pub use error::{GuiError, GuiResult};
pub use orca_gui_app::run_gui;
