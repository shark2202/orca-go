use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{GuiError, GuiResult};

/// Unique identifier for a managed window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WindowId(u64);

impl WindowId {
    /// Generate a new unique WindowId.
    pub(crate) fn next() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        WindowId(COUNTER.fetch_add(1, Ordering::Relaxed))
    }

    /// Returns the raw u64 value.
    pub fn as_u64(&self) -> u64 {
        self.0
    }
}

impl std::fmt::Display for WindowId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "WindowId({})", self.0)
    }
}

/// Visibility / lifecycle state of a window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    Hidden,
    Visible,
    Minimized,
    Maximized,
    Destroyed,
}

impl WindowState {
    /// Check if this state represents a "live" (non-destroyed) window.
    pub fn is_alive(&self) -> bool {
        !matches!(self, WindowState::Destroyed)
    }

    /// Attempt transition to a target state.
    pub fn transition_to(self, target: WindowState) -> GuiResult<WindowState> {
        if matches!(self, WindowState::Destroyed) {
            return Err(GuiError::InvalidTransition(
                "cannot transition from Destroyed state".into(),
            ));
        }
        if matches!(target, WindowState::Destroyed) && !self.is_alive() {
            return Err(GuiError::InvalidTransition(format!(
                "cannot destroy window in {:?} state",
                self
            )));
        }
        Ok(target)
    }
}

/// Window style flags.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowStyle(u32);

impl WindowStyle {
    /// Default.
    pub const DEFAULT: WindowStyle = WindowStyle(0);
    /// Resizable.
    pub const RESIZABLE: WindowStyle = WindowStyle(1 << 0);
    /// Maximize button.
    pub const MAXIMIZE_BUTTON: WindowStyle = WindowStyle(1 << 1);
    /// Minimize button.
    pub const MINIMIZE_BUTTON: WindowStyle = WindowStyle(1 << 2);
    /// Close button.
    pub const CLOSE_BUTTON: WindowStyle = WindowStyle(1 << 3);
    /// Stay on top.
    pub const STAY_ON_TOP: WindowStyle = WindowStyle(1 << 4);
    /// Tool window.
    pub const TOOL_WINDOW: WindowStyle = WindowStyle(1 << 5);
    /// Frameless.
    pub const FRAMELESS: WindowStyle = WindowStyle(1 << 6);

    /// Return the raw bit flags.
    pub fn bits(&self) -> u32 {
        self.0
    }

    /// Check whether a specific flag is set.
    pub fn contains(&self, flag: WindowStyle) -> bool {
        self.0 & flag.0 != 0
    }

    /// Return a new style with the given flag added.
    pub fn with(&self, flag: WindowStyle) -> Self {
        WindowStyle(self.0 | flag.0)
    }

    /// Return a new style with the given flag removed.
    pub fn without(&self, flag: WindowStyle) -> Self {
        WindowStyle(self.0 & !flag.0)
    }
}

/// Window type — determines the kind of native widget created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowKind {
    /// Main application frame (wxFrame).
    MainFrame,
    /// Notebook/tab container (wxNotebook).
    Notebook,
    /// Tree control (wxTreeCtrl).
    TreeControl,
    /// Status bar (wxStatusBar).
    StatusBar,
    /// Generic child panel.
    Panel,
    /// Custom/CEF browser host.
    BrowserHost,
}

/// Configuration for creating a window.
#[derive(Debug, Clone)]
pub struct WindowConfig {
    /// Display title.
    pub title: String,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// X position in pixels.
    pub x: i32,
    /// Y position in pixels.
    pub y: i32,
    /// Window style flags.
    pub style: WindowStyle,
    /// Item kind/type.
    pub kind: WindowKind,
}

impl WindowConfig {
    /// Create a new instance with default values.
    pub fn new(title: impl Into<String>, kind: WindowKind) -> Self {
        WindowConfig {
            title: title.into(),
            width: 800,
            height: 600,
            x: -1,  // -1 = default/centered
            y: -1,
            style: WindowStyle::DEFAULT,
            kind,
        }
    }

    /// With size.
    pub fn with_size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// With position.
    pub fn with_position(mut self, x: i32, y: i32) -> Self {
        self.x = x;
        self.y = y;
        self
    }

    /// With style.
    pub fn with_style(mut self, style: WindowStyle) -> Self {
        self.style = style;
        self
    }

    /// Validate the configuration.
    pub fn validate(&self) -> GuiResult<()> {
        if self.title.is_empty() {
            return Err(GuiError::InvalidTransition("window title cannot be empty".into()));
        }
        if self.width == 0 || self.height == 0 {
            return Err(GuiError::InvalidTransition(
                "window dimensions must be non-zero".into(),
            ));
        }
        Ok(())
    }
}

/// A managed window instance.
#[derive(Debug, Clone)]
pub struct Window {
    id: WindowId,
    config: WindowConfig,
    state: WindowState,
    parent_id: Option<WindowId>,
}

impl Window {
    /// Create a new top-level window.
    fn new(config: WindowConfig) -> Self {
        Window {
            id: WindowId::next(),
            config,
            state: WindowState::Hidden, // created but not shown
            parent_id: None,
        }
    }

    /// Create a new child window with a parent.
    fn new_child(config: WindowConfig, parent_id: WindowId) -> Self {
        Window {
            id: WindowId::next(),
            config,
            state: WindowState::Hidden,
            parent_id: Some(parent_id),
        }
    }

    /// Id.
    pub fn id(&self) -> WindowId {
        self.id
    }

    /// Title.
    pub fn title(&self) -> &str {
        &self.config.title
    }

    /// Kind.
    pub fn kind(&self) -> WindowKind {
        self.config.kind
    }

    /// State.
    pub fn state(&self) -> WindowState {
        self.state
    }

    /// Config.
    pub fn config(&self) -> &WindowConfig {
        &self.config
    }

    /// Parent id.
    pub fn parent_id(&self) -> Option<WindowId> {
        self.parent_id
    }

    /// Is alive.
    pub fn is_alive(&self) -> bool {
        self.state.is_alive()
    }

    /// Show the window (transition to Visible).
    fn show(&mut self) -> GuiResult<()> {
        self.state = self.state.transition_to(WindowState::Visible)?;
        Ok(())
    }

    /// Hide the window (transition to Hidden).
    fn hide(&mut self) -> GuiResult<()> {
        self.state = self.state.transition_to(WindowState::Hidden)?;
        Ok(())
    }

    /// Minimize the window.
    fn minimize(&mut self) -> GuiResult<()> {
        self.state = self.state.transition_to(WindowState::Minimized)?;
        Ok(())
    }

    /// Maximize the window.
    fn maximize(&mut self) -> GuiResult<()> {
        self.state = self.state.transition_to(WindowState::Maximized)?;
        Ok(())
    }

    /// Restore from minimized/maximized to visible.
    fn restore(&mut self) -> GuiResult<()> {
        self.state = self.state.transition_to(WindowState::Visible)?;
        Ok(())
    }

    /// Destroy the window.
    fn destroy(&mut self) -> GuiResult<()> {
        self.state = self.state.transition_to(WindowState::Destroyed)?;
        Ok(())
    }
}

/// Manages the lifecycle of all windows in the application.
pub struct WindowManager {
    windows: HashMap<WindowId, Window>,
    /// Track parent→children relationships for cascading destroy.
    children: HashMap<WindowId, Vec<WindowId>>,
}

impl WindowManager {
    /// Create a new empty WindowManager.
    pub fn new() -> Self {
        WindowManager {
            windows: HashMap::new(),
            children: HashMap::new(),
        }
    }

    /// Create a top-level window. Returns its WindowId.
    pub fn create(&mut self, config: WindowConfig) -> GuiResult<WindowId> {
        config.validate()?;
        let window = Window::new(config);
        let id = window.id;
        self.windows.insert(id, window);
        Ok(id)
    }

    /// Create a child window under a parent.
    pub fn create_child(&mut self, config: WindowConfig, parent_id: WindowId) -> GuiResult<WindowId> {
        config.validate()?;
        // Verify parent exists and is alive
        let parent = self.windows.get(&parent_id)
            .ok_or_else(|| GuiError::WindowNotFound(parent_id.to_string()))?;
        if !parent.is_alive() {
            return Err(GuiError::InvalidTransition(
                "parent window is destroyed".into(),
            ));
        }

        let window = Window::new_child(config, parent_id);
        let id = window.id;
        self.children.entry(parent_id).or_default().push(id);
        self.windows.insert(id, window);
        Ok(id)
    }

    /// Get a window reference by id.
    pub fn get(&self, id: WindowId) -> Option<&Window> {
        self.windows.get(&id)
    }

    /// Get a mutable window reference by id.
    pub fn get_mut(&mut self, id: WindowId) -> Option<&mut Window> {
        self.windows.get_mut(&id)
    }

    /// Show a window.
    pub fn show(&mut self, id: WindowId) -> GuiResult<()> {
        self.windows.get_mut(&id)
            .ok_or_else(|| GuiError::WindowNotFound(id.to_string()))?
            .show()
    }

    /// Hide a window.
    pub fn hide(&mut self, id: WindowId) -> GuiResult<()> {
        self.windows.get_mut(&id)
            .ok_or_else(|| GuiError::WindowNotFound(id.to_string()))?
            .hide()
    }

    /// Minimize a window.
    pub fn minimize(&mut self, id: WindowId) -> GuiResult<()> {
        self.windows.get_mut(&id)
            .ok_or_else(|| GuiError::WindowNotFound(id.to_string()))?
            .minimize()
    }

    /// Maximize a window.
    pub fn maximize(&mut self, id: WindowId) -> GuiResult<()> {
        self.windows.get_mut(&id)
            .ok_or_else(|| GuiError::WindowNotFound(id.to_string()))?
            .maximize()
    }

    /// Restore a window from minimized/maximized.
    pub fn restore(&mut self, id: WindowId) -> GuiResult<()> {
        self.windows.get_mut(&id)
            .ok_or_else(|| GuiError::WindowNotFound(id.to_string()))?
            .restore()
    }

    /// Destroy a window and all its children (cascade).
    pub fn destroy(&mut self, id: WindowId) -> GuiResult<Vec<WindowId>> {
        // Check window exists
        if !self.windows.contains_key(&id) {
            return Err(GuiError::WindowNotFound(id.to_string()));
        }

        let mut destroyed = Vec::new();

        // Recursively destroy children first
        if let Some(child_ids) = self.children.remove(&id) {
            for child_id in child_ids {
                if let Some(ref mut child) = self.windows.get_mut(&child_id) {
                    if child.is_alive() {
                        let _ = child.destroy();
                        destroyed.push(child_id);
                    }
                }
            }
        }

        // Destroy the window itself
        if let Some(ref mut window) = self.windows.get_mut(&id) {
            if window.is_alive() {
                window.destroy()?;
                destroyed.push(id);
            }
        }

        Ok(destroyed)
    }

    /// Number of alive (non-destroyed) windows.
    pub fn alive_count(&self) -> usize {
        self.windows.values().filter(|w| w.is_alive()).count()
    }

    /// Total number of windows (including destroyed).
    pub fn total_count(&self) -> usize {
        self.windows.len()
    }

    /// Find windows by kind.
    pub fn find_by_kind(&self, kind: WindowKind) -> Vec<WindowId> {
        self.windows.iter()
            .filter(|(_, w)| w.kind() == kind && w.is_alive())
            .map(|(id, _)| *id)
            .collect()
    }

    /// Get children of a window.
    pub fn children_of(&self, parent_id: WindowId) -> Vec<WindowId> {
        self.children.get(&parent_id)
            .cloned()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn main_frame_config() -> WindowConfig {
        WindowConfig::new("Orca Main", WindowKind::MainFrame)
            .with_size(1024, 768)
            .with_style(WindowStyle::DEFAULT
                .with(WindowStyle::RESIZABLE)
                .with(WindowStyle::MAXIMIZE_BUTTON)
                .with(WindowStyle::MINIMIZE_BUTTON)
                .with(WindowStyle::CLOSE_BUTTON))
    }

    // --- WindowId ---

    #[test]
    fn window_id_unique() {
        let a = WindowId::next();
        let b = WindowId::next();
        assert_ne!(a, b);
    }

    // --- WindowState transitions ---

    #[test]
    fn state_hidden_to_visible() {
        assert_eq!(
            WindowState::Hidden.transition_to(WindowState::Visible).unwrap(),
            WindowState::Visible
        );
    }

    #[test]
    fn state_visible_to_hidden() {
        assert_eq!(
            WindowState::Visible.transition_to(WindowState::Hidden).unwrap(),
            WindowState::Hidden
        );
    }

    #[test]
    fn state_visible_to_minimized() {
        assert_eq!(
            WindowState::Visible.transition_to(WindowState::Minimized).unwrap(),
            WindowState::Minimized
        );
    }

    #[test]
    fn state_visible_to_maximized() {
        assert_eq!(
            WindowState::Visible.transition_to(WindowState::Maximized).unwrap(),
            WindowState::Maximized
        );
    }

    #[test]
    fn state_minimized_to_visible() {
        assert_eq!(
            WindowState::Minimized.transition_to(WindowState::Visible).unwrap(),
            WindowState::Visible
        );
    }

    #[test]
    fn state_maximized_to_visible() {
        assert_eq!(
            WindowState::Maximized.transition_to(WindowState::Visible).unwrap(),
            WindowState::Visible
        );
    }

    #[test]
    fn state_destroyed_cannot_transition() {
        let result = WindowState::Destroyed.transition_to(WindowState::Visible);
        assert!(result.is_err());
    }

    #[test]
    fn state_hidden_to_destroyed() {
        assert_eq!(
            WindowState::Hidden.transition_to(WindowState::Destroyed).unwrap(),
            WindowState::Destroyed
        );
    }

    #[test]
    fn state_is_alive() {
        assert!(WindowState::Hidden.is_alive());
        assert!(WindowState::Visible.is_alive());
        assert!(WindowState::Minimized.is_alive());
        assert!(WindowState::Maximized.is_alive());
        assert!(!WindowState::Destroyed.is_alive());
    }

    // --- WindowStyle ---

    #[test]
    fn style_flags_combine() {
        let style = WindowStyle::RESIZABLE.with(WindowStyle::MAXIMIZE_BUTTON);
        assert!(style.contains(WindowStyle::RESIZABLE));
        assert!(style.contains(WindowStyle::MAXIMIZE_BUTTON));
        assert!(!style.contains(WindowStyle::STAY_ON_TOP));
    }

    #[test]
    fn style_flags_remove() {
        let style = WindowStyle::RESIZABLE
            .with(WindowStyle::MAXIMIZE_BUTTON)
            .without(WindowStyle::RESIZABLE);
        assert!(!style.contains(WindowStyle::RESIZABLE));
        assert!(style.contains(WindowStyle::MAXIMIZE_BUTTON));
    }

    // --- WindowConfig ---

    #[test]
    fn config_builder() {
        let cfg = WindowConfig::new("Test", WindowKind::MainFrame)
            .with_size(640, 480)
            .with_position(100, 200)
            .with_style(WindowStyle::RESIZABLE);
        assert_eq!(cfg.title, "Test");
        assert_eq!(cfg.width, 640);
        assert_eq!(cfg.height, 480);
        assert_eq!(cfg.x, 100);
        assert_eq!(cfg.y, 200);
        assert!(cfg.style.contains(WindowStyle::RESIZABLE));
    }

    #[test]
    fn config_validate_rejects_empty_title() {
        let cfg = WindowConfig::new("", WindowKind::MainFrame);
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn config_validate_rejects_zero_size() {
        let cfg = WindowConfig::new("Test", WindowKind::MainFrame).with_size(0, 100);
        assert!(cfg.validate().is_err());
        let cfg = WindowConfig::new("Test", WindowKind::MainFrame).with_size(100, 0);
        assert!(cfg.validate().is_err());
    }

    // --- Window lifecycle ---

    #[test]
    fn window_new_starts_hidden() {
        let w = Window::new(WindowConfig::new("W", WindowKind::Panel));
        assert_eq!(w.state(), WindowState::Hidden);
        assert!(w.is_alive());
        assert!(w.parent_id().is_none());
    }

    #[test]
    fn window_child_has_parent() {
        let parent_id = WindowId::next();
        let w = Window::new_child(WindowConfig::new("Child", WindowKind::Panel), parent_id);
        assert_eq!(w.parent_id(), Some(parent_id));
    }

    #[test]
    fn window_show_hide_cycle() {
        let mut w = Window::new(WindowConfig::new("W", WindowKind::MainFrame));
        w.show().unwrap();
        assert_eq!(w.state(), WindowState::Visible);
        w.hide().unwrap();
        assert_eq!(w.state(), WindowState::Hidden);
    }

    #[test]
    fn window_minimize_maximize_restore() {
        let mut w = Window::new(WindowConfig::new("W", WindowKind::MainFrame));
        w.show().unwrap();
        w.minimize().unwrap();
        assert_eq!(w.state(), WindowState::Minimized);
        w.restore().unwrap();
        assert_eq!(w.state(), WindowState::Visible);
        w.maximize().unwrap();
        assert_eq!(w.state(), WindowState::Maximized);
        w.restore().unwrap();
        assert_eq!(w.state(), WindowState::Visible);
    }

    #[test]
    fn window_destroy() {
        let mut w = Window::new(WindowConfig::new("W", WindowKind::MainFrame));
        w.show().unwrap();
        w.destroy().unwrap();
        assert_eq!(w.state(), WindowState::Destroyed);
        assert!(!w.is_alive());
        // Cannot operate on destroyed window
        assert!(w.show().is_err());
        assert!(w.hide().is_err());
    }

    // --- WindowManager ---

    #[test]
    fn mgr_create_window() {
        let mut mgr = WindowManager::new();
        let id = mgr.create(main_frame_config()).unwrap();
        let w = mgr.get(id).unwrap();
        assert_eq!(w.state(), WindowState::Hidden);
        assert_eq!(w.kind(), WindowKind::MainFrame);
        assert_eq!(mgr.alive_count(), 1);
    }

    #[test]
    fn mgr_create_invalid_config() {
        let mut mgr = WindowManager::new();
        let result = mgr.create(WindowConfig::new("", WindowKind::MainFrame));
        assert!(result.is_err());
    }

    #[test]
    fn mgr_show_hide() {
        let mut mgr = WindowManager::new();
        let id = mgr.create(main_frame_config()).unwrap();
        mgr.show(id).unwrap();
        assert_eq!(mgr.get(id).unwrap().state(), WindowState::Visible);
        mgr.hide(id).unwrap();
        assert_eq!(mgr.get(id).unwrap().state(), WindowState::Hidden);
    }

    #[test]
    fn mgr_show_nonexistent_fails() {
        let mut mgr = WindowManager::new();
        let fake_id = WindowId::next();
        assert!(mgr.show(fake_id).is_err());
    }

    #[test]
    fn mgr_minimize_maximize_restore() {
        let mut mgr = WindowManager::new();
        let id = mgr.create(main_frame_config()).unwrap();
        mgr.show(id).unwrap();
        mgr.minimize(id).unwrap();
        assert_eq!(mgr.get(id).unwrap().state(), WindowState::Minimized);
        mgr.restore(id).unwrap();
        mgr.maximize(id).unwrap();
        assert_eq!(mgr.get(id).unwrap().state(), WindowState::Maximized);
        mgr.restore(id).unwrap();
        assert_eq!(mgr.get(id).unwrap().state(), WindowState::Visible);
    }

    #[test]
    fn mgr_destroy_cascades_to_children() {
        let mut mgr = WindowManager::new();
        let parent_id = mgr.create(main_frame_config()).unwrap();

        let child1 = mgr.create_child(
            WindowConfig::new("Notebook", WindowKind::Notebook),
            parent_id,
        ).unwrap();
        let child2 = mgr.create_child(
            WindowConfig::new("Tree", WindowKind::TreeControl),
            parent_id,
        ).unwrap();

        assert_eq!(mgr.alive_count(), 3);

        // Destroy parent → children should be destroyed too
        let destroyed = mgr.destroy(parent_id).unwrap();
        assert_eq!(destroyed.len(), 3); // 2 children + parent
        assert_eq!(mgr.alive_count(), 0);

        // Verify all are destroyed
        assert_eq!(mgr.get(parent_id).unwrap().state(), WindowState::Destroyed);
        assert_eq!(mgr.get(child1).unwrap().state(), WindowState::Destroyed);
        assert_eq!(mgr.get(child2).unwrap().state(), WindowState::Destroyed);
    }

    #[test]
    fn mgr_destroy_nonexistent_fails() {
        let mut mgr = WindowManager::new();
        let fake_id = WindowId::next();
        assert!(mgr.destroy(fake_id).is_err());
    }

    #[test]
    fn mgr_create_child_of_destroyed_parent_fails() {
        let mut mgr = WindowManager::new();
        let parent_id = mgr.create(main_frame_config()).unwrap();
        mgr.destroy(parent_id).unwrap();

        let result = mgr.create_child(
            WindowConfig::new("Child", WindowKind::Panel),
            parent_id,
        );
        assert!(result.is_err());
    }

    #[test]
    fn mgr_find_by_kind() {
        let mut mgr = WindowManager::new();
        let f1 = mgr.create(WindowConfig::new("Frame1", WindowKind::MainFrame)).unwrap();
        let f2 = mgr.create(WindowConfig::new("Frame2", WindowKind::MainFrame)).unwrap();
        let nb = mgr.create(WindowConfig::new("Notebook", WindowKind::Notebook)).unwrap();

        let frames = mgr.find_by_kind(WindowKind::MainFrame);
        assert_eq!(frames.len(), 2);
        assert!(frames.contains(&f1));
        assert!(frames.contains(&f2));

        let notebooks = mgr.find_by_kind(WindowKind::Notebook);
        assert_eq!(notebooks.len(), 1);
        assert!(notebooks.contains(&nb));
    }

    #[test]
    fn mgr_children_of() {
        let mut mgr = WindowManager::new();
        let parent_id = mgr.create(main_frame_config()).unwrap();
        let c1 = mgr.create_child(
            WindowConfig::new("C1", WindowKind::Notebook), parent_id
        ).unwrap();
        let c2 = mgr.create_child(
            WindowConfig::new("C2", WindowKind::TreeControl), parent_id
        ).unwrap();

        let children = mgr.children_of(parent_id);
        assert_eq!(children.len(), 2);
        assert!(children.contains(&c1));
        assert!(children.contains(&c2));

        // Non-existent parent has no children
        let fake_id = WindowId::next();
        assert!(mgr.children_of(fake_id).is_empty());
    }

    #[test]
    fn mgr_destroy_already_destroyed_returns_empty() {
        let mut mgr = WindowManager::new();
        let id = mgr.create(main_frame_config()).unwrap();
        mgr.destroy(id).unwrap();
        // Destroy again — should return empty (already destroyed)
        let destroyed = mgr.destroy(id).unwrap();
        assert!(destroyed.is_empty());
    }

    #[test]
    fn mgr_full_main_window_layout() {
        let mut mgr = WindowManager::new();

        // Create the main frame
        let frame = mgr.create(
            WindowConfig::new("Orca", WindowKind::MainFrame)
                .with_size(1200, 800)
                .with_style(WindowStyle::DEFAULT
                    .with(WindowStyle::RESIZABLE)
                    .with(WindowStyle::MAXIMIZE_BUTTON)
                    .with(WindowStyle::MINIMIZE_BUTTON)
                    .with(WindowStyle::CLOSE_BUTTON))
        ).unwrap();

        // Add notebook, tree, status bar as children
        let notebook = mgr.create_child(
            WindowConfig::new("Tabs", WindowKind::Notebook), frame
        ).unwrap();
        let tree = mgr.create_child(
            WindowConfig::new("Projects", WindowKind::TreeControl), frame
        ).unwrap();
        let status = mgr.create_child(
            WindowConfig::new("Status", WindowKind::StatusBar), frame
        ).unwrap();

        assert_eq!(mgr.alive_count(), 4);
        assert_eq!(mgr.children_of(frame).len(), 3);

        // Show the main frame → children still hidden
        mgr.show(frame).unwrap();
        assert_eq!(mgr.get(frame).unwrap().state(), WindowState::Visible);

        // Show all children
        mgr.show(notebook).unwrap();
        mgr.show(tree).unwrap();
        mgr.show(status).unwrap();

        // All visible
        assert_eq!(mgr.find_by_kind(WindowKind::MainFrame).len(), 1);
        assert_eq!(mgr.find_by_kind(WindowKind::Notebook).len(), 1);

        // Destroy main → all go down
        let destroyed = mgr.destroy(frame).unwrap();
        assert_eq!(destroyed.len(), 4);
        assert_eq!(mgr.alive_count(), 0);
    }

    // ─── Error-path tests ───

    #[test]
    fn err_create_rejects_empty_title() {
        let mut mgr = WindowManager::new();
        let cfg = WindowConfig::new("", WindowKind::MainFrame);
        let result = mgr.create(cfg);
        assert!(result.is_err());
    }

    #[test]
    fn err_create_rejects_zero_width() {
        let mut mgr = WindowManager::new();
        let cfg = WindowConfig::new("W", WindowKind::MainFrame).with_size(0, 100);
        assert!(mgr.create(cfg).is_err());
    }

    #[test]
    fn err_create_child_nonexistent_parent() {
        let mut mgr = WindowManager::new();
        let fake_parent = WindowId::next();
        let cfg = WindowConfig::new("Child", WindowKind::Panel).with_size(100, 100);
        let result = mgr.create_child(cfg, fake_parent);
        // Parent doesn't exist → WindowNotFound
        assert!(result.is_err());
    }

    #[test]
    fn err_create_child_destroyed_parent() {
        let mut mgr = WindowManager::new();
        let parent_id = mgr.create(
            WindowConfig::new("Parent", WindowKind::MainFrame).with_size(200, 200)
        ).unwrap();
        // Destroy the parent first
        mgr.destroy(parent_id).unwrap();
        // Now try to create a child under the destroyed parent
        let cfg = WindowConfig::new("Child", WindowKind::Panel).with_size(100, 100);
        let result = mgr.create_child(cfg, parent_id);
        assert!(result.is_err());
    }

    #[test]
    fn err_window_show_after_destroy_fails() {
        let mut w = Window::new(WindowConfig::new("W", WindowKind::MainFrame));
        w.show().unwrap();
        w.destroy().unwrap();
        // Cannot show a destroyed window
        let result = w.show();
        assert!(result.is_err());
    }

    #[test]
    fn err_window_double_destroy_fails() {
        let mut w = Window::new(WindowConfig::new("W", WindowKind::MainFrame));
        w.destroy().unwrap();
        // Second destroy should fail (Destroyed → Destroyed is invalid)
        let result = w.destroy();
        assert!(result.is_err());
    }

    #[test]
    fn err_window_hide_after_destroy_fails() {
        let mut w = Window::new(WindowConfig::new("W", WindowKind::MainFrame));
        w.show().unwrap();
        w.destroy().unwrap();
        let result = w.hide();
        assert!(result.is_err());
    }

    #[test]
    fn err_mgr_destroy_nonexistent_returns_err() {
        let mut mgr = WindowManager::new();
        let fake_id = WindowId::next();
        assert!(mgr.destroy(fake_id).is_err());
    }

    #[test]
    fn err_state_visible_to_visible_is_ok() {
        // Visible → Visible should succeed (idempotent show)
        let result = WindowState::Visible.transition_to(WindowState::Visible);
        assert!(result.is_ok());
    }

    #[test]
    fn err_state_destroyed_to_minimized_fails() {
        let result = WindowState::Destroyed.transition_to(WindowState::Minimized);
        assert!(result.is_err());
    }

    #[test]
    fn err_state_destroyed_to_maximized_fails() {
        let result = WindowState::Destroyed.transition_to(WindowState::Maximized);
        assert!(result.is_err());
    }

    #[test]
    fn err_state_destroyed_to_hidden_fails() {
        let result = WindowState::Destroyed.transition_to(WindowState::Hidden);
        assert!(result.is_err());
    }
}
