//! Mouse input handling with SGR-1006 extended mode.
//!
//! Encodes mouse events as SGR extended sequences for writing to PTY stdin.
//! Required for vim/htop/less mouse interaction.

use serde::{Deserialize, Serialize};

/// Mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
    ScrollUp,
    ScrollDown,
    ScrollLeft,
    ScrollRight,
    Other(u8),
}

/// Mouse action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseAction {
    Press,
    Release,
    Move,
}

/// A mouse event with button, action, and coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MouseEvent {
    pub button: MouseButton,
    pub action: MouseAction,
    pub col: usize,
    pub row: usize,
}

/// Mouse input encoder using SGR-1006 extended format.
pub struct MouseInput {
    enabled: bool,
    mode: MouseMode,
}

/// Mouse reporting mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseMode {
    /// SGR extended mode (1006) - recommended for modern apps.
    SGR,
    /// X10 basic mode (9) - only press events.
    X10,
    /// Normal tracking mode (1000) - press and release.
    Normal,
    /// Button event tracking (1002) - press, release, drag.
    ButtonEvent,
    /// Any event tracking (1003) - all mouse events.
    AnyEvent,
}

impl MouseInput {
    /// Create a new MouseInput with SGR mode disabled.
    pub fn new() -> Self {
        MouseInput {
            enabled: false,
            mode: MouseMode::SGR,
        }
    }

    /// Enable mouse reporting.
    pub fn enable(&mut self) {
        self.enabled = true;
    }

    /// Disable mouse reporting.
    pub fn disable(&mut self) {
        self.enabled = false;
    }

    /// Check if mouse reporting is enabled.
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Set mouse mode.
    pub fn set_mode(&mut self, mode: MouseMode) {
        self.mode = mode;
    }

    /// Get the DECSET sequence to enable this mouse mode.
    pub fn enable_sequence(&self) -> String {
        match self.mode {
            MouseMode::SGR => "\x1b[?1006h".to_string(),
            MouseMode::X10 => "\x1b[?9h".to_string(),
            MouseMode::Normal => "\x1b[?1000h".to_string(),
            MouseMode::ButtonEvent => "\x1b[?1002h".to_string(),
            MouseMode::AnyEvent => "\x1b[?1003h".to_string(),
        }
    }

    /// Get the DECRST sequence to disable this mouse mode.
    pub fn disable_sequence(&self) -> String {
        match self.mode {
            MouseMode::SGR => "\x1b[?1006l".to_string(),
            MouseMode::X10 => "\x1b[?9l".to_string(),
            MouseMode::Normal => "\x1b[?1000l".to_string(),
            MouseMode::ButtonEvent => "\x1b[?1002l".to_string(),
            MouseMode::AnyEvent => "\x1b[?1003l".to_string(),
        }
    }

    /// Encode a mouse event as SGR-1006 sequence.
    pub fn encode_sgr(event: MouseEvent) -> String {
        let button_code = match event.button {
            MouseButton::Left => 0,
            MouseButton::Middle => 1,
            MouseButton::Right => 2,
            MouseButton::ScrollUp => 64,
            MouseButton::ScrollDown => 65,
            MouseButton::ScrollLeft => 66,
            MouseButton::ScrollRight => 67,
            MouseButton::Other(n) => n as u32,
        };

        // SGR format: \x1b[<Cb;Cx;CyM (press) or \x1b[<Cb;Cx;Cym (release)
        let m = match event.action {
            MouseAction::Press => 'M',
            MouseAction::Release => 'm',
            MouseAction::Move => 'M', // Move uses M with modifier bit
        };

        format!(
            "\x1b[<{};{};{}{}",
            button_code,
            event.col + 1,  // SGR uses 1-based coordinates
            event.row + 1,
            m
        )
    }
}

impl Default for MouseInput {
    fn default() -> Self {
        MouseInput::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enable_disable() {
        let mut mouse = MouseInput::new();
        assert!(!mouse.is_enabled());
        mouse.enable();
        assert!(mouse.is_enabled());
        mouse.disable();
        assert!(!mouse.is_enabled());
    }

    #[test]
    fn test_sgr_enable_sequence() {
        let mouse = MouseInput::new();
        assert_eq!(mouse.enable_sequence(), "\x1b[?1006h");
    }

    #[test]
    fn test_sgr_disable_sequence() {
        let mouse = MouseInput::new();
        assert_eq!(mouse.disable_sequence(), "\x1b[?1006l");
    }

    #[test]
    fn test_encode_sgr_left_press() {
        let event = MouseEvent {
            button: MouseButton::Left,
            action: MouseAction::Press,
            col: 5,
            row: 10,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<0;6;11M");
    }

    #[test]
    fn test_encode_sgr_right_release() {
        let event = MouseEvent {
            button: MouseButton::Right,
            action: MouseAction::Release,
            col: 0,
            row: 0,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<2;1;1m");
    }

    #[test]
    fn test_encode_sgr_scroll_up() {
        let event = MouseEvent {
            button: MouseButton::ScrollUp,
            action: MouseAction::Press,
            col: 40,
            row: 12,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<64;41;13M");
    }

    #[test]
    fn test_mouse_modes() {
        let mut mouse = MouseInput::new();
        mouse.set_mode(MouseMode::Normal);
        assert_eq!(mouse.enable_sequence(), "\x1b[?1000h");
        mouse.set_mode(MouseMode::ButtonEvent);
        assert_eq!(mouse.enable_sequence(), "\x1b[?1002h");
    }

    // ── Edge-case tests ──

    #[test]
    fn test_edge_mouse_encode_at_coordinate_zero() {
        // (0,0) is valid and should produce 1-based SGR output
        let event = MouseEvent {
            button: MouseButton::Left,
            action: MouseAction::Press,
            col: 0,
            row: 0,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<0;1;1M");
    }

    #[test]
    fn test_edge_mouse_encode_other_button_variant() {
        // MouseButton::Other(u8) should encode the raw button code
        let event = MouseEvent {
            button: MouseButton::Other(10),
            action: MouseAction::Release,
            col: 5,
            row: 5,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<10;6;6m");
    }

    #[test]
    fn test_edge_mouse_disabled_does_not_report() {
        // When disabled, is_enabled() returns false even after mode changes
        let mut mouse = MouseInput::new();
        mouse.set_mode(MouseMode::AnyEvent);
        assert!(!mouse.is_enabled());
    }

    #[test]
    fn test_edge_mouse_large_coordinates() {
        // Large coordinates should still encode correctly
        let event = MouseEvent {
            button: MouseButton::Right,
            action: MouseAction::Move,
            col: 9999,
            row: 9999,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<2;10000;10000M");
    }
}
