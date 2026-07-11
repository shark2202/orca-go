//! GUI testing framework — business assertion helpers.
//!
//! Provides reusable assertions for GUI integration tests:
//! - Window properties (existence, size, visibility)
//! - Terminal content (grid text assertions)
//! - Process lifecycle (startup, stability, shutdown)
//!
//! # Architecture
//!
//! wxDragon's UIActionSimulator sends real OS-level input events:
//! ```
//! Test Process (cargo test)          GUI Process (orca gui)
//! ├── UIActionSimulator ──input──→   wxFrame
//! ├── Win32 API ←──window props──    wxNotebook
//! └── RPC ←──terminal state────      daemon
//! ```

#![allow(dead_code)]

use std::process::{Child, Command};
use std::time::Duration;

// ─── Window assertions (via Win32 API) ───

/// Check if a window with the given title exists.
#[cfg(windows)]
pub fn window_exists(title: &str) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::FindWindowW;
    let t: Vec<u16> = format!("{}\0", title).encode_utf16().collect();
    unsafe {
        FindWindowW(
            windows::core::PCWSTR(std::ptr::null()),
            windows::core::PCWSTR(t.as_ptr()),
        )
    }
    .map(|h| h.0 as isize != 0)
    .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn window_exists(_title: &str) -> bool { false }

/// Get the size of a window with the given title.
#[cfg(windows)]
pub fn window_size(title: &str) -> Option<(i32, i32)> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
    use windows::Win32::Foundation::RECT;
    let t: Vec<u16> = format!("{}\0", title).encode_utf16().collect();
    unsafe {
        let hwnd = FindWindowW(
            windows::core::PCWSTR(std::ptr::null()),
            windows::core::PCWSTR(t.as_ptr()),
        ).ok()?;
        if hwnd.0 as isize == 0 { return None; }
        let mut rect = RECT::default();
        GetWindowRect(hwnd, &mut rect).ok()?;
        Some((rect.right - rect.left, rect.bottom - rect.top))
    }
}

#[cfg(not(windows))]
pub fn window_size(_title: &str) -> Option<(i32, i32)> { None }

// ─── Process helpers ───

/// Launch `orca gui` and return the child process handle.
pub fn launch_gui() -> std::io::Result<Child> {
    // Try release first, then debug
    let base = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../target");
    let release = base.join("release/go-orca.exe");
    let debug = base.join("debug/go-orca.exe");
    let exe = if release.exists() { release } else { debug };
    Command::new(exe.canonicalize()?)
        .arg("gui")
        .spawn()
}

/// Wait for the GUI window to appear (up to `timeout_ms` milliseconds).
pub fn wait_for_window(title: &str, timeout_ms: u64) -> bool {
    let step = 100;
    for _ in 0..(timeout_ms / step) {
        if window_exists(title) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(step));
    }
    false
}

// ─── Terminal content assertions (using terminal crate) ───

/// Assert that a terminal grid contains the given text.
/// Does NOT require the GUI — tests the PTY/VTE/Grid pipeline directly.
pub fn assert_terminal_contains(grid: &terminal::grid::Grid, expected: &str) -> bool {
    let content = grid.to_string_contents();
    content.contains(expected)
}

/// Get the last N non-empty lines from a terminal grid.
pub fn terminal_last_lines(grid: &terminal::grid::Grid, n: usize) -> Vec<String> {
    let content = grid.to_string_contents();
    content
        .lines()
        .filter(|l| !l.trim().is_empty())
        .rev()
        .take(n)
        .map(String::from)
        .collect()
}

/// Assert that a terminal grid shows a shell prompt.
/// Recognizes common prompt patterns (>, $, # at end of a line).
pub fn assert_terminal_prompt(grid: &terminal::grid::Grid) -> bool {
    let content = grid.to_string_contents();
    content.lines().any(|line| {
        let trimmed = line.trim_end();
        trimmed.ends_with('>') || trimmed.ends_with('$') || trimmed.ends_with('#')
    })
}

// ─── Window metrics ───

/// Verify the main go-orca window meets size requirements.
pub fn verify_main_window() -> Result<WindowMetrics, String> {
    if !window_exists("go-orca") {
        return Err("go-orca window not found".into());
    }
    let size = window_size("go-orca").unwrap_or((0, 0));
    Ok(WindowMetrics {
        title: "go-orca".into(),
        width: size.0,
        height: size.1,
    })
}

#[derive(Debug, Clone)]
pub struct WindowMetrics {
    pub title: String,
    pub width: i32,
    pub height: i32,
}

impl WindowMetrics {
    pub fn is_valid(&self) -> bool {
        self.width >= 100 && self.height >= 100
    }
}
