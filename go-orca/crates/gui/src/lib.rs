//! orca GUI — wxdragon-based native GUI layer.
//!
//! Provides the main application lifecycle, window management,
//! event system, and panel layout for the orca workbench.
//!
//! # Architecture
//!
//! - `app` — Application lifecycle (init/run/shutdown) + config
//! - `window` — Window management (create/show/hide/destroy + parent/child hierarchy)
//! - `event` — Event system (types / bus / dispatch / propagation + menu actions)
//! - `error` — GUI error types
//! - `menu` — Menu bar model (File/Edit/View/Help with keyboard shortcuts)
//! - `sidebar` — Sidebar project tree model
//! - `tab` — Tab trait and implementations (terminal/browser/desktop)
//! - `tab_bar` — Tab bar state manager
//!
//! wxdragon (wxWidgets Rust binding) provides native rendering;
//! DeviceContext for terminal char grid; CEF SetAsChild for browser embedding.

pub mod app;
pub mod error;
pub mod event;
pub mod main_window;
pub mod menu;
pub mod render;
pub mod sidebar;
pub mod tab;
pub mod tab_bar;
pub mod window;

pub use app::{AppConfig, AppState, OrcaApp};
pub use error::{GuiError, GuiResult};
pub use event::{
    Event, EventCategory, EventFilter, EventBus, EventHandler, GuiEvent, HandlerId, KeyCode,
    KeyModifiers, KeyboardEvent, MenuAction, MouseButton, MouseEvent, Propagation, WindowEvent,
};
pub use main_window::{MainWindow, WindowError};
pub use menu::{Menu, MenuBar, MenuItem};
pub use render::{Cell, Color, Cursor, Selection, TerminalRenderer};
pub use sidebar::{Sidebar, TreeNode, TreeNodeId, TreeNodeKind};
pub use tab_bar::{TabBar, TabInfo, TabType};
pub use window::{WindowConfig, WindowId, WindowKind, WindowManager, WindowState, WindowStyle};
