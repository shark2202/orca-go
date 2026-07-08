//! Character grid for terminal rendering.
//!
//! `Grid` stores the visible terminal content as a 2D array of `Cell`s,
//! supporting scroll regions, cursor positioning, and resize.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Terminal color (24-bit RGB).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl Color {
    pub const BLACK: Color = Color { r: 0, g: 0, b: 0 };
    pub const WHITE: Color = Color { r: 255, g: 255, b: 255 };
    pub const DEFAULT: Color = Color { r: 0, g: 0, b: 0 };
}

/// Cell attribute flags (bold, underline, italic, etc.).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct AttrFlags {
    pub bold: bool,
    pub underline: bool,
    pub italic: bool,
    pub reverse: bool,
    pub blink: bool,
    pub hidden: bool,
    pub strikethrough: bool,
}

/// A single cell in the character grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cell {
    pub ch: char,
    pub fg: Color,
    pub bg: Color,
    pub attrs: AttrFlags,
}

impl Default for Cell {
    fn default() -> Self {
        Cell {
            ch: ' ',
            fg: Color::DEFAULT,
            bg: Color::DEFAULT,
            attrs: AttrFlags::default(),
        }
    }
}

impl Cell {
    /// Create a cell with a character and default colors/attributes.
    pub fn new(ch: char) -> Self {
        Cell {
            ch,
            ..Cell::default()
        }
    }

    /// Create a cell with character and colors.
    pub fn with_colors(ch: char, fg: Color, bg: Color) -> Self {
        Cell {
            ch,
            fg,
            bg,
            attrs: AttrFlags::default(),
        }
    }
}

/// Dirty region tracking for efficient rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DirtyRegion {
    pub start_row: usize,
    pub end_row: usize,
    pub start_col: usize,
    pub end_col: usize,
}

impl DirtyRegion {
    pub fn new() -> Self {
        DirtyRegion { start_row: usize::MAX, end_row: 0, start_col: usize::MAX, end_col: 0 }
    }
    pub fn is_empty(&self) -> bool {
        self.start_row > self.end_row
    }
    pub fn mark(&mut self, row: usize, col: usize) {
        self.start_row = self.start_row.min(row);
        self.end_row = self.end_row.max(row);
        self.start_col = self.start_col.min(col);
        self.end_col = self.end_col.max(col);
    }
}

/// Cursor position in the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CursorPosition {
    pub row: usize,
    pub col: usize,
}

/// The character grid backing the terminal display.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Grid {
    cells: Vec<Vec<Cell>>,
    rows: usize,
    cols: usize,
    cursor: CursorPosition,
    scroll_top: usize,
    scroll_bottom: usize,
}

impl Grid {
    /// Create a new grid with the given dimensions.
    pub fn new(rows: usize, cols: usize) -> Self {
        let cells = vec![vec![Cell::default(); cols]; rows];
        Grid {
            cells,
            rows,
            cols,
            cursor: CursorPosition::default(),
            scroll_top: 0,
            scroll_bottom: rows.saturating_sub(1),
        }
    }

    /// Get grid dimensions.
    pub fn size(&self) -> (usize, usize) {
        (self.rows, self.cols)
    }

    /// Get a cell at (row, col). Returns None if out of bounds.
    pub fn get(&self, row: usize, col: usize) -> Option<&Cell> {
        self.cells.get(row).and_then(|r| r.get(col))
    }

    /// Get a mutable cell at (row, col). Returns None if out of bounds.
    pub fn get_mut(&mut self, row: usize, col: usize) -> Option<&mut Cell> {
        self.cells.get_mut(row).and_then(|r| r.get_mut(col))
    }

    /// Write a character at the cursor position and advance cursor.
    pub fn write_char(&mut self, ch: char) {
        if self.cursor.row < self.rows && self.cursor.col < self.cols {
            self.cells[self.cursor.row][self.cursor.col] = Cell::new(ch);
            self.cursor.col += 1;
            if self.cursor.col >= self.cols {
                self.cursor.col = 0;
                self.newline();
            }
        }
    }

    /// Move cursor to next line, scrolling if at bottom.
    pub fn newline(&mut self) {
        if self.cursor.row < self.rows - 1 {
            self.cursor.row += 1;
        } else {
            self.scroll_up(1);
        }
        self.cursor.col = 0;
    }

    /// Scroll the grid up by n lines (new blank lines at bottom).
    pub fn scroll_up(&mut self, n: usize) {
        for _ in 0..n {
            self.cells.remove(0);
            self.cells.push(vec![Cell::default(); self.cols]);
        }
    }

    /// Resize the grid. Preserves content that fits in the new size.
    pub fn resize(&mut self, new_rows: usize, new_cols: usize) {
        let mut new_cells = vec![vec![Cell::default(); new_cols]; new_rows];
        let copy_rows = self.rows.min(new_rows);
        let copy_cols = self.cols.min(new_cols);
        for r in 0..copy_rows {
            for c in 0..copy_cols {
                new_cells[r][c] = self.cells[r][c].clone();
            }
        }
        self.cells = new_cells;
        self.rows = new_rows;
        self.cols = new_cols;
        self.scroll_bottom = new_rows.saturating_sub(1);
        if self.cursor.row >= new_rows {
            self.cursor.row = new_rows.saturating_sub(1);
        }
        if self.cursor.col >= new_cols {
            self.cursor.col = new_cols.saturating_sub(1);
        }
    }

    /// Get the cursor position.
    pub fn cursor(&self) -> CursorPosition {
        self.cursor
    }

    /// Set the cursor position.
    pub fn set_cursor(&mut self, pos: CursorPosition) {
        self.cursor = pos;
        // Clamp to grid bounds
        self.cursor.row = self.cursor.row.min(self.rows.saturating_sub(1));
        self.cursor.col = self.cursor.col.min(self.cols.saturating_sub(1));
    }

    /// Clear the entire grid.
    pub fn clear(&mut self) {
        for row in &mut self.cells {
            for cell in row.iter_mut() {
                *cell = Cell::default();
            }
        }
        self.cursor = CursorPosition::default();
    }

    /// Get scroll region (top, bottom).
    pub fn scroll_region(&self) -> (usize, usize) {
        (self.scroll_top, self.scroll_bottom)
    }

    /// Set scroll region.
    pub fn set_scroll_region(&mut self, top: usize, bottom: usize) {
        self.scroll_top = top.min(self.rows.saturating_sub(1));
        self.scroll_bottom = bottom.min(self.rows.saturating_sub(1));
    }

    /// Render the grid as a string (for debugging/testing).
    pub fn to_string_contents(&self) -> String {
        let mut s = String::new();
        for row in &self.cells {
            for cell in row {
                s.push(cell.ch);
            }
            s.push('\n');
        }
        s
    }
}

impl fmt::Display for Grid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_string_contents())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_grid_new() {
        let grid = Grid::new(24, 80);
        assert_eq!(grid.size(), (24, 80));
        assert_eq!(grid.cursor(), CursorPosition::default());
    }

    #[test]
    fn test_write_char() {
        let mut grid = Grid::new(5, 10);
        grid.write_char('H');
        grid.write_char('i');
        assert_eq!(grid.get(0, 0).unwrap().ch, 'H');
        assert_eq!(grid.get(0, 1).unwrap().ch, 'i');
        assert_eq!(grid.cursor().col, 2);
    }

    #[test]
    fn test_newline_and_scroll() {
        let mut grid = Grid::new(3, 5);
        // Fill first row
        for ch in "ABCDE".chars() {
            grid.write_char(ch);
        }
        // Writing 'E' at col 4 should wrap to next line
        assert_eq!(grid.cursor().row, 1);
        assert_eq!(grid.cursor().col, 0);
    }

    #[test]
    fn test_resize() {
        let mut grid = Grid::new(24, 80);
        grid.write_char('X');
        grid.resize(30, 120);
        assert_eq!(grid.size(), (30, 120));
        // Content should be preserved
        assert_eq!(grid.get(0, 0).unwrap().ch, 'X');
    }

    #[test]
    fn test_resize_shrink() {
        let mut grid = Grid::new(24, 80);
        grid.write_char('X');
        grid.resize(10, 40);
        assert_eq!(grid.size(), (10, 40));
        assert_eq!(grid.get(0, 0).unwrap().ch, 'X');
    }

    #[test]
    fn test_clear() {
        let mut grid = Grid::new(5, 10);
        grid.write_char('A');
        grid.clear();
        assert_eq!(grid.get(0, 0).unwrap().ch, ' ');
        assert_eq!(grid.cursor(), CursorPosition::default());
    }

    #[test]
    fn test_scroll_up() {
        let mut grid = Grid::new(3, 5);
        grid.write_char('A');
        grid.set_cursor(CursorPosition { row: 1, col: 0 });
        grid.write_char('B');
        grid.scroll_up(1);
        // Row 0 (was 'A') should be gone, row 0 is now 'B'
        assert_eq!(grid.get(0, 0).unwrap().ch, 'B');
        // Row 1 should be blank
        assert_eq!(grid.get(1, 0).unwrap().ch, ' ');
    }

    #[test]
    fn test_set_cursor_clamped() {
        let mut grid = Grid::new(5, 10);
        grid.set_cursor(CursorPosition { row: 100, col: 100 });
        assert_eq!(grid.cursor().row, 4);
        assert_eq!(grid.cursor().col, 9);
    }

    #[test]
    fn test_cell_default() {
        let cell = Cell::default();
        assert_eq!(cell.ch, ' ');
        assert_eq!(cell.fg, Color::DEFAULT);
        assert_eq!(cell.bg, Color::DEFAULT);
    }

    #[test]
    fn test_scroll_region() {
        let mut grid = Grid::new(24, 80);
        grid.set_scroll_region(5, 20);
        assert_eq!(grid.scroll_region(), (5, 20));
    }

    // ── Edge-case tests ──

    #[test]
    fn test_edge_grid_empty_get_returns_none() {
        // Accessing any cell on an empty (0×0) grid should return None
        let grid = Grid::new(0, 0);
        assert!(grid.get(0, 0).is_none());
    }

    #[test]
    fn test_edge_grid_resize_to_minimum_boundary() {
        // Resizing to 1×1 should keep cursor clamped and not panic
        let mut grid = Grid::new(24, 80);
        grid.resize(1, 1);
        assert_eq!(grid.size(), (1, 1));
        assert_eq!(grid.cursor().row, 0);
        assert_eq!(grid.cursor().col, 0);
        // Cell at (0,0) should be accessible
        assert!(grid.get(0, 0).is_some());
    }

    #[test]
    fn test_edge_grid_set_cursor_clamps_to_bounds() {
        // Setting cursor beyond grid bounds should clamp
        let mut grid = Grid::new(5, 10);
        grid.set_cursor(CursorPosition { row: 100, col: 200 });
        assert!(grid.cursor().row < 5);
        assert!(grid.cursor().col < 10);
    }

    #[test]
    fn test_edge_grid_write_at_last_cell() {
        // Writing at the very last cell position should not panic.
        // After write_char, cursor wraps and may scroll, so verify
        // the write didn't panic rather than checking the cell (which
        // may have scrolled away).
        let mut grid = Grid::new(3, 5);
        grid.set_cursor(CursorPosition { row: 1, col: 4 });
        grid.write_char('Z');
        // Cell at (1,4) should have 'Z' (row 1 is not the bottom row, no scroll)
        assert_eq!(grid.get(1, 4).unwrap().ch, 'Z');
    }

    // ── Error-path tests (Task #82) ──

    #[test]
    fn test_err_grid_new_zero_dims() {
        // Grid with zero dimensions should not panic
        let grid = Grid::new(0, 0);
        assert_eq!(grid.size(), (0, 0));
        assert!(grid.get(0, 0).is_none());
    }

    #[test]
    fn test_err_grid_scroll_up_exceeds_rows() {
        // Scrolling up by more than row count should not panic
        let mut grid = Grid::new(3, 5);
        grid.write_char('A');
        grid.scroll_up(10); // scroll more than rows
        // Grid should still be valid
        assert_eq!(grid.size(), (3, 5));
    }

    #[test]
    fn test_err_grid_set_scroll_region_inverted() {
        // Setting scroll region with bottom < top should still work (clamped)
        let mut grid = Grid::new(24, 80);
        grid.set_scroll_region(20, 5); // inverted
        let (top, bottom) = grid.scroll_region();
        // Both should be clamped to valid range
        assert!(top < 24);
        assert!(bottom < 24);
    }

    #[test]
    fn test_err_grid_set_scroll_region_out_of_bounds() {
        // Scroll region values beyond grid size should be clamped
        let mut grid = Grid::new(10, 20);
        grid.set_scroll_region(100, 200);
        let (top, bottom) = grid.scroll_region();
        assert!(top < 10);
        assert!(bottom < 10);
    }

    #[test]
    fn test_err_grid_write_char_on_1x1() {
        // Writing on a 1x1 grid: write wraps immediately and scrolls
        let mut grid = Grid::new(1, 1);
        grid.write_char('X');
        // After write, cursor wraps (col=0) and scroll may occur
        assert_eq!(grid.size(), (1, 1));
        // Cell content may have scrolled away, but no panic
    }

    #[test]
    fn test_err_grid_resize_from_zero() {
        // Resize from 0x0 to normal should work
        let mut grid = Grid::new(0, 0);
        grid.resize(10, 20);
        assert_eq!(grid.size(), (10, 20));
        // Should be able to write after resize
        grid.write_char('A');
        assert_eq!(grid.get(0, 0).unwrap().ch, 'A');
    }

    #[test]
    fn test_err_grid_get_out_of_bounds() {
        // get() with out-of-bounds coordinates should return None
        let grid = Grid::new(5, 10);
        assert!(grid.get(5, 0).is_none());  // row out of bounds
        assert!(grid.get(0, 10).is_none()); // col out of bounds
        assert!(grid.get(100, 100).is_none()); // both out of bounds
    }

    #[test]
    fn test_err_grid_multiple_consecutive_scrolls() {
        // Many consecutive scrolls should not corrupt grid
        let mut grid = Grid::new(5, 10);
        grid.write_char('A');
        for _ in 0..20 {
            grid.scroll_up(1);
        }
        assert_eq!(grid.size(), (5, 10));
        // All cells should be default after excessive scrolling
        assert_eq!(grid.get(0, 0).unwrap().ch, ' ');
    }

    #[test]
    fn test_err_grid_clear_then_write() {
        // Clear grid then write should work correctly
        let mut grid = Grid::new(5, 10);
        grid.write_char('A');
        grid.write_char('B');
        grid.clear();
        assert_eq!(grid.get(0, 0).unwrap().ch, ' ');
        assert_eq!(grid.cursor(), CursorPosition::default());
        // Write after clear
        grid.write_char('X');
        assert_eq!(grid.get(0, 0).unwrap().ch, 'X');
    }

    #[test]
    fn test_err_grid_set_cursor_out_of_bounds() {
        // set_cursor should clamp to grid bounds
        let mut grid = Grid::new(5, 10);
        grid.set_cursor(CursorPosition { row: 100, col: 200 });
        assert_eq!(grid.cursor().row, 4); // clamped to rows-1
        assert_eq!(grid.cursor().col, 9); // clamped to cols-1
    }

    #[test]
    fn test_err_grid_set_cursor_exact_bounds() {
        // set_cursor at exact max should be valid
        let mut grid = Grid::new(5, 10);
        grid.set_cursor(CursorPosition { row: 4, col: 9 });
        assert_eq!(grid.cursor().row, 4);
        assert_eq!(grid.cursor().col, 9);
    }

    #[test]
    fn test_err_grid_get_mut_out_of_bounds() {
        // get_mut on out-of-bounds should return None
        let mut grid = Grid::new(5, 10);
        assert!(grid.get_mut(5, 0).is_none());
        assert!(grid.get_mut(0, 10).is_none());
        assert!(grid.get_mut(100, 100).is_none());
    }

    #[test]
    fn test_err_grid_get_mut_valid() {
        // get_mut on valid position should work
        let mut grid = Grid::new(5, 10);
        grid.get_mut(0, 0).unwrap().ch = 'Z';
        assert_eq!(grid.get(0, 0).unwrap().ch, 'Z');
    }

    #[test]
    fn test_err_grid_scroll_up_more_than_rows() {
        // scroll_up with n > rows should not panic
        let mut grid = Grid::new(3, 5);
        grid.write_char('A');
        grid.scroll_up(10); // more than rows
        assert_eq!(grid.size(), (3, 5));
        // All cells should be default after scrolling all content away
        assert_eq!(grid.get(0, 0).unwrap().ch, ' ');
    }

    #[test]
    fn test_err_grid_scroll_region_set_out_of_bounds() {
        // set_scroll_region with out-of-bounds should clamp
        let mut grid = Grid::new(5, 10);
        grid.set_scroll_region(0, 100); // bottom > rows
        let (top, bottom) = grid.scroll_region();
        assert_eq!(top, 0);
        assert_eq!(bottom, 4); // clamped to rows-1
    }

    #[test]
    fn test_err_grid_scroll_region_set_top_out_of_bounds() {
        // set_scroll_region with top > rows should clamp
        let mut grid = Grid::new(5, 10);
        grid.set_scroll_region(100, 100);
        let (top, bottom) = grid.scroll_region();
        assert_eq!(top, 4); // clamped to rows-1
        assert_eq!(bottom, 4);
    }

    #[test]
    fn test_err_grid_resize_cursor_clamp() {
        // Resize smaller should clamp cursor position
        let mut grid = Grid::new(24, 80);
        grid.set_cursor(CursorPosition { row: 20, col: 70 });
        grid.resize(10, 40);
        assert!(grid.cursor().row < 10);
        assert!(grid.cursor().col < 40);
    }

    #[test]
    fn test_err_grid_resize_to_1x1() {
        // Resize to 1x1 should not panic
        let mut grid = Grid::new(24, 80);
        grid.write_char('X');
        grid.resize(1, 1);
        assert_eq!(grid.size(), (1, 1));
        assert_eq!(grid.get(0, 0).unwrap().ch, 'X');
    }

    #[test]
    fn test_err_grid_newline_not_at_bottom() {
        // newline when not at bottom should just move cursor down
        let mut grid = Grid::new(5, 10);
        grid.write_char('A');
        grid.newline();
        assert_eq!(grid.cursor().row, 1);
        assert_eq!(grid.cursor().col, 0);
    }

    #[test]
    fn test_err_grid_newline_at_bottom_scrolls() {
        // newline at bottom row should scroll
        let mut grid = Grid::new(3, 5);
        // Fill all 3 rows
        for ch in "ABCDE".chars() { grid.write_char(ch); } // row 0, wraps to row 1
        for ch in "FGHIJ".chars() { grid.write_char(ch); } // row 1, wraps to row 2
        for ch in "KLMNO".chars() { grid.write_char(ch); } // row 2, writing O triggers wrap→scroll
        // After writing O, scroll already happened once: row0=FGHIJ, row1=KLMNO, row2=blank
        // Now newline at bottom scrolls again
        grid.newline();
        assert_eq!(grid.cursor().row, 2); // still at bottom
        // Row 0 should now be KLMNO (from second scroll)
        assert_eq!(grid.get(0, 0).unwrap().ch, 'K');
    }

    #[test]
    fn test_err_grid_write_char_wraps_multiple_lines() {
        // Writing chars that wrap across multiple lines
        let mut grid = Grid::new(3, 3);
        for ch in "ABCDEFGHI".chars() {
            grid.write_char(ch);
        }
        // After writing 9 chars in 3x3 grid, writing 'I' at (2,2) triggers
        // cursor advance to col 3 → wrap at bottom → scroll
        // Before scroll: row0=ABC, row1=DEF, row2=GHI
        // After scroll: row0=DEF, row1=GHI, row2=blank
        assert_eq!(grid.get(0, 0).unwrap().ch, 'D');
        assert_eq!(grid.get(0, 2).unwrap().ch, 'F');
        assert_eq!(grid.get(1, 0).unwrap().ch, 'G');
        assert_eq!(grid.get(1, 2).unwrap().ch, 'I');
    }

    #[test]
    fn test_err_grid_1x1_edge_case() {
        // 1x1 grid edge case: writing a char immediately triggers wrap+scroll
        // because cursor advances to col 1 which >= cols(1)
        let mut grid = Grid::new(1, 1);
        grid.write_char('X');
        // After write_char('X'): X placed at (0,0), cursor moves to col 1,
        // which triggers wrap→newline at bottom→scroll, clearing the row
        assert_eq!(grid.size(), (1, 1));
        // Writing another char should work without panic
        grid.write_char('Y');
        assert_eq!(grid.size(), (1, 1));
    }

    #[test]
    fn test_err_grid_to_string_contents() {
        // to_string_contents should produce correct output
        let mut grid = Grid::new(2, 3);
        grid.write_char('A');
        grid.write_char('B');
        let s = grid.to_string_contents();
        assert!(s.contains("AB"));
    }

    #[test]
    fn test_err_grid_display_trait() {
        // Display trait should work
        let grid = Grid::new(1, 3);
        let s = format!("{}", grid);
        assert!(!s.is_empty());
    }

    #[test]
    fn test_err_cell_with_colors() {
        // Cell::with_colors should set fg and bg
        let cell = Cell::with_colors('X', Color::WHITE, Color::BLACK);
        assert_eq!(cell.ch, 'X');
        assert_eq!(cell.fg, Color::WHITE);
        assert_eq!(cell.bg, Color::BLACK);
    }

    #[test]
    fn test_err_cell_new_vs_default() {
        // Cell::new should have char but default colors
        let cell = Cell::new('Z');
        assert_eq!(cell.ch, 'Z');
        assert_eq!(cell.fg, Color::DEFAULT);
        assert_eq!(cell.bg, Color::DEFAULT);
        let default = Cell::default();
        assert_eq!(default.ch, ' ');
    }

    #[test]
    fn test_err_color_constants() {
        // Color constants should have correct values
        assert_eq!(Color::BLACK, Color { r: 0, g: 0, b: 0 });
        assert_eq!(Color::WHITE, Color { r: 255, g: 255, b: 255 });
        assert_eq!(Color::DEFAULT, Color { r: 0, g: 0, b: 0 });
    }

    #[test]
    fn test_err_attr_flags_default() {
        // AttrFlags default should be all false
        let flags = AttrFlags::default();
        assert!(!flags.bold);
        assert!(!flags.underline);
        assert!(!flags.italic);
        assert!(!flags.reverse);
        assert!(!flags.blink);
        assert!(!flags.hidden);
        assert!(!flags.strikethrough);
    }

    #[test]
    fn test_err_dirty_region_new_and_empty() {
        // DirtyRegion::new() should be empty
        let dr = DirtyRegion::new();
        assert!(dr.is_empty());
    }

    #[test]
    fn test_err_dirty_region_mark() {
        // DirtyRegion::mark should update bounds
        let mut dr = DirtyRegion::new();
        dr.mark(2, 3);
        assert!(!dr.is_empty());
        assert_eq!(dr.start_row, 2);
        assert_eq!(dr.end_row, 2);
        assert_eq!(dr.start_col, 3);
        assert_eq!(dr.end_col, 3);
        dr.mark(5, 1);
        assert_eq!(dr.start_row, 2);
        assert_eq!(dr.end_row, 5);
        assert_eq!(dr.start_col, 1);
        assert_eq!(dr.end_col, 3);
    }

    #[test]
    fn test_err_grid_resize_preserves_content() {
        // Resize larger should preserve existing content
        let mut grid = Grid::new(2, 3);
        grid.write_char('A');
        grid.write_char('B');
        grid.resize(4, 6);
        assert_eq!(grid.get(0, 0).unwrap().ch, 'A');
        assert_eq!(grid.get(0, 1).unwrap().ch, 'B');
        // New cells should be default
        assert_eq!(grid.get(3, 5).unwrap().ch, ' ');
    }

    #[test]
    fn test_err_grid_scroll_up_zero() {
        // scroll_up(0) should be a no-op
        let mut grid = Grid::new(3, 5);
        grid.write_char('A');
        grid.scroll_up(0);
        assert_eq!(grid.get(0, 0).unwrap().ch, 'A');
    }
}
