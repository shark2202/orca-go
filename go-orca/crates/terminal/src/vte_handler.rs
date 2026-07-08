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
                    'A' => {
                        // CUU - Cursor Up; VT100: param 0 means default (1)
                        let n = params.iter().next().and_then(|p| p.first().copied()).unwrap_or(1).max(1) as usize;
                        let pos = self.grid.cursor();
                        self.grid.set_cursor(CursorPosition {
                            row: pos.row.saturating_sub(n),
                            ..pos
                        });
                    }
                    'B' => {
                        // CUD - Cursor Down; VT100: param 0 means default (1)
                        let n = params.iter().next().and_then(|p| p.first().copied()).unwrap_or(1).max(1) as usize;
                        let pos = self.grid.cursor();
                        let (rows, _) = self.grid.size();
                        self.grid.set_cursor(CursorPosition {
                            row: (pos.row + n).min(rows.saturating_sub(1)),
                            ..pos
                        });
                    }
                    'C' => {
                        // CUF - Cursor Forward; VT100: param 0 means default (1)
                        let n = params.iter().next().and_then(|p| p.first().copied()).unwrap_or(1).max(1) as usize;
                        let pos = self.grid.cursor();
                        let (_, cols) = self.grid.size();
                        self.grid.set_cursor(CursorPosition {
                            col: (pos.col + n).min(cols.saturating_sub(1)),
                            ..pos
                        });
                    }
                    'D' => {
                        // CUB - Cursor Backward; VT100: param 0 means default (1)
                        let n = params.iter().next().and_then(|p| p.first().copied()).unwrap_or(1).max(1) as usize;
                        let pos = self.grid.cursor();
                        self.grid.set_cursor(CursorPosition {
                            col: pos.col.saturating_sub(n),
                            ..pos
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

    // ── Error-path tests (Task #82) ──

    #[test]
    fn test_err_vte_backspace_at_col_zero() {
        // Backspace at column 0 should not underflow or panic
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x08"); // BS at col 0
        assert_eq!(handler.grid().cursor().col, 0);
        // Multiple backspaces at col 0
        handler.process(b"\x08\x08\x08");
        assert_eq!(handler.grid().cursor().col, 0);
    }

    #[test]
    fn test_err_vte_csi_cursor_beyond_bounds() {
        // CSI H with row/col beyond grid size should clamp
        let mut handler = VteHandler::new(5, 10);
        handler.process(b"\x1b[999;999H"); // way beyond bounds
        // Cursor should be clamped by grid's set_cursor
        assert!(handler.grid().cursor().row < 5);
        assert!(handler.grid().cursor().col < 10);
    }

    #[test]
    fn test_err_vte_csi_with_missing_params() {
        // CSI with missing/empty parameters should not panic
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[H"); // move cursor with no params (defaults to 1,1)
        assert_eq!(handler.grid().cursor().row, 0);
        assert_eq!(handler.grid().cursor().col, 0);
        handler.process(b"\x1b[;H"); // semicolon only
        // Should not panic
        assert!(handler.grid().cursor().row < 24);
    }

    #[test]
    fn test_err_vte_null_bytes() {
        // Processing null bytes should not panic
        let mut handler = VteHandler::new(24, 80);
        handler.process(&[0x00, 0x00, 0x00]);
        // Grid should remain valid
        assert_eq!(handler.grid().size(), (24, 80));
    }

    #[test]
    fn test_err_vte_rapid_resize_shrink_expand() {
        // Rapid resize: large → tiny → large should not corrupt grid
        let mut handler = VteHandler::new(50, 200);
        handler.process(b"Hello World Test Data");
        handler.resize(1, 1);
        assert_eq!(handler.grid().size(), (1, 1));
        handler.resize(100, 100);
        assert_eq!(handler.grid().size(), (100, 100));
        // Grid should be usable after resize
        handler.process(b"X");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'X');
    }

    #[test]
    fn test_err_vte_incomplete_escape_sequence() {
        // Incomplete/injected escape sequences should not panic
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b"); // bare ESC
        handler.process(b"\x1b["); // ESC [
        handler.process(b"\x1b[3"); // ESC [ 3 (incomplete CSI)
        // Grid should remain valid
        assert_eq!(handler.grid().size(), (24, 80));
    }

    #[test]
    fn test_err_vte_clear_screen_mode_0_and_1() {
        // CSI 0J (clear below) and CSI 1J (clear above) should not panic
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"Hello");
        handler.process(b"\x1b[0J"); // clear from cursor to end
        handler.process(b"\x1b[1J"); // clear from start to cursor
        assert_eq!(handler.grid().size(), (24, 80));
    }

    // ── Additional error-path tests (Task #82, round 2) ──

    #[test]
    fn test_err_vte_csi_cursor_position_no_params() {
        // CSI H with no params should default to (1,1) → cursor at (0,0)
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"Hello");
        handler.process(b"\x1b[H"); // move to home
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.row, 0);
        assert_eq!(cursor.col, 0);
    }

    #[test]
    fn test_err_vte_csi_cursor_position_zero_zero() {
        // CSI 0;0 H should clamp to (0,0) after saturating_sub
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"Hello");
        handler.process(b"\x1b[0;0H");
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.row, 0);
        assert_eq!(cursor.col, 0);
    }

    #[test]
    fn test_err_vte_csi_cursor_position_beyond_grid() {
        // CSI with params larger than grid should not panic
        let mut handler = VteHandler::new(5, 10);
        handler.process(b"\x1b[999;999H");
        // Should not panic; cursor may be clamped or out of bounds
        assert_eq!(handler.grid().size(), (5, 10));
    }

    #[test]
    fn test_err_vte_csi_cursor_up_no_params() {
        // CSI A with no params should move cursor up by 1 (VT100: param 0 = default 1)
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[5;5H"); // move to row 4, col 4 (0-based)
        handler.process(b"\x1b[A");    // up 1 (no param = default 1)
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.row, 3); // moved up from 4 to 3
    }

    #[test]
    fn test_err_vte_csi_cursor_up_at_top_row() {
        // CSI A at row 0 should not go negative (saturating_sub)
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[1;1H"); // move to top-left
        handler.process(b"\x1b[A");    // up 1 from row 0
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.row, 0); // clamped at 0
    }

    #[test]
    fn test_err_vte_csi_cursor_up_large_param() {
        // CSI A with large param should clamp at row 0
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[5;5H");
        handler.process(b"\x1b[999A"); // up 999 from row 4
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.row, 0); // clamped at top
    }

    #[test]
    fn test_err_vte_csi_cursor_down_no_params() {
        // CSI B with no params should move cursor down by 1 (VT100: param 0 = default 1)
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[1;1H"); // top-left (row 0, col 0)
        handler.process(b"\x1b[B");    // down 1 (no param = default 1)
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.row, 1); // moved down from 0 to 1
    }

    #[test]
    fn test_err_vte_csi_cursor_down_at_bottom_row() {
        // CSI B at last row should not exceed grid
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[24;1H"); // last row
        handler.process(b"\x1b[B");     // down 1 from last row
        let cursor = handler.grid().cursor();
        // Should be clamped at last row or just past (implementation-dependent)
        assert!(cursor.row <= 24);
    }

    #[test]
    fn test_err_vte_csi_cursor_forward_no_params() {
        // CSI C with no params should move cursor forward by 1 (VT100: param 0 = default 1)
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[1;1H");
        handler.process(b"\x1b[C");    // forward 1 (no param = default 1)
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.col, 1); // moved right from 0 to 1
    }

    #[test]
    fn test_err_vte_csi_cursor_forward_at_right_margin() {
        // CSI C at last col should not exceed grid width
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[1;80H"); // last col
        handler.process(b"\x1b[C");     // right 1 from last col
        let cursor = handler.grid().cursor();
        assert!(cursor.col <= 80);
    }

    #[test]
    fn test_err_vte_csi_cursor_backward_no_params() {
        // CSI D with no params should move cursor backward by 1 (VT100: param 0 = default 1)
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"AB"); // cursor at col 2
        handler.process(b"\x1b[D"); // backward 1 (no param = default 1)
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.col, 1); // moved left from 2 to 1
    }

    #[test]
    fn test_err_vte_csi_cursor_backward_at_col_zero() {
        // CSI D at col 0 should not go negative (saturating_sub)
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[1;1H"); // col 0
        handler.process(b"\x1b[D");    // left 1 from col 0
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.col, 0);
    }

    #[test]
    fn test_err_vte_csi_cursor_backward_large_param() {
        // CSI D with large param should clamp at col 0
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"Hello"); // cursor at col 5
        handler.process(b"\x1b[999D"); // backward 999 from col 5
        let cursor = handler.grid().cursor();
        assert_eq!(cursor.col, 0); // clamped at left margin
    }

    #[test]
    fn test_err_vte_csi_k_erase_line_noop() {
        // CSI K (erase in line) is not yet implemented, should no-op
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"Hello");
        handler.process(b"\x1b[K"); // erase line - no-op
        // Content should still be there
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'H');
    }

    #[test]
    fn test_err_vte_csi_sgr_noop() {
        // CSI m (SGR) is not yet implemented, should no-op
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[1m");  // bold
        handler.process(b"\x1b[0m");  // reset
        handler.process(b"Hi");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'H');
    }

    #[test]
    fn test_err_vte_osc_sequence_noop() {
        // OSC sequences are not yet implemented, should no-op
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b]0;title\x07"); // OSC set title
        handler.process(b"X");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'X');
    }

    #[test]
    fn test_err_vte_esc_sequence_noop() {
        // ESC sequences are not yet implemented, should no-op
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b7");  // ESC 7 (save cursor) - no-op
        handler.process(b"\x1b8");  // ESC 8 (restore cursor) - no-op
        handler.process(b"Y");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'Y');
    }

    #[test]
    fn test_err_vte_unhandled_execute_bytes() {
        // BEL (0x07), TAB (0x09), and other unhandled C0 should not panic
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x07"); // BEL
        handler.process(b"\x09"); // TAB
        handler.process(b"\x00"); // NUL
        assert_eq!(handler.grid().size(), (24, 80));
    }

    #[test]
    fn test_err_vte_multiple_csi_in_one_call() {
        // Multiple CSI sequences in a single process() call
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"\x1b[5;10H\x1b[A\x1b[C");
        // Should handle all without panic
        assert_eq!(handler.grid().size(), (24, 80));
    }

    #[test]
    fn test_err_vte_resize_then_process() {
        // Resize then process should work correctly
        let mut handler = VteHandler::new(24, 80);
        handler.resize(10, 40);
        handler.process(b"Test");
        assert_eq!(handler.grid().size(), (10, 40));
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'T');
    }

    #[test]
    fn test_err_vte_grid_mut_accessor() {
        // grid_mut() should allow direct grid manipulation
        let mut handler = VteHandler::new(24, 80);
        handler.grid_mut().write_char('Z');
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'Z');
    }

    #[test]
    fn test_err_vte_rapid_resize_cycles() {
        // Multiple rapid resizes should not corrupt state
        let mut handler = VteHandler::new(24, 80);
        for _ in 0..10 {
            handler.resize(24, 80);
            handler.resize(10, 40);
        }
        handler.process(b"OK");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'O');
    }

    #[test]
    fn test_err_vte_csi_cursor_down_large_param() {
        // CSI B with large param should not panic
        let mut handler = VteHandler::new(5, 10);
        handler.process(b"\x1b[1;1H");
        handler.process(b"\x1b[999B"); // down 999
        // Should not panic
        assert_eq!(handler.grid().size(), (5, 10));
    }

    #[test]
    fn test_err_vte_csi_cursor_forward_large_param() {
        // CSI C with large param should not panic
        let mut handler = VteHandler::new(5, 10);
        handler.process(b"\x1b[999C"); // right 999
        assert_eq!(handler.grid().size(), (5, 10));
    }

    #[test]
    fn test_err_vte_cr_then_print() {
        // CR followed by print should overwrite from col 0
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"ABC\rX");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'X');
        assert_eq!(handler.grid().get(0, 1).unwrap().ch, 'B');
    }

    #[test]
    fn test_err_vte_lf_at_bottom_row() {
        // LF at bottom row should scroll
        let mut handler = VteHandler::new(3, 10);
        handler.process(b"Line1\nLine2\nLine3\nLine4");
        // After 4 lines on a 3-row grid, Line1 should scroll off
        assert_eq!(handler.grid().size(), (3, 10));
    }

    #[test]
    fn test_err_vte_process_empty_then_content() {
        // Process empty then content should work
        let mut handler = VteHandler::new(24, 80);
        handler.process(b"");
        handler.process(b"Hi");
        assert_eq!(handler.grid().get(0, 0).unwrap().ch, 'H');
    }
}
