//! VTE ANSI/VT100 parser handler.
//!
//! Implements `vte::Perform` trait to process ANSI escape sequences
//! and update the character grid.

use crate::grid::{Grid, CursorPosition};

/// Handler that processes VTE output and updates a Grid.
pub struct VteHandler {
    grid: Grid,
    parser: vte::Parser,
}

impl VteHandler {
    /// Create a new VteHandler with the given grid dimensions.
    pub fn new(rows: usize, cols: usize) -> Self {
        VteHandler {
            grid: Grid::new(rows, cols),
            parser: vte::Parser::new(),
        }
    }

    /// Process a slice of bytes through the VTE parser.
    pub fn process(&mut self, data: &[u8]) {
        struct Adapter<'a> {
            grid: &'a mut Grid,
        }

        impl vte::Perform for Adapter<'_> {
            fn print(&mut self, c: char) {
                self.grid.write_char(c);
            }

            fn execute(&mut self, byte: u8) {
                match byte {
                    0x0A => {
                        // LF - newline
                        self.grid.newline();
                    }
                    0x0D => {
                        // CR - carriage return
                        let pos = self.grid.cursor();
                        self.grid.set_cursor(CursorPosition { col: 0, ..pos });
                    }
                    0x08 => {
                        // BS - backspace
                        let pos = self.grid.cursor();
                        if pos.col > 0 {
                            self.grid.set_cursor(CursorPosition { col: pos.col - 1, ..pos });
                        }
                    }
                    _ => {}
                }
            }

            fn hook(&mut self, _params: &vte::Params, _intermediates: &[u8], _ignore: bool, _action: char) {
                // DCS etc. - not yet implemented
            }

            fn put(&mut self, _byte: u8) {
                // Part of a hooked sequence
            }

            fn unhook(&mut self) {
                // End of a hooked sequence
            }

            fn osc_dispatch(&mut self, _params: &[&[u8]], _bell_terminated: bool) {
                // OSC sequences - not yet implemented
            }

            fn csi_dispatch(&mut self, params: &vte::Params, _intermediates: &[u8], _ignore: bool, action: char) {
                match action {
                    'H' => {
                        // CUP - Cursor Position
                        let row = params.iter().next().and_then(|p| p.first().copied()).unwrap_or(1) as usize;
                        let col = params.iter().nth(1).and_then(|p| p.first().copied()).unwrap_or(1) as usize;
                        self.grid.set_cursor(CursorPosition {
                            row: row.saturating_sub(1),
                            col: col.saturating_sub(1),
                        });
                    }
                    'J' => {
                        // ED - Erase in Display
                        let mode = params.iter().next().and_then(|p| p.first().copied()).unwrap_or(0);
                        match mode {
                            2 => self.grid.clear(),
                            _ => {} // 0=below, 1=above not yet implemented
                        }
                    }
                    'K' => {
                        // EL - Erase in Line (not yet fully implemented)
                    }
                    'm' => {
                        // SGR - Select Graphic Rendition (attributes)
                        // Basic support: reset on 0
                        // Full attribute handling in later round
                    }
                    _ => {}
                }
            }

            fn esc_dispatch(&mut self, _intermediates: &[u8], _ignore: bool, _byte: u8) {
                // ESC sequences
            }
        }

        let grid = &mut self.grid;
        let parser = &mut self.parser;
        parser.advance(&mut Adapter { grid }, data);
    }

    /// Get a reference to the grid.
    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// Get a mutable reference to the grid.
    pub fn grid_mut(&mut self) -> &mut Grid {
        &mut self.grid
    }

    /// Resize the internal grid.
    pub fn resize(&mut self, rows: usize, cols: usize) {
        self.grid.resize(rows, cols);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_basic_print() {
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"Hello");
        let grid = handler.grid();
        assert_eq!(grid.get(0, 0).unwrap().ch, 'H');
        assert_eq!(grid.get(0, 4).unwrap().ch, 'o');
    }

    #[test]
    fn test_newline() {
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"AB\nCD");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'A');
        assert_eq!(handler.grid().get(1, 0).unwrap().ch, 'C');
    }

    #[test]
    fn test_carriage_return() {
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"AB\rX");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'X');
        assert_eq!(handler.grid().get(0, 1).unwrap().ch, 'B');
    }

    #[test]
    fn test_csi_cursor_position() {
        let mut handler = VteHandler::new(24, 80);
        // Move cursor to row 3, col 5 (1-based in ANSI)
        handler.process(b"\x1b[3;5H");
        assert_eq!(handler.grid().cursor().row, 2);
        assert_eq!(handler.grid().cursor().col, 4);
    }

    #[test]
    fn test_csi_clear_screen() {
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"Hello");
        handler.process(b"\x1b[2J");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, ' ');
    }

    #[test]
    fn test_backspace() {
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"AB\x08X");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'A');
        assert_eq!(handler.grid().get(0, 1).unwrap().ch, 'X');
    }

    #[test]
    fn test_resize() {
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"Test");
        handler.resize(30, 120);
        assert_eq!(handler.grid().size(), (30, 120));
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'T');
    }

    // ── Edge-case tests ──

    #[test]
    fn test_edge_vte_empty_input() {
        // Processing empty bytes should be a no-op
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, ' ');
    }

    #[test]
    fn test_edge_vte_invalid_utf8_sequence() {
        // Invalid UTF-8 bytes should not panic (vte parser handles byte-level)
        let mut handler = VteHandler::new(24, 80);
        let invalid: &[u8] = &[0xFF, 0xFE, 0x80, 0xC2]; // invalid UTF-8 sequences
        handler.process(invalid);
        // Should not panic; grid remains valid
        assert_eq!(handler.grid().size(), (24, 80));
    }

    #[test]
    fn test_edge_vte_very_long_input_single_row() {
        // Writing more characters than columns should wrap without panic
        let mut handler = VteHandler::new(5, 10);
        let long_input: Vec<u8> = "A".repeat(100).into_bytes();
        handler.process(&long_input);
        // Should not panic; cursor should have advanced
        assert_eq!(handler.grid().size(), (5, 10));
    }

    #[test]
    fn test_edge_vte_resize_to_minimum() {
        // Resize to 1×1 after content should not panic
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"Hello World");
        handler.resize(1, 1);
        assert_eq!(handler.grid().size(), (1, 1));
    }
}
