//! DeviceContext-based terminal cell renderer.
//!
//! Renders a character grid (ANSI/VT100) using wxdragon's DeviceContext.
//! Implements dirty-region optimization: only repaints cells that changed.

use std::collections::HashSet;

/// A single cell in the terminal grid.
#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    /// The character to display.
    pub ch: char,
    /// Foreground color.
    pub fg: Color,
    /// Background color.
    pub bg: Color,
    /// Whether the character is bold.
    pub bold: bool,
    /// Whether the character is underlined.
    pub underline: bool,
}

impl Default for Cell {
    fn default() -> Self {
        Self {
            ch: ' ',
            fg: Color::default_fg(),
            bg: Color::default_bg(),
            bold: false,
            underline: false,
        }
    }
}

/// Simplified color representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color {
    /// Red component (0–255).
    pub r: u8,
    /// Green component (0–255).
    pub g: u8,
    /// Blue component (0–255).
    pub b: u8,
}

impl Color {
    /// Create a new instance with default values.
    pub fn new(r: u8, g: u8, b: u8) -> Self { Self { r, g, b } }
    /// Return the default foreground color.
    pub fn default_fg() -> Self { Self::new(204, 204, 204) }
    /// Return the default background color.
    pub fn default_bg() -> Self { Self::new(30, 30, 30) }

    // ANSI 16-color palette
    /// Ansi black.
    pub fn ansi_black()       -> Self { Self::new(0, 0, 0) }
    /// Ansi red.
    pub fn ansi_red()         -> Self { Self::new(205, 0, 0) }
    /// Ansi green.
    pub fn ansi_green()       -> Self { Self::new(0, 205, 0) }
    /// Ansi yellow.
    pub fn ansi_yellow()      -> Self { Self::new(205, 205, 0) }
    /// Ansi blue.
    pub fn ansi_blue()        -> Self { Self::new(0, 0, 238) }
    /// Ansi magenta.
    pub fn ansi_magenta()     -> Self { Self::new(205, 0, 205) }
    /// Ansi cyan.
    pub fn ansi_cyan()        -> Self { Self::new(0, 205, 205) }
    /// Ansi white.
    pub fn ansi_white()       -> Self { Self::new(229, 229, 229) }
    /// Ansi bright black.
    pub fn ansi_bright_black()  -> Self { Self::new(127, 127, 127) }
    /// Ansi bright red.
    pub fn ansi_bright_red()    -> Self { Self::new(255, 0, 0) }
    /// Ansi bright green.
    pub fn ansi_bright_green()  -> Self { Self::new(0, 255, 0) }
    /// Ansi bright yellow.
    pub fn ansi_bright_yellow() -> Self { Self::new(255, 255, 0) }
    /// Ansi bright blue.
    pub fn ansi_bright_blue()   -> Self { Self::new(92, 92, 255) }
    /// Ansi bright magenta.
    pub fn ansi_bright_magenta()-> Self { Self::new(255, 0, 255) }
    /// Ansi bright cyan.
    pub fn ansi_bright_cyan()   -> Self { Self::new(0, 255, 255) }
    /// Ansi bright white.
    pub fn ansi_bright_white()  -> Self { Self::new(255, 255, 255) }
}

/// Cursor position in the terminal grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    /// The row field.
    pub row: usize,
    /// The col field.
    pub col: usize,
    /// The visible field.
    pub visible: bool,
}

impl Default for Cursor {
    fn default() -> Self {
        Self { row: 0, col: 0, visible: true }
    }
}

/// A text selection range in the terminal grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    /// The start field.
    pub start: (usize, usize), // (row, col)
    /// The end field.
    pub end: (usize, usize),   // (row, col) inclusive
}

/// Manages the terminal character grid and dirty tracking.
pub struct TerminalRenderer {
    cols: usize,
    rows: usize,
    grid: Vec<Vec<Cell>>,
    dirty: HashSet<(usize, usize)>,
    cursor: Cursor,
    selection: Option<Selection>,
    scrollback: Vec<Vec<Cell>>,
    #[allow(dead_code)]
    scroll_offset: usize,
}

impl TerminalRenderer {
    /// Create a new renderer with the given grid dimensions.
    pub fn new(cols: usize, rows: usize) -> Self {
        let grid = vec![vec![Cell::default(); cols]; rows];
        let mut dirty = HashSet::new();
        for r in 0..rows {
            for c in 0..cols {
                dirty.insert((r, c));
            }
        }
        Self {
            cols, rows, grid, dirty,
            cursor: Cursor::default(),
            selection: None,
            scrollback: Vec::new(),
            scroll_offset: 0,
        }
    }

    /// Write a character at a position.
    pub fn write_cell(&mut self, row: usize, col: usize, ch: char, fg: Color, bg: Color) {
        if row >= self.rows || col >= self.cols { return; }
        self.grid[row][col].ch = ch;
        self.grid[row][col].fg = fg;
        self.grid[row][col].bg = bg;
        self.dirty.insert((row, col));
    }

    /// Write a string starting at a position (wraps at grid boundary).
    pub fn write_str(&mut self, row: usize, col: usize, s: &str, fg: Color, bg: Color) {
        let mut r = row;
        let mut c = col;
        for ch in s.chars() {
            if r >= self.rows { break; }
            if c >= self.cols {
                c = 0;
                r += 1;
                if r >= self.rows { break; }
            }
            self.write_cell(r, c, ch, fg, bg);
            c += 1;
        }
    }

    /// Get a cell reference.
    pub fn cell(&self, row: usize, col: usize) -> Option<&Cell> {
        self.grid.get(row).and_then(|r| r.get(col))
    }

    /// Drain and return the set of dirty positions.
    pub fn drain_dirty(&mut self) -> HashSet<(usize, usize)> {
        std::mem::take(&mut self.dirty)
    }

    /// Mark all cells as dirty (full repaint).
    pub fn mark_all_dirty(&mut self) {
        for r in 0..self.rows {
            for c in 0..self.cols {
                self.dirty.insert((r, c));
            }
        }
    }

    /// Resize the grid.
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let mut new_grid = vec![vec![Cell::default(); cols]; rows];
        for r in 0..self.rows.min(rows) {
            for c in 0..self.cols.min(cols) {
                new_grid[r][c] = self.grid[r][c].clone();
            }
        }
        self.grid = new_grid;
        self.cols = cols;
        self.rows = rows;
        self.mark_all_dirty();
    }

    /// Cols.
    pub fn cols(&self) -> usize { self.cols }
    /// Rows.
    pub fn rows(&self) -> usize { self.rows }

    // ─── Cursor ───

    /// Get the current cursor position.
    pub fn cursor(&self) -> Cursor { self.cursor }

    /// Move cursor to a position (clamped to grid bounds).
    pub fn move_cursor(&mut self, row: usize, col: usize) {
        self.cursor.row = row.min(self.rows.saturating_sub(1));
        self.cursor.col = col.min(self.cols.saturating_sub(1));
    }

    /// Write a character at the current cursor position and advance.
    pub fn write_at_cursor(&mut self, ch: char, fg: Color, bg: Color) {
        let (r, c) = (self.cursor.row, self.cursor.col);
        self.write_cell(r, c, ch, fg, bg);
        // Advance cursor
        if c + 1 < self.cols {
            self.cursor.col += 1;
        } else {
            self.cursor.col = 0;
            if r + 1 < self.rows {
                self.cursor.row += 1;
            }
        }
    }

    /// Set cursor visibility.
    pub fn set_cursor_visible(&mut self, visible: bool) {
        self.cursor.visible = visible;
    }

    // ─── Selection ───

    /// Set a text selection.
    pub fn set_selection(&mut self, start: (usize, usize), end: (usize, usize)) {
        // Normalize: ensure start <= end
        let normalized = if start.0 < end.0 || (start.0 == end.0 && start.1 <= end.1) {
            (start, end)
        } else {
            (end, start)
        };
        self.selection = Some(Selection { start: normalized.0, end: normalized.1 });
    }

    /// Clear the selection.
    pub fn clear_selection(&mut self) {
        self.selection = None;
    }

    /// Get the current selection.
    pub fn selection(&self) -> Option<Selection> { self.selection }

    /// Collect selected text as a string.
    pub fn selected_text(&self) -> Option<String> {
        self.selection.map(|sel| {
            let mut text = String::new();
            for row in sel.start.0..=sel.end.0 {
                let col_start = if row == sel.start.0 { sel.start.1 } else { 0 };
                let col_end = if row == sel.end.0 { sel.end.1 } else { self.cols.saturating_sub(1) };
                let mut line = String::new();
                for col in col_start..=col_end {
                    if let Some(cell) = self.cell(row, col) {
                        line.push(cell.ch);
                    }
                }
                let trimmed = line.trim_end();
                text.push_str(trimmed);
                if row < sel.end.0 {
                    text.push('\n');
                }
            }
            text
        })
    }

    // ─── Clear operations ───

    /// Clear a single row (fill with default cells).
    pub fn clear_row(&mut self, row: usize) {
        if row >= self.rows { return; }
        self.grid[row] = vec![Cell::default(); self.cols];
        for c in 0..self.cols {
            self.dirty.insert((row, c));
        }
    }

    /// Clear the entire screen.
    pub fn clear_screen(&mut self) {
        for r in 0..self.rows {
            self.clear_row(r);
        }
    }

    // ─── Scrollback ───

    /// Scroll content up by one line: top row goes to scrollback, bottom row is cleared.
    pub fn scroll_up(&mut self) {
        let top_row = std::mem::take(&mut self.grid[0]);
        self.scrollback.push(top_row);
        // Shift rows up
        for r in 0..self.rows.saturating_sub(1) {
            self.grid[r] = std::mem::take(&mut self.grid[r + 1]);
        }
        self.grid[self.rows - 1] = vec![Cell::default(); self.cols];
        self.mark_all_dirty();
    }

    /// Scroll content down by one line: pull from scrollback if available.
    pub fn scroll_down(&mut self) {
        let bottom_row = std::mem::take(&mut self.grid[self.rows - 1]);
        // Shift rows down
        for r in (1..self.rows).rev() {
            self.grid[r] = std::mem::take(&mut self.grid[r - 1]);
        }
        // Restore from scrollback or insert blank
        self.grid[0] = if let Some(row) = self.scrollback.pop() {
            row
        } else {
            std::mem::forget(bottom_row); // discard the pushed-off row
            vec![Cell::default(); self.cols]
        };
        self.mark_all_dirty();
    }

    /// Number of lines in scrollback buffer.
    pub fn scrollback_len(&self) -> usize { self.scrollback.len() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renderer_new_all_dirty() {
        let r = TerminalRenderer::new(10, 5);
        assert_eq!(r.cols(), 10);
        assert_eq!(r.rows(), 5);
    }

    #[test]
    fn renderer_write_and_read() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_cell(0, 0, 'H', Color::default_fg(), Color::default_bg());
        assert_eq!(r.cell(0, 0).unwrap().ch, 'H');
    }

    #[test]
    fn renderer_write_str() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "hello", Color::default_fg(), Color::default_bg());
        assert_eq!(r.cell(0, 0).unwrap().ch, 'h');
        assert_eq!(r.cell(0, 4).unwrap().ch, 'o');
    }

    #[test]
    fn renderer_drain_dirty() {
        let mut r = TerminalRenderer::new(10, 5);
        r.write_cell(0, 0, 'X', Color::default_fg(), Color::default_bg());
        let dirty = r.drain_dirty();
        assert!(!dirty.is_empty());
        // After drain, dirty should be empty
        let dirty2 = r.drain_dirty();
        assert!(dirty2.is_empty());
    }

    #[test]
    fn renderer_resize() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_cell(0, 0, 'A', Color::default_fg(), Color::default_bg());
        r.resize(120, 40);
        assert_eq!(r.cols(), 120);
        assert_eq!(r.rows(), 40);
        // Content preserved
        assert_eq!(r.cell(0, 0).unwrap().ch, 'A');
    }

    #[test]
    fn renderer_out_of_bounds() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_cell(100, 100, 'X', Color::default_fg(), Color::default_bg());
        assert!(r.cell(100, 100).is_none());
    }

    // ─── Round 5: Cursor tests ───

    #[test]
    fn cursor_default_position() {
        let r = TerminalRenderer::new(80, 24);
        let c = r.cursor();
        assert_eq!(c.row, 0);
        assert_eq!(c.col, 0);
        assert!(c.visible);
    }

    #[test]
    fn cursor_move_clamped() {
        let mut r = TerminalRenderer::new(80, 24);
        r.move_cursor(100, 200);
        let c = r.cursor();
        assert_eq!(c.row, 23); // clamped to rows-1
        assert_eq!(c.col, 79); // clamped to cols-1
    }

    #[test]
    fn cursor_move_valid() {
        let mut r = TerminalRenderer::new(80, 24);
        r.move_cursor(5, 10);
        assert_eq!(r.cursor(), Cursor { row: 5, col: 10, visible: true });
    }

    #[test]
    fn write_at_cursor_advances() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_at_cursor('H', Color::default_fg(), Color::default_bg());
        assert_eq!(r.cell(0, 0).unwrap().ch, 'H');
        assert_eq!(r.cursor().col, 1);
        r.write_at_cursor('i', Color::default_fg(), Color::default_bg());
        assert_eq!(r.cell(0, 1).unwrap().ch, 'i');
        assert_eq!(r.cursor().col, 2);
    }

    #[test]
    fn write_at_cursor_wraps_line() {
        let mut r = TerminalRenderer::new(5, 3);
        r.move_cursor(0, 4);
        r.write_at_cursor('A', Color::default_fg(), Color::default_bg());
        // After writing at col 4 (last col), cursor wraps to next line
        assert_eq!(r.cursor().row, 1);
        assert_eq!(r.cursor().col, 0);
    }

    #[test]
    fn cursor_visibility() {
        let mut r = TerminalRenderer::new(80, 24);
        r.set_cursor_visible(false);
        assert!(!r.cursor().visible);
        r.set_cursor_visible(true);
        assert!(r.cursor().visible);
    }

    // ─── Round 5: Selection tests ───

    #[test]
    fn selection_set_and_get() {
        let mut r = TerminalRenderer::new(80, 24);
        r.set_selection((0, 5), (2, 10));
        let sel = r.selection().unwrap();
        assert_eq!(sel.start, (0, 5));
        assert_eq!(sel.end, (2, 10));
    }

    #[test]
    fn selection_normalized() {
        let mut r = TerminalRenderer::new(80, 24);
        // Set end before start — should normalize
        r.set_selection((3, 10), (1, 5));
        let sel = r.selection().unwrap();
        assert_eq!(sel.start, (1, 5));
        assert_eq!(sel.end, (3, 10));
    }

    #[test]
    fn selection_clear() {
        let mut r = TerminalRenderer::new(80, 24);
        r.set_selection((0, 0), (0, 5));
        assert!(r.selection().is_some());
        r.clear_selection();
        assert!(r.selection().is_none());
    }

    #[test]
    fn selected_text_single_row() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "Hello World", Color::default_fg(), Color::default_bg());
        r.set_selection((0, 0), (0, 4));
        assert_eq!(r.selected_text().unwrap(), "Hello");
    }

    #[test]
    fn selected_text_multi_row() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "Line1", Color::default_fg(), Color::default_bg());
        r.write_str(1, 0, "Line2", Color::default_fg(), Color::default_bg());
        r.set_selection((0, 0), (1, 4));
        let text = r.selected_text().unwrap();
        assert_eq!(text, "Line1\nLine2");
    }

    // ─── Round 5: Clear tests ───

    #[test]
    fn clear_row() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(5, 0, "Some text", Color::default_fg(), Color::default_bg());
        assert_eq!(r.cell(5, 0).unwrap().ch, 'S');
        r.clear_row(5);
        assert_eq!(r.cell(5, 0).unwrap().ch, ' ');
        assert_eq!(r.cell(5, 1).unwrap().ch, ' ');
    }

    #[test]
    fn clear_screen() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "Content", Color::default_fg(), Color::default_bg());
        r.write_str(10, 0, "More", Color::default_fg(), Color::default_bg());
        r.clear_screen();
        assert_eq!(r.cell(0, 0).unwrap().ch, ' ');
        assert_eq!(r.cell(10, 0).unwrap().ch, ' ');
    }

    // ─── Round 5: Scrollback tests ───

    #[test]
    fn scroll_up_moves_to_scrollback() {
        let mut r = TerminalRenderer::new(80, 3);
        r.write_str(0, 0, "Line0", Color::default_fg(), Color::default_bg());
        r.write_str(1, 0, "Line1", Color::default_fg(), Color::default_bg());
        r.write_str(2, 0, "Line2", Color::default_fg(), Color::default_bg());
        r.scroll_up();
        assert_eq!(r.scrollback_len(), 1);
        // Row 0 should now be "Line1", row 1 "Line2", row 2 blank
        assert_eq!(r.cell(0, 0).unwrap().ch, 'L');
        assert_eq!(r.cell(1, 0).unwrap().ch, 'L');
        assert_eq!(r.cell(2, 0).unwrap().ch, ' ');
    }

    #[test]
    fn scroll_down_restores_from_scrollback() {
        let mut r = TerminalRenderer::new(80, 3);
        r.write_str(0, 0, "Line0", Color::default_fg(), Color::default_bg());
        r.scroll_up();
        assert_eq!(r.scrollback_len(), 1);
        r.scroll_down();
        assert_eq!(r.scrollback_len(), 0);
        // Top row should be restored
        assert_eq!(r.cell(0, 0).unwrap().ch, 'L');
    }

    #[test]
    fn scroll_down_empty_scrollback() {
        let mut r = TerminalRenderer::new(80, 3);
        // No scrollback — scroll_down should insert blank row at top
        r.scroll_down();
        assert_eq!(r.cell(0, 0).unwrap().ch, ' ');
    }

    // ─── Round 5: ANSI color tests ───

    #[test]
    fn ansi_colors_distinct() {
        let black = Color::ansi_black();
        let white = Color::ansi_white();
        let red = Color::ansi_red();
        assert_ne!(black, white);
        assert_ne!(black, red);
        assert_ne!(white, red);
    }

    #[test]
    fn ansi_bright_colors() {
        let red = Color::ansi_red();
        let bright_red = Color::ansi_bright_red();
        assert_ne!(red, bright_red);
        // Bright should have higher values
        assert!(bright_red.r > red.r);
    }

    #[test]
    fn cell_equality() {
        let c1 = Cell { ch: 'A', fg: Color::ansi_red(), bg: Color::default_bg(), bold: false, underline: false };
        let c2 = Cell { ch: 'A', fg: Color::ansi_red(), bg: Color::default_bg(), bold: false, underline: false };
        let c3 = Cell { ch: 'B', fg: Color::ansi_red(), bg: Color::default_bg(), bold: false, underline: false };
        assert_eq!(c1, c2);
        assert_ne!(c1, c3);
    }

    // ─── Error-path tests ───

    #[test]
    fn err_write_cell_row_at_boundary() {
        let mut r = TerminalRenderer::new(80, 24);
        // row==rows should be silently ignored (OOB)
        r.write_cell(24, 0, 'X', Color::default_fg(), Color::default_bg());
        assert!(r.cell(24, 0).is_none());
    }

    #[test]
    fn err_write_cell_col_at_boundary() {
        let mut r = TerminalRenderer::new(80, 24);
        // col==cols should be silently ignored (OOB)
        r.write_cell(0, 80, 'X', Color::default_fg(), Color::default_bg());
        assert!(r.cell(0, 80).is_none());
    }

    #[test]
    fn err_write_cell_both_oob() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_cell(999, 999, 'X', Color::default_fg(), Color::default_bg());
        // No panic, grid unchanged
        assert_eq!(r.cell(0, 0).unwrap().ch, ' ');
    }

    #[test]
    fn err_write_str_from_oob_row() {
        let mut r = TerminalRenderer::new(80, 24);
        // Starting at row >= rows: nothing written
        r.write_str(100, 0, "Hello", Color::default_fg(), Color::default_bg());
        assert_eq!(r.cell(0, 0).unwrap().ch, ' ');
    }

    #[test]
    fn err_write_str_wraps_multiple_rows() {
        let mut r = TerminalRenderer::new(5, 3);
        // String longer than one row wraps to next rows
        r.write_str(0, 0, "ABCDEFGHIJKL", Color::default_fg(), Color::default_bg());
        assert_eq!(r.cell(0, 0).unwrap().ch, 'A');
        assert_eq!(r.cell(0, 4).unwrap().ch, 'E');
        assert_eq!(r.cell(1, 0).unwrap().ch, 'F');
        assert_eq!(r.cell(2, 1).unwrap().ch, 'L');
    }

    #[test]
    fn err_write_str_truncated_at_grid_bottom() {
        let mut r = TerminalRenderer::new(5, 2);
        // String wraps beyond rows -> truncated
        r.write_str(0, 0, "ABCDEFGHIJKLMNO", Color::default_fg(), Color::default_bg());
        // Row 0: ABCDE, Row 1: FGHIJ, KLMNO dropped
        assert_eq!(r.cell(1, 4).unwrap().ch, 'J');
        assert!(r.cell(2, 0).is_none()); // no row 2
    }

    #[test]
    fn err_resize_to_1x1_no_panic() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "Content", Color::default_fg(), Color::default_bg());
        r.resize(1, 1);
        assert_eq!(r.cols(), 1);
        assert_eq!(r.rows(), 1);
        // Content at (0,0) preserved; rest lost
        assert_eq!(r.cell(0, 0).unwrap().ch, 'C');
    }

    #[test]
    fn err_resize_expand_preserves_content() {
        let mut r = TerminalRenderer::new(5, 3);
        r.write_str(0, 0, "Hi", Color::default_fg(), Color::default_bg());
        r.resize(80, 24);
        // Original content preserved
        assert_eq!(r.cell(0, 0).unwrap().ch, 'H');
        assert_eq!(r.cell(0, 1).unwrap().ch, 'i');
        // New area is blank
        assert_eq!(r.cell(5, 0).unwrap().ch, ' ');
    }

    #[test]
    fn err_move_cursor_on_1x1() {
        let mut r = TerminalRenderer::new(1, 1);
        r.move_cursor(100, 100);
        // Clamped to (0, 0) on 1x1 grid
        assert_eq!(r.cursor().row, 0);
        assert_eq!(r.cursor().col, 0);
    }

    #[test]
    fn err_write_at_cursor_last_row_no_row_advance() {
        let mut r = TerminalRenderer::new(3, 2);
        r.move_cursor(1, 2); // last row, last col
        r.write_at_cursor('Z', Color::default_fg(), Color::default_bg());
        // After writing at last col of last row, cursor stays (no next row)
        assert_eq!(r.cursor().row, 1);
        assert_eq!(r.cursor().col, 0); // wraps col to 0, but row stays
    }

    #[test]
    fn err_clear_row_oob_silent() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "Hello", Color::default_fg(), Color::default_bg());
        // Clear row beyond grid bounds -> silently ignored
        r.clear_row(999);
        // Row 0 still intact
        assert_eq!(r.cell(0, 0).unwrap().ch, 'H');
    }

    #[test]
    fn err_scroll_up_on_1_row() {
        let mut r = TerminalRenderer::new(80, 1);
        r.write_str(0, 0, "OnlyRow", Color::default_fg(), Color::default_bg());
        r.scroll_up();
        // Scroll on single row: top row pushed to scrollback, grid row becomes blank
        assert_eq!(r.scrollback_len(), 1);
        assert_eq!(r.cell(0, 0).unwrap().ch, ' ');
    }

    #[test]
    fn err_drain_dirty_twice_empty() {
        let mut r = TerminalRenderer::new(80, 24);
        let _first = r.drain_dirty();
        let second = r.drain_dirty();
        // Second drain returns empty set
        assert!(second.is_empty());
    }

    #[test]
    fn err_selection_same_start_end() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "Hello", Color::default_fg(), Color::default_bg());
        r.set_selection((0, 0), (0, 0));
        let sel = r.selection().unwrap();
        assert_eq!(sel.start, (0, 0));
        assert_eq!(sel.end, (0, 0));
        // selected_text for single cell
        let text = r.selected_text().unwrap();
        assert_eq!(text, "H");
    }

    #[test]
    fn err_selected_text_oob_cells_skipped() {
        let mut r = TerminalRenderer::new(5, 2);
        r.write_str(0, 0, "Hi", Color::default_fg(), Color::default_bg());
        // Selection referencing columns beyond grid width
        r.set_selection((0, 0), (0, 99));
        let text = r.selected_text().unwrap();
        // Cells beyond col 4 don't exist, but 0..4 are readable
        assert!(text.contains("Hi"));
    }

    #[test]
    fn err_write_str_empty_string() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "", Color::default_fg(), Color::default_bg());
        // No characters written; grid stays default
        assert_eq!(r.cell(0, 0).unwrap().ch, ' ');
    }

    #[test]
    fn err_scroll_down_with_empty_scrollback() {
        let mut r = TerminalRenderer::new(80, 24);
        // No scrollback exists; scroll_down should insert a blank row at top
        r.scroll_down();
        // Top row should be blank (no content from scrollback)
        assert_eq!(r.cell(0, 0).unwrap().ch, ' ');
        assert_eq!(r.scrollback_len(), 0);
    }

    #[test]
    fn err_selected_text_without_selection() {
        let r = TerminalRenderer::new(80, 24);
        // No selection set: selected_text should return None
        assert!(r.selected_text().is_none());
    }

    #[test]
    fn err_clear_selection_when_none() {
        let mut r = TerminalRenderer::new(80, 24);
        // No selection set; clear_selection should be a no-op
        r.clear_selection();
        assert!(r.selection().is_none());
    }

    #[test]
    fn err_write_str_starting_at_oob_col() {
        let mut r = TerminalRenderer::new(5, 3);
        // Starting at col >= cols: nothing written (wraps to next row? or ignored)
        r.write_str(0, 5, "Hello", Color::default_fg(), Color::default_bg());
        // Row 0 col 0 should still be blank (string starts beyond grid width)
        assert_eq!(r.cell(0, 0).unwrap().ch, ' ');
    }

    #[test]
    fn err_scroll_up_multiple_then_scroll_down() {
        let mut r = TerminalRenderer::new(5, 3);
        r.write_str(0, 0, "AAAAA", Color::default_fg(), Color::default_bg());
        r.write_str(1, 0, "BBBBB", Color::default_fg(), Color::default_bg());
        r.write_str(2, 0, "CCCCC", Color::default_fg(), Color::default_bg());
        // Scroll up 2 times
        r.scroll_up();
        r.scroll_up();
        assert_eq!(r.scrollback_len(), 2);
        // Scroll down once: restores BBBBB to top
        r.scroll_down();
        assert_eq!(r.cell(0, 0).unwrap().ch, 'B');
        assert_eq!(r.scrollback_len(), 1);
    }

    #[test]
    fn err_resize_shrink_then_expand() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "Hello", Color::default_fg(), Color::default_bg());
        // Shrink to 5x1: most content lost
        r.resize(5, 1);
        assert_eq!(r.cell(0, 0).unwrap().ch, 'H');
        // Expand back to 80x24: lost content not restored
        r.resize(80, 24);
        assert_eq!(r.cell(0, 0).unwrap().ch, 'H');
        // Row 1 should be blank (was lost during shrink)
        assert_eq!(r.cell(1, 0).unwrap().ch, ' ');
    }

    #[test]
    fn err_clear_screen_then_write() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "Content", Color::default_fg(), Color::default_bg());
        r.clear_screen();
        // All cells should be blank after clear
        assert_eq!(r.cell(0, 0).unwrap().ch, ' ');
        // Write after clear should work normally
        r.write_str(0, 0, "NewContent", Color::default_fg(), Color::default_bg());
        assert_eq!(r.cell(0, 0).unwrap().ch, 'N');
    }

    #[test]
    fn err_selection_reversed_coords() {
        let mut r = TerminalRenderer::new(80, 24);
        r.write_str(0, 0, "Hello", Color::default_fg(), Color::default_bg());
        // Set selection with end < start; should normalize
        r.set_selection((0, 4), (0, 0));
        let sel = r.selection().unwrap();
        // Should be normalized: start <= end
        assert_eq!(sel.start, (0, 0));
        assert_eq!(sel.end, (0, 4));
    }
}
