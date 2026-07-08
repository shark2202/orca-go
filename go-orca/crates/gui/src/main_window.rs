//! Main window management.
//!
//! Creates the primary wxFrame with:
//! - wxNotebook for tab bar (terminal / browser / desktop tabs)
//! - wxTreeCtrl for project sidebar
//! - wxStatusBar for connection info

use thiserror::Error;

#[derive(Debug, Error)]
/// Errors that can occur during window operations.
pub enum WindowError {
    #[error("window not created")]
    NotCreated,
    #[error("window already exists")]
    AlreadyExists,
    #[error("tab not found: {0}")]
    TabNotFound(String),
}

/// Identifies a tab type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabKind {
    Terminal,
    Browser,
    Desktop,
}

/// Represents a tab in the notebook.
pub struct Tab {
    /// Unique identifier.
    pub id: String,
    /// Display title.
    pub title: String,
    /// Item kind/type.
    pub kind: TabKind,
}

/// Manages the main window and its child widgets.
///
/// In production, this wraps wxdragon frame/notebook/treectrl/statusbar.
/// For now, provides a state-machine that can be tested without a display.
pub struct MainWindow {
    created: bool,
    visible: bool,
    tabs: Vec<Tab>,
    active_tab: Option<usize>,
    sidebar_visible: bool,
    status_text: String,
}

impl MainWindow {
    /// Create a new MainWindow (not yet shown).
    pub fn new() -> Self {
        Self {
            created: false,
            visible: false,
            tabs: Vec::new(),
            active_tab: None,
            sidebar_visible: true,
            status_text: String::new(),
        }
    }

    /// Create the native window widgets.
    pub fn create(&mut self) -> Result<(), WindowError> {
        if self.created {
            return Err(WindowError::AlreadyExists);
        }
        self.created = true;
        Ok(())
    }

    /// Show the window.
    pub fn show(&mut self) -> Result<(), WindowError> {
        if !self.created {
            return Err(WindowError::NotCreated);
        }
        self.visible = true;
        Ok(())
    }

    /// Hide the window.
    pub fn hide(&mut self) -> Result<(), WindowError> {
        if !self.created {
            return Err(WindowError::NotCreated);
        }
        self.visible = false;
        Ok(())
    }

    /// Add a tab to the notebook.
    pub fn add_tab(&mut self, title: String, kind: TabKind) -> usize {
        let id = format!("tab-{}", self.tabs.len());
        let tab = Tab { id, title, kind };
        self.tabs.push(tab);
        let idx = self.tabs.len() - 1;
        if self.active_tab.is_none() {
            self.active_tab = Some(idx);
        }
        idx
    }

    /// Remove a tab by index.
    pub fn remove_tab(&mut self, idx: usize) -> Result<Tab, WindowError> {
        if idx >= self.tabs.len() {
            return Err(WindowError::TabNotFound(format!("index {idx}")));
        }
        let tab = self.tabs.remove(idx);
        // Adjust active tab
        if let Some(active) = self.active_tab {
            if self.tabs.is_empty() {
                self.active_tab = None;
            } else if active >= self.tabs.len() {
                self.active_tab = Some(self.tabs.len() - 1);
            }
        }
        Ok(tab)
    }

    /// Switch to a tab by index.
    pub fn switch_tab(&mut self, idx: usize) -> Result<(), WindowError> {
        if idx >= self.tabs.len() {
            return Err(WindowError::TabNotFound(format!("index {idx}")));
        }
        self.active_tab = Some(idx);
        Ok(())
    }

    /// Get the active tab index.
    pub fn active_tab_index(&self) -> Option<usize> {
        self.active_tab
    }

    /// Get the number of tabs.
    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    /// Whether the window is created.
    pub fn is_created(&self) -> bool {
        self.created
    }

    /// Whether the window is visible.
    pub fn is_visible(&self) -> bool {
        self.visible
    }

    /// Whether the sidebar is visible.
    pub fn sidebar_visible(&self) -> bool {
        self.sidebar_visible
    }

    /// Toggle sidebar visibility. Returns the new state.
    pub fn toggle_sidebar(&mut self) -> bool {
        self.sidebar_visible = !self.sidebar_visible;
        self.sidebar_visible
    }

    /// Get the status bar text.
    pub fn status_text(&self) -> &str {
        &self.status_text
    }

    /// Set the status bar text.
    pub fn set_status_text(&mut self, text: impl Into<String>) {
        self.status_text = text.into();
    }

    /// Get the kind of the currently active tab.
    pub fn active_tab_kind(&self) -> Option<TabKind> {
        self.active_tab.and_then(|i| self.tabs.get(i)).map(|t| t.kind)
    }

    /// Find the index of the first tab of a given kind.
    pub fn find_tab_by_kind(&self, kind: TabKind) -> Option<usize> {
        self.tabs.iter().position(|t| t.kind == kind)
    }

    /// Count tabs of a given kind.
    pub fn count_tabs_by_kind(&self, kind: TabKind) -> usize {
        self.tabs.iter().filter(|t| t.kind == kind).count()
    }
}

impl Default for MainWindow {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn main_window_new_not_created() {
        let win = MainWindow::new();
        assert!(!win.is_created());
        assert!(!win.is_visible());
    }

    #[test]
    fn main_window_create_then_show() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        win.show().unwrap();
        assert!(win.is_created());
        assert!(win.is_visible());
    }

    #[test]
    fn main_window_double_create_fails() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        assert!(matches!(win.create(), Err(WindowError::AlreadyExists)));
    }

    #[test]
    fn main_window_show_before_create_fails() {
        let mut win = MainWindow::new();
        assert!(matches!(win.show(), Err(WindowError::NotCreated)));
    }

    #[test]
    fn main_window_add_tabs() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        let i0 = win.add_tab("term1".into(), TabKind::Terminal);
        let i1 = win.add_tab("browser1".into(), TabKind::Browser);
        assert_eq!(i0, 0);
        assert_eq!(i1, 1);
        assert_eq!(win.tab_count(), 2);
        assert_eq!(win.active_tab_index(), Some(0));
    }

    #[test]
    fn main_window_switch_tab() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        win.add_tab("term1".into(), TabKind::Terminal);
        win.add_tab("browser1".into(), TabKind::Browser);
        win.switch_tab(1).unwrap();
        assert_eq!(win.active_tab_index(), Some(1));
    }

    #[test]
    fn main_window_remove_tab() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        win.add_tab("term1".into(), TabKind::Terminal);
        win.add_tab("browser1".into(), TabKind::Browser);
        let removed = win.remove_tab(0).unwrap();
        assert_eq!(removed.title, "term1");
        assert_eq!(win.tab_count(), 1);
        assert_eq!(win.active_tab_index(), Some(0)); // adjusted to 0
    }

    #[test]
    fn main_window_switch_invalid_tab() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        win.add_tab("term1".into(), TabKind::Terminal);
        let err = win.switch_tab(5).unwrap_err();
        assert!(matches!(err, WindowError::TabNotFound(_)));
    }

    // ─── R6: Sidebar / Status / Tab kind tests ───

    #[test]
    fn main_window_sidebar_default_visible() {
        let win = MainWindow::new();
        assert!(win.sidebar_visible());
    }

    #[test]
    fn main_window_toggle_sidebar() {
        let mut win = MainWindow::new();
        assert!(win.sidebar_visible());
        let new_state = win.toggle_sidebar();
        assert!(!new_state);
        assert!(!win.sidebar_visible());
        win.toggle_sidebar();
        assert!(win.sidebar_visible());
    }

    #[test]
    fn main_window_status_text_default_empty() {
        let win = MainWindow::new();
        assert_eq!(win.status_text(), "");
    }

    #[test]
    fn main_window_set_status_text() {
        let mut win = MainWindow::new();
        win.set_status_text("Connected: ssh://host");
        assert_eq!(win.status_text(), "Connected: ssh://host");
        win.set_status_text("Disconnected");
        assert_eq!(win.status_text(), "Disconnected");
    }

    #[test]
    fn main_window_active_tab_kind() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        assert_eq!(win.active_tab_kind(), None);
        win.add_tab("term1".into(), TabKind::Terminal);
        assert_eq!(win.active_tab_kind(), Some(TabKind::Terminal));
        win.add_tab("browser1".into(), TabKind::Browser);
        win.switch_tab(1).unwrap();
        assert_eq!(win.active_tab_kind(), Some(TabKind::Browser));
    }

    #[test]
    fn main_window_find_tab_by_kind() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        assert_eq!(win.find_tab_by_kind(TabKind::Terminal), None);
        win.add_tab("term1".into(), TabKind::Terminal);
        win.add_tab("browser1".into(), TabKind::Browser);
        win.add_tab("term2".into(), TabKind::Terminal);
        assert_eq!(win.find_tab_by_kind(TabKind::Terminal), Some(0));
        assert_eq!(win.find_tab_by_kind(TabKind::Browser), Some(1));
        assert_eq!(win.find_tab_by_kind(TabKind::Desktop), None);
    }

    #[test]
    fn main_window_count_tabs_by_kind() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        win.add_tab("term1".into(), TabKind::Terminal);
        win.add_tab("browser1".into(), TabKind::Browser);
        win.add_tab("term2".into(), TabKind::Terminal);
        assert_eq!(win.count_tabs_by_kind(TabKind::Terminal), 2);
        assert_eq!(win.count_tabs_by_kind(TabKind::Browser), 1);
        assert_eq!(win.count_tabs_by_kind(TabKind::Desktop), 0);
    }

    #[test]
    fn main_window_remove_all_tabs_resets_active() {
        let mut win = MainWindow::new();
        win.create().unwrap();
        win.add_tab("term1".into(), TabKind::Terminal);
        win.remove_tab(0).unwrap();
        assert_eq!(win.active_tab_index(), None);
        assert_eq!(win.active_tab_kind(), None);
    }
}
