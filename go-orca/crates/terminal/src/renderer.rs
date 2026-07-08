//! Terminal renderer trait definition.
//!
//! `TerminalRenderer` defines the interface for rendering a terminal grid
//! to an output surface (e.g., wxdragon DeviceContext, test buffer).

use crate::grid::{Grid, Cell, CursorPosition};

/// Trait for rendering terminal content to an output surface.
pub trait TerminalRenderer {
    /// Render the full grid.
    fn render(&mut self, grid: &Grid);

    /// Render a single cell at the given position.
    fn render_cell(&mut self, row: usize, col: usize, cell: &Cell);

    /// Render the cursor.
    fn render_cursor(&mut self, pos: CursorPosition);

    /// Get the current cell size in pixels (width, height).
    fn cell_size(&self) -> (u32, u32);

    /// Set the font size.
    fn set_font_size(&mut self, size: f64);

    /// Get the font size.
    fn font_size(&self) -> f64;
}

/// A simple text-based renderer for testing purposes.
pub struct TextRenderer {
    cell_w: u32,
    cell_h: u32,
    font_sz: f64,
    buffer: String,
}

impl TextRenderer {
    pub fn new() -> Self {
        TextRenderer {
            cell_w: 8,
            cell_h: 16,
            font_sz: 12.0,
            buffer: String::new(),
        }
    }

    /// Get the rendered buffer contents.
    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    /// Clear the buffer.
    pub fn clear_buffer(&mut self) {
        self.buffer.clear();
    }
}

impl Default for TextRenderer {
    fn default() -> Self {
        TextRenderer::new()
    }
}

impl TerminalRenderer for TextRenderer {
    fn render(&mut self, grid: &Grid) {
        self.buffer = grid.to_string_contents();
    }

    fn render_cell(&mut self, _row: usize, _col: usize, cell: &Cell) {
        self.buffer.push(cell.ch);
    }

    fn render_cursor(&mut self, pos: CursorPosition) {
        // In text renderer, cursor is just noted
        self.buffer.push_str(&format!("[CURSOR:{}:{}] ", pos.row, pos.col));
    }

    fn cell_size(&self) -> (u32, u32) {
        (self.cell_w, self.cell_h)
    }

    fn set_font_size(&mut self, size: f64) {
        self.font_sz = size;
    }

    fn font_size(&self) -> f64 {
        self.font_sz
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_text_renderer_render() {
        let mut grid = Grid::new(3, 5);
        grid.write_char('H');
        grid.write_char('i');

        let mut renderer = TextRenderer::new();
        renderer.render(&grid);

        let buf = renderer.buffer();
        assert!(buf.contains("Hi"));
    }

    #[test]
    fn test_text_renderer_cell_size() {
        let renderer = TextRenderer::new();
        assert_eq!(renderer.cell_size(), (8, 16));
    }

    #[test]
    fn test_text_renderer_font_size() {
        let mut renderer = TextRenderer::new();
        renderer.set_font_size(14.0);
        assert_eq!(renderer.font_size(), 14.0);
    }

    #[test]
    fn test_text_renderer_render_cursor() {
        let mut renderer = TextRenderer::new();
        renderer.render_cursor(CursorPosition { row: 5, col: 10 });
        assert!(renderer.buffer().contains("5"));
        assert!(renderer.buffer().contains("10"));
    }
}
