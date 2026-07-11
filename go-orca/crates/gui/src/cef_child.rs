//! CEF child window management for embedding Chromium into GUI tabs.
//!
//! Creates native Windows child HWNDs that CEF can `SetAsChild` into.
//! Works with any GUI backend (egui or wxdragon) so long as the parent
//! window HWND and tab content area rect are provided.
//!
//! ## Architecture
//!
//! ```text
//! GUI Main Window (egui or wxdragon)
//!   +-- Tab Bar (egui-rendered or wxNotebook)
//!   +-- Sidebar (egui-rendered or wxTreeCtrl)
//!   +-- Content Area
//!        +-- Terminal Tab -> egui/wxDC rendered Grid
//!        +-- Browser Tab -> CEF child HWND (this module)
//!        |     +-- CEF Chromium instance (SetAsChild)
//!        +-- Desktop Tab -> screencast Canvas
//! ```

#![allow(dead_code)]

/// A native child window that CEF can embed into.
///
/// Created as a `WS_CHILD` window positioned within the parent's
/// tab content area. CEF calls `SetAsChild(child_hwnd, ...)` to
/// render its Chromium instance inside this window.
pub struct CefChildWindow {
    #[cfg(windows)]
    hwnd: windows::Win32::Foundation::HWND,
    #[cfg(windows)]
    parent: windows::Win32::Foundation::HWND,
}

/// Position and size of the content area within the parent window.
#[derive(Debug, Clone, Copy)]
pub struct ContentRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl ContentRect {
    pub fn new(x: i32, y: i32, width: i32, height: i32) -> Self {
        Self { x, y, width, height }
    }
}

impl CefChildWindow {
    /// Create a child window for CEF embedding.
    ///
    /// `parent_hwnd` — the main window handle (from egui Frame or wxFrame).
    /// `rect` — the tab content area rectangle within the parent.
    #[cfg(windows)]
    pub fn create(parent_hwnd: isize, rect: ContentRect) -> Result<Self, String> {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::WindowsAndMessaging::{
            CreateWindowExW, WS_CHILD, WS_VISIBLE, WS_EX_NOACTIVATE,
        };
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;

        let parent = HWND(parent_hwnd as *mut _);
        let hinstance = unsafe { GetModuleHandleW(None) }
            .map_err(|e| format!("GetModuleHandleW failed: {e:?}"))?;

        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_NOACTIVATE,
                windows::core::w!("STATIC"),
                windows::core::w!(""),
                WS_CHILD | WS_VISIBLE,
                rect.x,
                rect.y,
                rect.width.max(1),
                rect.height.max(1),
                parent,
                None,
                hinstance,
                None,
            )
        }.map_err(|e| format!("CreateWindowExW failed: {e:?}"))?;

        Ok(CefChildWindow { hwnd, parent })
    }

    /// Get the child HWND that CEF should call SetAsChild on.
    #[cfg(windows)]
    pub fn hwnd(&self) -> isize {
        self.hwnd.0 as isize
    }

    /// Resize and reposition the child window.
    #[cfg(windows)]
    pub fn set_rect(&self, rect: ContentRect) {
        use windows::Win32::UI::WindowsAndMessaging::{
            SetWindowPos, HWND_TOP, SWP_NOZORDER, SWP_NOACTIVATE,
        };
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                HWND_TOP,
                rect.x,
                rect.y,
                rect.width.max(1),
                rect.height.max(1),
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
    }

    /// Show the child window (e.g., when switching to a browser tab).
    #[cfg(windows)]
    pub fn show(&self) {
        use windows::Win32::UI::WindowsAndMessaging::ShowWindow;
        unsafe { let _ = ShowWindow(self.hwnd, windows::Win32::UI::WindowsAndMessaging::SW_SHOW); }
    }

    /// Hide the child window (e.g., when switching to a terminal tab).
    #[cfg(windows)]
    pub fn hide(&self) {
        use windows::Win32::UI::WindowsAndMessaging::ShowWindow;
        unsafe { let _ = ShowWindow(self.hwnd, windows::Win32::UI::WindowsAndMessaging::SW_HIDE); }
    }

    /// Destroy the child window.
    #[cfg(windows)]
    pub fn destroy(self) {
        use windows::Win32::UI::WindowsAndMessaging::DestroyWindow;
        unsafe { let _ = DestroyWindow(self.hwnd); }
    }

    // Non-Windows stubs (no CEF on Linux/macOS yet)
    #[cfg(not(windows))]
    pub fn create(_parent_hwnd: isize, _rect: ContentRect) -> Result<Self, String> {
        Err("CEF child windows only supported on Windows".into())
    }

    #[cfg(not(windows))]
    pub fn hwnd(&self) -> isize { 0 }

    #[cfg(not(windows))]
    pub fn set_rect(&self, _rect: ContentRect) {}

    #[cfg(not(windows))]
    pub fn show(&self) {}

    #[cfg(not(windows))]
    pub fn hide(&self) {}

    #[cfg(not(windows))]
    pub fn destroy(self) {}
}
