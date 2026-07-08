//! # terminal crate — native PTY + VTE terminal for go-orca
//!
//! TDD Round 1: PTY management (portable-pty) ✅
//! TDD Round 2: Character grid ✅
//! TDD Round 3: VTE ANSI parser (vte_handler) ✅
//! TDD Round 4: Mouse input (SGR-1006) ✅
//! TDD Round 5: Terminal renderer
//! TDD Round 6: Terminal session (PTY + Grid + VTE + Mouse)

pub mod pty;
pub mod grid;
pub mod vte_handler;
pub mod mouse;
pub mod renderer;
pub mod session;

pub use pty::{PtySession, PtySize, PtyError};
pub use grid::{Cell, Grid, DirtyRegion, Color, AttrFlags, CursorPosition};
pub use vte_handler::VteHandler;
pub use mouse::{MouseInput, MouseEvent, MouseButton, MouseAction};
pub use renderer::TerminalRenderer;
pub use session::TerminalSession;
