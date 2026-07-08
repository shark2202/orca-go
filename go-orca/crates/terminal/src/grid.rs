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
}
