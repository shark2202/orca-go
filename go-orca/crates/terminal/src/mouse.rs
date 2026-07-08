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

    // ── Error-path tests (Task #82) ──

    #[test]
    fn test_err_mouse_other_button_max_u8() {
        // MouseButton::Other(255) should encode without overflow
        let event = MouseEvent {
            button: MouseButton::Other(255),
            action: MouseAction::Press,
            col: 0,
            row: 0,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<255;1;1M");
    }

    #[test]
    fn test_err_mouse_scroll_left_right_encoding() {
        // ScrollLeft and ScrollRight should encode correctly
        let left = MouseEvent {
            button: MouseButton::ScrollLeft,
            action: MouseAction::Press,
            col: 10,
            row: 5,
        };
        let right = MouseEvent {
            button: MouseButton::ScrollRight,
            action: MouseAction::Press,
            col: 10,
            row: 5,
        };
        // Should not panic and produce valid SGR sequences
        let enc_left = MouseInput::encode_sgr(left);
        let enc_right = MouseInput::encode_sgr(right);
        assert!(enc_left.starts_with("\x1b[<"));
        assert!(enc_right.starts_with("\x1b[<"));
        assert_ne!(enc_left, enc_right);
    }

    #[test]
    fn test_err_mouse_double_enable_disable_cycle() {
        // Double enable/disable should be idempotent
        let mut mouse = MouseInput::new();
        mouse.enable();
        mouse.enable(); // double enable
        assert!(mouse.is_enabled());
        mouse.disable();
        mouse.disable(); // double disable
        assert!(!mouse.is_enabled());
    }

    #[test]
    fn test_err_mouse_set_mode_while_enabled() {
        // Changing mode while enabled should update mode
        let mut mouse = MouseInput::new();
        mouse.enable();
        assert!(mouse.is_enabled());
        mouse.set_mode(MouseMode::X10);
        // Should still be enabled but with new mode
        assert!(mouse.is_enabled());
        assert_eq!(mouse.enable_sequence(), "\x1b[?9h");
    }

    #[test]
    fn test_err_mouse_middle_button_all_actions() {
        // Middle button with all action types
        for action in [MouseAction::Press, MouseAction::Release, MouseAction::Move] {
            let event = MouseEvent {
                button: MouseButton::Middle,
                action,
                col: 50,
                row: 25,
            };
            let encoded = MouseInput::encode_sgr(event);
            assert!(encoded.starts_with("\x1b[<1;"));
        }
    }

    #[test]
    fn test_err_mouse_mode_enable_sequences_all() {
        // All modes should produce valid enable/disable sequences
        let mut mouse = MouseInput::new();
        for mode in [MouseMode::SGR, MouseMode::X10, MouseMode::Normal, MouseMode::ButtonEvent, MouseMode::AnyEvent] {
            mouse.set_mode(mode);
            let en = mouse.enable_sequence();
            let dis = mouse.disable_sequence();
            assert!(en.starts_with("\x1b[?"));
            assert!(en.ends_with("h"));
            assert!(dis.starts_with("\x1b[?"));
            assert!(dis.ends_with("l"));
        }
    }

    // ── Additional error-path tests (Task #82, round 2) ──

    #[test]
    fn test_err_mouse_other_button_encoding() {
        // MouseButton::Other(n) should use n as button code
        let event = MouseEvent {
            button: MouseButton::Other(32),
            action: MouseAction::Press,
            col: 10,
            row: 5,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<32;11;6M");
    }

    #[test]
    fn test_err_mouse_other_button_zero() {
        // MouseButton::Other(0) should produce button code 0 (same as Left)
        let event = MouseEvent {
            button: MouseButton::Other(0),
            action: MouseAction::Press,
            col: 0,
            row: 0,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<0;1;1M");
    }

    #[test]
    fn test_err_mouse_move_action_encoding() {
        // MouseAction::Move should use 'M' (same as Press per SGR spec)
        let event = MouseEvent {
            button: MouseButton::Left,
            action: MouseAction::Move,
            col: 20,
            row: 15,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert!(encoded.ends_with('M'), "Move should end with M");
        assert_eq!(encoded, "\x1b[<0;21;16M");
    }

    #[test]
    fn test_err_mouse_scroll_down_encoding() {
        // ScrollDown should use button code 65
        let event = MouseEvent {
            button: MouseButton::ScrollDown,
            action: MouseAction::Press,
            col: 0,
            row: 0,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<65;1;1M");
    }

    #[test]
    fn test_err_mouse_scroll_left_encoding() {
        // ScrollLeft should use button code 66
        let event = MouseEvent {
            button: MouseButton::ScrollLeft,
            action: MouseAction::Press,
            col: 0,
            row: 0,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<66;1;1M");
    }

    #[test]
    fn test_err_mouse_scroll_right_encoding() {
        // ScrollRight should use button code 67
        let event = MouseEvent {
            button: MouseButton::ScrollRight,
            action: MouseAction::Press,
            col: 0,
            row: 0,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert_eq!(encoded, "\x1b[<67;1;1M");
    }

    #[test]
    fn test_err_mouse_default_trait() {
        // Default trait should produce same as new()
        let mouse = MouseInput::default();
        assert!(!mouse.is_enabled());
        assert_eq!(mouse.enable_sequence(), "\x1b[?1006h");
    }

    #[test]
    fn test_err_mouse_large_coordinates() {
        // Large coordinates should not overflow (usize is large enough)
        let event = MouseEvent {
            button: MouseButton::Left,
            action: MouseAction::Press,
            col: usize::MAX / 2,
            row: usize::MAX / 2,
        };
        let encoded = MouseInput::encode_sgr(event);
        assert!(encoded.starts_with("\x1b[<0;"));
        // Should not panic - coordinates are just formatted as decimal
    }

    #[test]
    fn test_err_mouse_zero_coordinates() {
        // (0,0) should become (1,1) in SGR 1-based format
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
    fn test_err_mouse_mode_switch_preserves_enabled() {
        // Switching mode should not change enabled state
        let mut mouse = MouseInput::new();
        mouse.enable();
        assert!(mouse.is_enabled());
        mouse.set_mode(MouseMode::X10);
        assert!(mouse.is_enabled()); // still enabled
        mouse.set_mode(MouseMode::AnyEvent);
        assert!(mouse.is_enabled()); // still enabled
    }

    #[test]
    fn test_err_mouse_disable_while_disabled() {
        // Disabling when already disabled should be no-op
        let mut mouse = MouseInput::new();
        mouse.disable();
        assert!(!mouse.is_enabled());
    }

    #[test]
    fn test_err_mouse_enable_disable_rapid_cycle() {
        // Rapid enable/disable cycles
        let mut mouse = MouseInput::new();
        for _ in 0..100 {
            mouse.enable();
            assert!(mouse.is_enabled());
            mouse.disable();
            assert!(!mouse.is_enabled());
        }
    }

    #[test]
    fn test_err_mouse_all_button_codes_unique() {
        // Each standard button should produce a unique button code
        let buttons = [
            MouseButton::Left, MouseButton::Middle, MouseButton::Right,
            MouseButton::ScrollUp, MouseButton::ScrollDown,
            MouseButton::ScrollLeft, MouseButton::ScrollRight,
        ];
        let codes: Vec<String> = buttons.iter().map(|&b| {
            let event = MouseEvent { button: b, action: MouseAction::Press, col: 0, row: 0 };
            let enc = MouseInput::encode_sgr(event);
            // Extract button code: between "<" and first ";"
            let start = enc.find('<').unwrap() + 1;
            let end = enc.find(';').unwrap();
            enc[start..end].to_string()
        }).collect();
        // All codes should be unique
        for i in 0..codes.len() {
            for j in (i+1)..codes.len() {
                assert_ne!(codes[i], codes[j], "Button codes {} and {} should differ", codes[i], codes[j]);
            }
        }
    }

    #[test]
    fn test_err_mouse_x10_mode_sequences() {
        // X10 mode specific sequences
        let mut mouse = MouseInput::new();
        mouse.set_mode(MouseMode::X10);
        assert_eq!(mouse.enable_sequence(), "\x1b[?9h");
        assert_eq!(mouse.disable_sequence(), "\x1b[?9l");
    }

    #[test]
    fn test_err_mouse_normal_mode_sequences() {
        let mut mouse = MouseInput::new();
        mouse.set_mode(MouseMode::Normal);
        assert_eq!(mouse.enable_sequence(), "\x1b[?1000h");
        assert_eq!(mouse.disable_sequence(), "\x1b[?1000l");
    }

    #[test]
    fn test_err_mouse_button_event_mode_sequences() {
        let mut mouse = MouseInput::new();
        mouse.set_mode(MouseMode::ButtonEvent);
        assert_eq!(mouse.enable_sequence(), "\x1b[?1002h");
        assert_eq!(mouse.disable_sequence(), "\x1b[?1002l");
    }

    #[test]
    fn test_err_mouse_any_event_mode_sequences() {
        let mut mouse = MouseInput::new();
        mouse.set_mode(MouseMode::AnyEvent);
        assert_eq!(mouse.enable_sequence(), "\x1b[?1003h");
        assert_eq!(mouse.disable_sequence(), "\x1b[?1003l");
    }

    #[test]
    fn test_err_mouse_right_button_all_actions() {
        // Right button with all action types
        let press = MouseEvent { button: MouseButton::Right, action: MouseAction::Press, col: 5, row: 5 };
        let release = MouseEvent { button: MouseButton::Right, action: MouseAction::Release, col: 5, row: 5 };
        let r#move = MouseEvent { button: MouseButton::Right, action: MouseAction::Move, col: 5, row: 5 };

        let enc_press = MouseInput::encode_sgr(press);
        let enc_release = MouseInput::encode_sgr(release);
        let enc_move = MouseInput::encode_sgr(r#move);

        assert!(enc_press.ends_with('M'));
        assert!(enc_release.ends_with('m'));
        assert!(enc_move.ends_with('M')); // Move uses M
    }
}
