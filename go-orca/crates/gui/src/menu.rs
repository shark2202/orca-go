//! Menu bar model for orca GUI workbench.
//!
//! Defines menu structure (File/Edit/View/Help) with keyboard shortcuts
//! using CmdOrCtrl convention (Ctrl on Windows/Linux, Cmd on macOS).

use crate::event::{GuiEvent, MenuAction};

/// A single menu item.
#[derive(Debug, Clone)]
pub struct MenuItem {
    /// Display label text.
    pub label: String,
    /// Action to perform when activated, if any.
    pub action: Option<MenuAction>,
    /// Keyboard shortcut, e.g. `"Ctrl+S"`.
    pub shortcut: Option<String>,
    /// Whether this item is interactive.
    pub enabled: bool,
    /// Draw a separator line before this item.
    pub separator_before: bool,
}

impl MenuItem {
    /// Create a new instance with default values.
    pub fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
            action: None,
            shortcut: None,
            enabled: true,
            separator_before: false,
        }
    }

    /// Set the action for this menu item.
    pub fn action(mut self, action: MenuAction) -> Self {
        self.action = Some(action);
        self
    }

    /// Set the keyboard shortcut.
    pub fn shortcut(mut self, shortcut: &str) -> Self {
        self.shortcut = Some(shortcut.to_string());
        self
    }

    /// Mark this item as disabled.
    pub fn disabled(mut self) -> Self {
        self.enabled = false;
        self
    }

    /// Add a separator before this item.
    pub fn separator_before(mut self) -> Self {
        self.separator_before = true;
        self
    }
}

/// A menu (e.g., "File", "Edit").
#[derive(Debug, Clone)]
pub struct Menu {
    /// Display label text.
    pub label: String,
    /// Child menu items.
    pub items: Vec<MenuItem>,
}

impl Menu {
    /// Create a new instance with default values.
    pub fn new(label: &str) -> Self {
        Self {
            label: label.to_string(),
            items: Vec::new(),
        }
    }

    /// Add a child item to this menu.
    pub fn item(mut self, item: MenuItem) -> Self {
        self.items.push(item);
        self
    }

    /// Find a menu item by its action.
    pub fn find_by_action(&self, action: &MenuAction) -> Option<&MenuItem> {
        self.items.iter().find(|i| i.action.as_ref() == Some(action))
    }

    /// Find a menu item by its shortcut string.
    pub fn find_by_shortcut(&self, shortcut: &str) -> Option<&MenuItem> {
        self.items.iter().find(|i| i.shortcut.as_deref() == Some(shortcut))
    }
}

/// The complete menu bar model.
pub struct MenuBar {
    /// Top-level menus in the menu bar.
    pub menus: Vec<Menu>,
}

impl MenuBar {
    /// Create the default orca menu bar.
    pub fn default_menu() -> Self {
        Self {
            menus: vec![
                Menu::new("&File")
                    .item(MenuItem::new("New Terminal Tab").action(MenuAction::NewTerminal).shortcut("Ctrl+Shift+T"))
                    .item(MenuItem::new("New Browser Tab").action(MenuAction::NewBrowser).shortcut("Ctrl+Shift+B"))
                    .item(MenuItem::new("New Desktop Tab").action(MenuAction::NewDesktop).shortcut("Ctrl+Shift+D"))
                    .item(MenuItem::new("Close Tab").action(MenuAction::CloseTab).shortcut("Ctrl+W").separator_before())
                    .item(MenuItem::new("Close Window").action(MenuAction::CloseWindow).shortcut("Ctrl+Shift+W"))
                    .item(MenuItem::new("Quit").action(MenuAction::Quit).shortcut("Ctrl+Q").separator_before()),
                Menu::new("&Edit")
                    .item(MenuItem::new("Preferences").action(MenuAction::Preferences).shortcut("Ctrl+,")),
                Menu::new("&View")
                    .item(MenuItem::new("Open Project").action(MenuAction::OpenProject).shortcut("Ctrl+O")),
                Menu::new("&Help")
                    .item(MenuItem::new("About").action(MenuAction::About)),
            ],
        }
    }

    /// Find a menu item across all menus by action.
    pub fn find_by_action(&self, action: &MenuAction) -> Option<&MenuItem> {
        self.menus.iter().find_map(|m| m.find_by_action(action))
    }

    /// Find a menu item across all menus by shortcut.
    pub fn find_by_shortcut(&self, shortcut: &str) -> Option<&MenuItem> {
        self.menus.iter().find_map(|m| m.find_by_shortcut(shortcut))
    }

    /// Resolve a shortcut string to a GuiEvent::MenuAction, if found.
    pub fn resolve_shortcut(&self, shortcut: &str) -> Option<GuiEvent> {
        self.find_by_shortcut(shortcut)
            .and_then(|item| item.action.clone())
            .map(GuiEvent::MenuAction)
    }

    /// Total number of menu items across all menus.
    pub fn total_items(&self) -> usize {
        self.menus.iter().map(|m| m.items.len()).sum()
    }

    /// Number of menus.
    pub fn menu_count(&self) -> usize {
        self.menus.len()
    }

    /// Resolve a MenuAction to a GuiEvent.
    pub fn resolve_action(&self, action: &MenuAction) -> Option<GuiEvent> {
        self.find_by_action(action)
            .filter(|item| item.enabled)
            .map(|_| GuiEvent::MenuAction(action.clone()))
    }

    /// Get all enabled items across all menus.
    pub fn enabled_items(&self) -> Vec<&MenuItem> {
        self.menus.iter()
            .flat_map(|m| m.items.iter())
            .filter(|i| i.enabled)
            .collect()
    }

    /// Get all items that have shortcuts.
    pub fn items_with_shortcuts(&self) -> Vec<&MenuItem> {
        self.menus.iter()
            .flat_map(|m| m.items.iter())
            .filter(|i| i.shortcut.is_some())
            .collect()
    }

    /// Disable a specific menu action.
    pub fn disable_action(&mut self, action: &MenuAction) {
        for menu in &mut self.menus {
            for item in &mut menu.items {
                if item.action.as_ref() == Some(action) {
                    item.enabled = false;
                }
            }
        }
    }

    /// Merge another MenuBar's menus into this one (for plugin menus).
    pub fn merge(&mut self, other: MenuBar) {
        for other_menu in other.menus {
            if let Some(existing) = self.menus.iter_mut().find(|m| m.label == other_menu.label) {
                existing.items.extend(other_menu.items);
            } else {
                self.menus.push(other_menu);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_menu_bar_structure() {
        let bar = MenuBar::default_menu();
        assert_eq!(bar.menu_count(), 4); // File, Edit, View, Help
        assert!(bar.total_items() >= 8);
    }

    #[test]
    fn file_menu_items() {
        let bar = MenuBar::default_menu();
        let file_menu = &bar.menus[0];
        assert_eq!(file_menu.label, "&File");
        assert!(file_menu.items.iter().any(|i| i.label == "New Terminal Tab"));
        assert!(file_menu.items.iter().any(|i| i.label == "Quit"));
    }

    #[test]
    fn find_by_action() {
        let bar = MenuBar::default_menu();
        let item = bar.find_by_action(&MenuAction::NewTerminal);
        assert!(item.is_some());
        assert_eq!(item.unwrap().label, "New Terminal Tab");
    }

    #[test]
    fn find_by_shortcut() {
        let bar = MenuBar::default_menu();
        let item = bar.find_by_shortcut("Ctrl+Shift+T");
        assert!(item.is_some());
        assert_eq!(item.unwrap().label, "New Terminal Tab");
    }

    #[test]
    fn resolve_shortcut() {
        let bar = MenuBar::default_menu();
        let evt = bar.resolve_shortcut("Ctrl+W");
        assert!(matches!(evt, Some(GuiEvent::MenuAction(MenuAction::CloseTab))));
    }

    #[test]
    fn resolve_unknown_shortcut() {
        let bar = MenuBar::default_menu();
        assert!(bar.resolve_shortcut("Ctrl+XYZ").is_none());
    }

    #[test]
    fn menu_item_builder() {
        let item = MenuItem::new("Test")
            .action(MenuAction::About)
            .shortcut("F1")
            .disabled()
            .separator_before();
        assert_eq!(item.label, "Test");
        assert_eq!(item.action, Some(MenuAction::About));
        assert_eq!(item.shortcut, Some("F1".to_string()));
        assert!(!item.enabled);
        assert!(item.separator_before);
    }

    #[test]
    fn menu_find_nonexistent_action() {
        let menu = Menu::new("Test")
            .item(MenuItem::new("About").action(MenuAction::About));
        assert!(menu.find_by_action(&MenuAction::Quit).is_none());
    }

    #[test]
    fn menu_find_nonexistent_shortcut() {
        let menu = Menu::new("Test")
            .item(MenuItem::new("About").shortcut("F1"));
        assert!(menu.find_by_shortcut("F2").is_none());
    }

    #[test]
    fn resolve_action_enabled() {
        let bar = MenuBar::default_menu();
        let evt = bar.resolve_action(&MenuAction::NewTerminal);
        assert!(matches!(evt, Some(GuiEvent::MenuAction(MenuAction::NewTerminal))));
    }

    #[test]
    fn resolve_action_disabled() {
        let mut bar = MenuBar::default_menu();
        bar.disable_action(&MenuAction::NewTerminal);
        assert!(bar.resolve_action(&MenuAction::NewTerminal).is_none());
    }

    #[test]
    fn disable_action_modifies_item() {
        let mut bar = MenuBar::default_menu();
        let item = bar.find_by_action(&MenuAction::Quit).unwrap();
        assert!(item.enabled);
        bar.disable_action(&MenuAction::Quit);
        let item = bar.find_by_action(&MenuAction::Quit).unwrap();
        assert!(!item.enabled);
    }

    #[test]
    fn enabled_items_count() {
        let bar = MenuBar::default_menu();
        let enabled = bar.enabled_items();
        assert_eq!(enabled.len(), bar.total_items()); // all enabled by default
    }

    #[test]
    fn items_with_shortcuts() {
        let bar = MenuBar::default_menu();
        let with_shortcuts = bar.items_with_shortcuts();
        // File menu has 6 items with shortcuts, Edit has 1, View has 1, Help has 0
        assert!(with_shortcuts.len() >= 6);
    }

    #[test]
    fn merge_adds_new_menu() {
        let mut bar = MenuBar::default_menu();
        let plugin = MenuBar {
            menus: vec![
                Menu::new("&Plugins")
                    .item(MenuItem::new("Plugin Manager").action(MenuAction::About)),
            ],
        };
        bar.merge(plugin);
        assert_eq!(bar.menu_count(), 5); // File, Edit, View, Help, Plugins
    }

    #[test]
    fn merge_extends_existing_menu() {
        let mut bar = MenuBar::default_menu();
        let extra = MenuBar {
            menus: vec![
                Menu::new("&File")
                    .item(MenuItem::new("Save").action(MenuAction::Quit).shortcut("Ctrl+S")),
            ],
        };
        let original_file_items = bar.menus[0].items.len();
        bar.merge(extra);
        assert_eq!(bar.menus[0].items.len(), original_file_items + 1);
    }
}
