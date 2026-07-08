//! Tab trait and implementations for terminal, browser, and desktop tabs.
//!
//! Round 4: Added TabManager for managing a collection of tabs.

use thiserror::Error;

#[derive(Debug, Error)]
/// Errors that can occur during tab operations.
pub enum TabError {
    #[error("tab already closed")]
    AlreadyClosed,
    #[error("tab not active")]
    NotActive,
    #[error("tab not found: {0}")]
    NotFound(String),
    #[error("no active tab")]
    NoActiveTab,
    #[error("maximum tab count reached")]
    MaxTabs,
}

/// Common interface for all tab types.
pub trait Tab {
    fn title(&self) -> &str;
    fn is_active(&self) -> bool;
    fn activate(&mut self);
    fn deactivate(&mut self);
    fn close(&mut self) -> Result<(), TabError>;
    fn is_closed(&self) -> bool;
    fn kind(&self) -> TabKind;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
/// Kind of tab (terminal, browser, desktop).
pub enum TabKind {
    Terminal,
    Browser,
    Desktop,
}

/// A terminal emulator tab.
pub struct TerminalTab {
    title: String,
    active: bool,
    closed: bool,
    grid_size: (usize, usize),
}

impl TerminalTab {
    /// Create a new instance with default values.
    pub fn new(title: String, cols: usize, rows: usize) -> Self {
        Self { title, active: false, closed: false, grid_size: (cols, rows) }
    }
    /// Return the terminal grid size as `(cols, rows)`.
    pub fn grid_size(&self) -> (usize, usize) { self.grid_size }
    /// Resize the terminal grid.
    pub fn resize_grid(&mut self, cols: usize, rows: usize) { self.grid_size = (cols, rows); }
}

impl Tab for TerminalTab {
    fn title(&self) -> &str { &self.title }
    fn is_active(&self) -> bool { self.active }
    fn activate(&mut self) { self.active = true; }
    fn deactivate(&mut self) { self.active = false; }
    fn close(&mut self) -> Result<(), TabError> {
        if self.closed { return Err(TabError::AlreadyClosed); }
        self.closed = true; self.active = false; Ok(())
    }
    fn is_closed(&self) -> bool { self.closed }
    fn kind(&self) -> TabKind { TabKind::Terminal }
}

/// A browser tab displaying a web page.
pub struct BrowserTab {
    title: String,
    active: bool,
    closed: bool,
    url: String,
}

impl BrowserTab {
    /// Create a new instance with default values.
    pub fn new(title: String, url: String) -> Self {
        Self { title, active: false, closed: false, url }
    }
    /// Return the current URL.
    pub fn url(&self) -> &str { &self.url }
    /// Navigate to a new URL.
    pub fn navigate(&mut self, url: String) { self.url = url; }
}

impl Tab for BrowserTab {
    fn title(&self) -> &str { &self.title }
    fn is_active(&self) -> bool { self.active }
    fn activate(&mut self) { self.active = true; }
    fn deactivate(&mut self) { self.active = false; }
    fn close(&mut self) -> Result<(), TabError> {
        if self.closed { return Err(TabError::AlreadyClosed); }
        self.closed = true; self.active = false; Ok(())
    }
    fn is_closed(&self) -> bool { self.closed }
    fn kind(&self) -> TabKind { TabKind::Browser }
}

/// A desktop automation tab.
pub struct DesktopTab {
    title: String,
    active: bool,
    closed: bool,
    connected: bool,
}

impl DesktopTab {
    /// Create a new instance with default values.
    pub fn new(title: String) -> Self {
        Self { title, active: false, closed: false, connected: false }
    }
    /// Establish the connection.
    pub fn connect(&mut self) { self.connected = true; }
    /// Close the connection.
    pub fn disconnect(&mut self) { self.connected = false; }
    /// Check whether the connection is active.
    pub fn is_connected(&self) -> bool { self.connected }
}

impl Tab for DesktopTab {
    fn title(&self) -> &str { &self.title }
    fn is_active(&self) -> bool { self.active }
    fn activate(&mut self) { self.active = true; }
    fn deactivate(&mut self) { self.active = false; }
    fn close(&mut self) -> Result<(), TabError> {
        if self.closed { return Err(TabError::AlreadyClosed); }
        self.closed = true; self.active = false; self.connected = false; Ok(())
    }
    fn is_closed(&self) -> bool { self.closed }
    fn kind(&self) -> TabKind { TabKind::Desktop }
}

// ─── TabManager ──────────────────────────────────────────

/// Manages open tabs and tab switching.
pub struct TabManager {
    tabs: Vec<Box<dyn Tab>>,
    active_index: Option<usize>,
    max_tabs: Option<usize>,
}

impl TabManager {
    /// Create a new instance with default values.
    pub fn new() -> Self {
        Self { tabs: Vec::new(), active_index: None, max_tabs: None }
    }

    /// Set the maximum number of open tabs.
    pub fn with_max_tabs(max: usize) -> Self {
        Self { tabs: Vec::new(), active_index: None, max_tabs: Some(max) }
    }

    /// Add a tab, returning its index.
    pub fn add(&mut self, tab: Box<dyn Tab>) -> Result<usize, TabError> {
        if let Some(max) = self.max_tabs {
            if self.tabs.len() >= max { return Err(TabError::MaxTabs); }
        }
        let idx = self.tabs.len();
        let is_first = idx == 0;
        self.tabs.push(tab);
        if is_first {
            self.tabs[0].activate();
            self.active_index = Some(0);
        }
        Ok(idx)
    }

    /// Return the number of open tabs.
    pub fn open_count(&self) -> usize {
        self.tabs.iter().filter(|t| !t.is_closed()).count()
    }

    /// Total count.
    pub fn total_count(&self) -> usize { self.tabs.len() }

    /// Active index.
    pub fn active_index(&self) -> Option<usize> { self.active_index }

    /// Switch to.
    pub fn switch_to(&mut self, index: usize) -> Result<(), TabError> {
        if index >= self.tabs.len() {
            return Err(TabError::NotFound(format!("index {index}")));
        }
        if self.tabs[index].is_closed() {
            return Err(TabError::NotFound(format!("tab at index {index} is closed")));
        }
        if let Some(cur) = self.active_index { self.tabs[cur].deactivate(); }
        self.tabs[index].activate();
        self.active_index = Some(index);
        Ok(())
    }

    /// Close at.
    pub fn close_at(&mut self, index: usize) -> Result<(), TabError> {
        if index >= self.tabs.len() {
            return Err(TabError::NotFound(format!("index {index}")));
        }
        self.tabs[index].close()?;
        if self.active_index == Some(index) {
            self.active_index = self.find_next_open(index);
            if let Some(ni) = self.active_index { self.tabs[ni].activate(); }
        }
        Ok(())
    }

    /// Close active.
    pub fn close_active(&mut self) -> Result<(), TabError> {
        let idx = self.active_index.ok_or(TabError::NoActiveTab)?;
        self.close_at(idx)
    }

    fn find_next_open(&self, after: usize) -> Option<usize> {
        for i in (after + 1)..self.tabs.len() {
            if !self.tabs[i].is_closed() { return Some(i); }
        }
        for i in (0..after).rev() {
            if !self.tabs[i].is_closed() { return Some(i); }
        }
        None
    }

    /// Active.
    pub fn active(&self) -> Option<&dyn Tab> {
        self.active_index.map(|i| self.tabs[i].as_ref())
    }

    /// Get.
    pub fn get(&self, index: usize) -> Option<&dyn Tab> {
        self.tabs.get(index).map(|t| t.as_ref())
    }

    /// Open titles.
    pub fn open_titles(&self) -> Vec<String> {
        self.tabs.iter().filter(|t| !t.is_closed()).map(|t| t.title().to_string()).collect()
    }

    /// Count by kind.
    pub fn count_by_kind(&self, kind: TabKind) -> usize {
        self.tabs.iter().filter(|t| !t.is_closed() && t.kind() == kind).count()
    }

    /// Purge closed.
    pub fn purge_closed(&mut self) -> Option<usize> {
        let active_title = self.active_index.and_then(|i| {
            if !self.tabs[i].is_closed() { Some(self.tabs[i].title().to_string()) } else { None }
        });
        self.tabs.retain(|t| !t.is_closed());
        self.active_index = active_title.and_then(|title| {
            self.tabs.iter().position(|t| t.title() == title)
        });
        self.active_index
    }
}

impl Default for TabManager {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_tab_lifecycle() {
        let mut tab = TerminalTab::new("term1".into(), 80, 24);
        assert_eq!(tab.title(), "term1");
        assert_eq!(tab.grid_size(), (80, 24));
        assert!(!tab.is_active());
        assert_eq!(tab.kind(), TabKind::Terminal);
        tab.activate(); assert!(tab.is_active());
        tab.resize_grid(120, 40); assert_eq!(tab.grid_size(), (120, 40));
        tab.close().unwrap(); assert!(tab.is_closed());
    }

    #[test]
    fn terminal_tab_double_close() {
        let mut tab = TerminalTab::new("t".into(), 80, 24);
        tab.close().unwrap();
        assert!(matches!(tab.close(), Err(TabError::AlreadyClosed)));
    }

    #[test]
    fn browser_tab_navigate() {
        let mut tab = BrowserTab::new("web".into(), "https://example.com".into());
        assert_eq!(tab.url(), "https://example.com");
        assert_eq!(tab.kind(), TabKind::Browser);
        tab.navigate("https://orca.dev".into());
        assert_eq!(tab.url(), "https://orca.dev");
        tab.activate(); assert!(tab.is_active());
        tab.close().unwrap(); assert!(tab.is_closed());
    }

    #[test]
    fn browser_tab_close() {
        let mut tab = BrowserTab::new("b".into(), "about:blank".into());
        tab.close().unwrap();
        assert!(matches!(tab.close(), Err(TabError::AlreadyClosed)));
    }

    #[test]
    fn desktop_tab_connect_disconnect() {
        let mut tab = DesktopTab::new("remote".into());
        assert!(!tab.is_connected());
        assert_eq!(tab.kind(), TabKind::Desktop);
        tab.connect(); assert!(tab.is_connected());
        tab.disconnect(); assert!(!tab.is_connected());
        tab.close().unwrap(); assert!(!tab.is_connected());
    }

    #[test]
    fn desktop_tab_close() {
        let mut tab = DesktopTab::new("d".into());
        tab.close().unwrap();
        assert!(matches!(tab.close(), Err(TabError::AlreadyClosed)));
    }

    // ── TabManager ──

    #[test]
    fn manager_add_first_tab_active() {
        let mut mgr = TabManager::new();
        let idx = mgr.add(Box::new(TerminalTab::new("term".into(), 80, 24))).unwrap();
        assert_eq!(idx, 0);
        assert_eq!(mgr.active_index(), Some(0));
        assert!(mgr.active().unwrap().is_active());
    }

    #[test]
    fn manager_add_multiple_tabs() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        mgr.add(Box::new(DesktopTab::new("d1".into()))).unwrap();
        assert_eq!(mgr.total_count(), 3);
        assert_eq!(mgr.open_count(), 3);
        assert_eq!(mgr.active_index(), Some(0));
    }

    #[test]
    fn manager_switch_tab() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        mgr.switch_to(1).unwrap();
        assert_eq!(mgr.active_index(), Some(1));
        assert!(mgr.get(1).unwrap().is_active());
        assert!(!mgr.get(0).unwrap().is_active());
    }

    #[test]
    fn manager_switch_out_of_bounds() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        assert!(matches!(mgr.switch_to(5), Err(TabError::NotFound(_))));
    }

    #[test]
    fn manager_switch_to_closed_tab() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        mgr.close_at(1).unwrap();
        assert!(matches!(mgr.switch_to(1), Err(TabError::NotFound(_))));
    }

    #[test]
    fn manager_close_active_selects_next() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        mgr.switch_to(0).unwrap();
        mgr.close_active().unwrap();
        assert_eq!(mgr.active_index(), Some(1));
        assert!(mgr.get(1).unwrap().is_active());
    }

    #[test]
    fn manager_close_last_tab_no_active() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.close_active().unwrap();
        assert_eq!(mgr.active_index(), None);
    }

    #[test]
    fn manager_close_middle_tab() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        mgr.add(Box::new(DesktopTab::new("d1".into()))).unwrap();
        mgr.switch_to(1).unwrap();
        mgr.close_at(1).unwrap();
        assert_eq!(mgr.active_index(), Some(2));
    }

    #[test]
    fn manager_close_last_active_selects_previous() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        mgr.add(Box::new(DesktopTab::new("d1".into()))).unwrap();
        mgr.switch_to(2).unwrap();
        mgr.close_active().unwrap();
        assert_eq!(mgr.active_index(), Some(1));
    }

    #[test]
    fn manager_close_at_out_of_bounds() {
        let mut mgr = TabManager::new();
        assert!(matches!(mgr.close_at(0), Err(TabError::NotFound(_))));
    }

    #[test]
    fn manager_close_active_no_active() {
        let mut mgr = TabManager::new();
        assert!(matches!(mgr.close_active(), Err(TabError::NoActiveTab)));
    }

    #[test]
    fn manager_max_tabs() {
        let mut mgr = TabManager::with_max_tabs(2);
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        assert!(matches!(mgr.add(Box::new(DesktopTab::new("d1".into()))), Err(TabError::MaxTabs)));
    }

    #[test]
    fn manager_open_titles() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("term1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("web1".into(), "https://x.com".into()))).unwrap();
        mgr.add(Box::new(DesktopTab::new("desk1".into()))).unwrap();
        let titles = mgr.open_titles();
        assert_eq!(titles, vec!["term1", "web1", "desk1"]);
        mgr.close_at(1).unwrap();
        let titles = mgr.open_titles();
        assert_eq!(titles, vec!["term1", "desk1"]);
    }

    #[test]
    fn manager_count_by_kind() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(TerminalTab::new("t2".into(), 120, 40))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        assert_eq!(mgr.count_by_kind(TabKind::Terminal), 2);
        assert_eq!(mgr.count_by_kind(TabKind::Browser), 1);
        assert_eq!(mgr.count_by_kind(TabKind::Desktop), 0);
    }

    #[test]
    fn manager_purge_closed() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        mgr.add(Box::new(DesktopTab::new("d1".into()))).unwrap();
        mgr.close_at(1).unwrap(); // close browser
        let new_active = mgr.purge_closed();
        assert_eq!(mgr.total_count(), 2);
        assert_eq!(mgr.open_count(), 2);
        // Active was index 0 before, should still be index 0 after purge
        assert_eq!(new_active, Some(0));
    }

    #[test]
    fn manager_active_ref() {
        let mut mgr = TabManager::new();
        mgr.add(Box::new(TerminalTab::new("t1".into(), 80, 24))).unwrap();
        mgr.add(Box::new(BrowserTab::new("b1".into(), "https://x.com".into()))).unwrap();
        assert_eq!(mgr.active().unwrap().title(), "t1");
        mgr.switch_to(1).unwrap();
        assert_eq!(mgr.active().unwrap().title(), "b1");
    }

    #[test]
    fn manager_get_out_of_bounds() {
        let mgr = TabManager::new();
        assert!(mgr.get(0).is_none());
    }

    #[test]
    fn manager_default() {
        let mgr = TabManager::default();
        assert_eq!(mgr.total_count(), 0);
        assert_eq!(mgr.active_index(), None);
    }
}
