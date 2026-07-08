//! Tab bar model for orca GUI workbench.
//!
//! Provides the data model for the multi-tab interface.
//! When wx_native feature is enabled, this maps to wxNotebook.

/// Type of tab content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabType {
    Terminal,
    Browser,
    Desktop,
}

/// Lightweight tab descriptor used by TabBar.
#[derive(Debug, Clone)]
pub struct TabInfo {
    /// Display title.
    pub title: String,
    /// Tab type identifier.
    pub tab_type: TabType,
    /// Whether this tab is currently active.
    pub active: bool,
    /// Whether this tab has been closed.
    pub closed: bool,
}

impl TabInfo {
    /// Create a new instance with default values.
    pub fn new(title: String, tab_type: TabType) -> Self {
        Self { title, tab_type, active: false, closed: false }
    }
}

/// Tab bar state manager.
pub struct TabBar {
    tabs: Vec<TabInfo>,
    active_index: Option<usize>,
}

impl TabBar {
    /// Create a new instance with default values.
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            active_index: None,
        }
    }

    /// Number of tabs (including closed ones).
    pub fn len(&self) -> usize {
        self.tabs.len()
    }

    /// Return `true` if there are no tabs.
    pub fn is_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// Add a tab and return its index.
    pub fn add(&mut self, title: String, tab_type: TabType) -> usize {
        let index = self.tabs.len();
        self.tabs.push(TabInfo::new(title, tab_type));
        if index == 0 {
            self.active_index = Some(0);
        }
        index
    }

    /// Remove a tab by index. Returns the removed tab, or None.
    pub fn remove(&mut self, index: usize) -> Option<TabInfo> {
        if index >= self.tabs.len() {
            return None;
        }
        let tab = self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.active_index = None;
        } else if let Some(active) = self.active_index {
            if active >= self.tabs.len() {
                self.active_index = Some(self.tabs.len() - 1);
            } else if active > index {
                self.active_index = Some(active - 1);
            }
        }
        Some(tab)
    }

    /// Select a tab by index.
    pub fn select(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            self.active_index = Some(index);
            true
        } else {
            false
        }
    }

    /// Get the active tab index.
    pub fn active_index(&self) -> Option<usize> {
        self.active_index
    }

    /// Get the active tab.
    pub fn active(&self) -> Option<&TabInfo> {
        self.active_index.and_then(|i| self.tabs.get(i))
    }

    /// Get the active tab (mutable).
    pub fn active_mut(&mut self) -> Option<&mut TabInfo> {
        self.active_index.and_then(|i| self.tabs.get_mut(i))
    }

    /// Get a tab by index.
    pub fn get(&self, index: usize) -> Option<&TabInfo> {
        self.tabs.get(index)
    }

    /// Get all tabs.
    pub fn tabs(&self) -> &[TabInfo] {
        &self.tabs
    }

    /// Rename a tab.
    pub fn rename(&mut self, index: usize, new_title: String) -> bool {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.title = new_title;
            true
        } else {
            false
        }
    }

    /// Find the index of the first tab of a given type.
    pub fn find_by_type(&self, tab_type: TabType) -> Option<usize> {
        self.tabs.iter().position(|t| t.tab_type == tab_type)
    }

    /// Count tabs of a given type.
    pub fn count_by_type(&self, tab_type: TabType) -> usize {
        self.tabs.iter().filter(|t| t.tab_type == tab_type).count()
    }

    /// Move a tab from one position to another.
    pub fn reorder(&mut self, from: usize, to: usize) -> bool {
        if from >= self.tabs.len() || to >= self.tabs.len() || from == to {
            return false;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active_index = Some(to);
        true
    }

    /// Soft-close a tab (mark as closed without removing).
    /// Returns true if the tab was successfully closed.
    pub fn close(&mut self, index: usize) -> bool {
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.closed = true;
            true
        } else {
            false
        }
    }

    /// Check if a tab is closed.
    pub fn is_closed(&self, index: usize) -> Option<bool> {
        self.tabs.get(index).map(|t| t.closed)
    }

    /// Find the next tab of a given type after the active tab (wraps around).
    pub fn next_of_type(&self, tab_type: TabType) -> Option<usize> {
        let start = self.active_index.map_or(0, |i| i + 1);
        let len = self.tabs.len();
        if len == 0 {
            return None;
        }
        for offset in 0..len {
            let idx = (start + offset) % len;
            if self.tabs[idx].tab_type == tab_type && !self.tabs[idx].closed {
                return Some(idx);
            }
        }
        None
    }

    /// Cycle to the next tab (wraps around). Returns the new active index.
    pub fn cycle_next(&mut self) -> Option<usize> {
        let len = self.tabs.len();
        if len == 0 {
            return None;
        }
        let next = self.active_index.map_or(0, |i| (i + 1) % len);
        self.active_index = Some(next);
        Some(next)
    }

    /// Cycle to the previous tab (wraps around). Returns the new active index.
    pub fn cycle_prev(&mut self) -> Option<usize> {
        let len = self.tabs.len();
        if len == 0 {
            return None;
        }
        let prev = self.active_index.map_or(0, |i| if i == 0 { len - 1 } else { i - 1 });
        self.active_index = Some(prev);
        Some(prev)
    }

    /// Count only open (not closed) tabs.
    pub fn open_count(&self) -> usize {
        self.tabs.iter().filter(|t| !t.closed).count()
    }
}

impl Default for TabBar {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_bar_new_empty() {
        let tb = TabBar::new();
        assert!(tb.is_empty());
        assert_eq!(tb.len(), 0);
        assert!(tb.active_index().is_none());
    }

    #[test]
    fn tab_bar_add_first_auto_selects() {
        let mut tb = TabBar::new();
        let idx = tb.add("Terminal 1".to_string(), TabType::Terminal);
        assert_eq!(idx, 0);
        assert_eq!(tb.active_index(), Some(0));
        assert_eq!(tb.active().unwrap().title, "Terminal 1");
    }

    #[test]
    fn tab_bar_add_multiple() {
        let mut tb = TabBar::new();
        tb.add("Term".to_string(), TabType::Terminal);
        tb.add("Browser".to_string(), TabType::Browser);
        tb.add("Desktop".to_string(), TabType::Desktop);
        assert_eq!(tb.len(), 3);
        assert_eq!(tb.active_index(), Some(0));
    }

    #[test]
    fn tab_bar_select() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("T2".to_string(), TabType::Browser);
        assert!(tb.select(1));
        assert_eq!(tb.active_index(), Some(1));
        assert_eq!(tb.active().unwrap().title, "T2");
    }

    #[test]
    fn tab_bar_select_out_of_bounds() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        assert!(!tb.select(5));
    }

    #[test]
    fn tab_bar_remove_active() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("T2".to_string(), TabType::Browser);
        tb.select(1);
        let removed = tb.remove(1);
        assert!(removed.is_some());
        assert_eq!(removed.unwrap().title, "T2");
        assert_eq!(tb.len(), 1);
        assert_eq!(tb.active_index(), Some(0));
    }

    #[test]
    fn tab_bar_remove_only_tab() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        let removed = tb.remove(0);
        assert!(removed.is_some());
        assert!(tb.is_empty());
        assert!(tb.active_index().is_none());
    }

    #[test]
    fn tab_bar_remove_out_of_bounds() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        assert!(tb.remove(5).is_none());
    }

    #[test]
    fn tab_bar_rename() {
        let mut tb = TabBar::new();
        tb.add("old".to_string(), TabType::Terminal);
        assert!(tb.rename(0, "new".to_string()));
        assert_eq!(tb.get(0).unwrap().title, "new");
    }

    #[test]
    fn tab_bar_rename_out_of_bounds() {
        let mut tb = TabBar::new();
        assert!(!tb.rename(0, "x".to_string()));
    }

    #[test]
    fn tab_bar_find_by_type() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("B1".to_string(), TabType::Browser);
        tb.add("T2".to_string(), TabType::Terminal);
        assert_eq!(tb.find_by_type(TabType::Browser), Some(1));
        assert_eq!(tb.find_by_type(TabType::Desktop), None);
    }

    #[test]
    fn tab_bar_count_by_type() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("B1".to_string(), TabType::Browser);
        tb.add("T2".to_string(), TabType::Terminal);
        assert_eq!(tb.count_by_type(TabType::Terminal), 2);
        assert_eq!(tb.count_by_type(TabType::Browser), 1);
        assert_eq!(tb.count_by_type(TabType::Desktop), 0);
    }

    #[test]
    fn tab_bar_reorder() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("B1".to_string(), TabType::Browser);
        tb.add("D1".to_string(), TabType::Desktop);
        assert!(tb.reorder(0, 2));
        assert_eq!(tb.get(0).unwrap().title, "B1");
        assert_eq!(tb.get(1).unwrap().title, "D1");
        assert_eq!(tb.get(2).unwrap().title, "T1");
        assert_eq!(tb.active_index(), Some(2));
    }

    #[test]
    fn tab_bar_reorder_invalid() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        assert!(!tb.reorder(0, 0));
        assert!(!tb.reorder(0, 5));
    }

    #[test]
    fn tab_bar_default() {
        let tb = TabBar::default();
        assert!(tb.is_empty());
    }

    #[test]
    fn tab_bar_active_mut() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.active_mut().unwrap().title = "renamed".to_string();
        assert_eq!(tb.active().unwrap().title, "renamed");
    }

    // ─── R6: close / next_of_type / cycle tests ───

    #[test]
    fn tab_bar_close_marks_closed() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        assert!(tb.close(0));
        assert_eq!(tb.is_closed(0), Some(true));
    }

    #[test]
    fn tab_bar_close_out_of_bounds() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        assert!(!tb.close(5));
    }

    #[test]
    fn tab_bar_is_closed_default_false() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        assert_eq!(tb.is_closed(0), Some(false));
    }

    #[test]
    fn tab_bar_open_count() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("B1".to_string(), TabType::Browser);
        tb.add("T2".to_string(), TabType::Terminal);
        assert_eq!(tb.open_count(), 3);
        tb.close(1);
        assert_eq!(tb.open_count(), 2);
    }

    #[test]
    fn tab_bar_next_of_type_basic() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("B1".to_string(), TabType::Browser);
        tb.add("T2".to_string(), TabType::Terminal);
        // active is 0 (Terminal), next Browser after 0 should be index 1
        assert_eq!(tb.next_of_type(TabType::Browser), Some(1));
    }

    #[test]
    fn tab_bar_next_of_type_wraps() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("B1".to_string(), TabType::Browser);
        tb.select(1); // active at Browser
        // next Terminal after index 1 wraps to index 0
        assert_eq!(tb.next_of_type(TabType::Terminal), Some(0));
    }

    #[test]
    fn tab_bar_next_of_type_none() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        assert_eq!(tb.next_of_type(TabType::Desktop), None);
    }

    #[test]
    fn tab_bar_next_of_type_skips_closed() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("B1".to_string(), TabType::Browser);
        tb.close(1); // close B1
        // next Browser should be None since the only one is closed
        assert_eq!(tb.next_of_type(TabType::Browser), None);
    }

    #[test]
    fn tab_bar_cycle_next() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("B1".to_string(), TabType::Browser);
        tb.add("D1".to_string(), TabType::Desktop);
        assert_eq!(tb.cycle_next(), Some(1));
        assert_eq!(tb.cycle_next(), Some(2));
        assert_eq!(tb.cycle_next(), Some(0)); // wraps
    }

    #[test]
    fn tab_bar_cycle_prev() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        tb.add("B1".to_string(), TabType::Browser);
        tb.add("D1".to_string(), TabType::Desktop);
        assert_eq!(tb.cycle_prev(), Some(2)); // 0 -> 2 wraps
        assert_eq!(tb.cycle_prev(), Some(1));
        assert_eq!(tb.cycle_prev(), Some(0));
    }

    #[test]
    fn tab_bar_cycle_empty() {
        let mut tb = TabBar::new();
        assert_eq!(tb.cycle_next(), None);
        assert_eq!(tb.cycle_prev(), None);
    }

    #[test]
    fn tab_bar_cycle_single() {
        let mut tb = TabBar::new();
        tb.add("T1".to_string(), TabType::Terminal);
        assert_eq!(tb.cycle_next(), Some(0));
        assert_eq!(tb.cycle_prev(), Some(0));
    }
}
