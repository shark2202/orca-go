use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::{GuiError, GuiResult};
use crate::window::WindowId;

// ─── Handler ID ──────────────────────────────────────────────

/// Unique identifier for an event handler subscription.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HandlerId(u64);

impl HandlerId {
    pub(crate) fn next() -> Self {
        static COUNTER: AtomicU64 = AtomicU64::new(1);
        HandlerId(COUNTER.fetch_add(1, Ordering::Relaxed))
    }
}

// ─── Event Categories ────────────────────────────────────────

/// Broad category an event belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EventCategory {
    Window,
    Mouse,
    Keyboard,
    Menu,
    Custom,
}




// ─── Event Types ─────────────────────────────────────────────

/// Window lifecycle events.
#[derive(Debug, Clone, PartialEq)]
pub enum WindowEvent {
    Created(WindowId),
    Shown(WindowId),
    Hidden(WindowId),
    Minimized(WindowId),
    Maximized(WindowId),
    Restored(WindowId),
    CloseRequested(WindowId),
    Destroyed(WindowId),
    Resized {
        id: WindowId,
        width: u32,
        height: u32,
    },
    Moved {
        id: WindowId,
        x: i32,
        y: i32,
    },
    FocusGained(WindowId),
    FocusLost(WindowId),
    TitleChanged {
        id: WindowId,
        title: String,
    },
}

/// Mouse button identifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Other(u8),
}

/// Mouse events.
#[derive(Debug, Clone, PartialEq)]
pub enum MouseEvent {
    Down {
        button: MouseButton,
        x: i32,
        y: i32,
    },
    Up {
        button: MouseButton,
        x: i32,
        y: i32,
    },
    Move {
        x: i32,
        y: i32,
    },
    Enter,
    Leave,
    Wheel {
        delta: i32,
        x: i32,
        y: i32,
    },
    DoubleClick {
        button: MouseButton,
        x: i32,
        y: i32,
    },
}

/// Key code — logical key identity (not physical scancode).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyCode {
    Char(char),
    Enter,
    Escape,
    Tab,
    Backspace,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    Left,
    Right,
    Up,
    Down,
    F(u8),
    Space,
}

bitflags::bitflags! {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    /// Bitflags for keyboard modifier keys.
    pub struct KeyModifiers: u8 {
        const NONE   = 0;
        const SHIFT  = 1 << 0;
        const CTRL   = 1 << 1;
        const ALT    = 1 << 2;
        const META   = 1 << 3;
    }
}

/// Keyboard events.
#[derive(Debug, Clone, PartialEq)]
pub enum KeyboardEvent {
    KeyDown {
        key: KeyCode,
        modifiers: KeyModifiers,
    },
    KeyUp {
        key: KeyCode,
        modifiers: KeyModifiers,
    },
    Char {
        ch: char,
        modifiers: KeyModifiers,
    },
}

/// Menu action identifiers for the workbench menu bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MenuAction {
    NewTerminal,
    NewBrowser,
    NewDesktop,
    CloseTab,
    CloseWindow,
    Quit,
    Preferences,
    OpenProject,
    About,
}

/// General-purpose GUI events that don't fit the narrow Window/Mouse/Keyboard
/// categories but are still produced by GUI widgets (menus, sidebar, tabs …).
#[derive(Debug, Clone, PartialEq)]
pub enum GuiEvent {
    /// A menu item was activated.
    MenuAction(MenuAction),
    /// A sidebar node was selected.
    SidebarSelect { node_id: u64 },
    /// A tab was activated.
    TabActivated { tab_id: String },
}

/// Top-level event type.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Window(WindowEvent),
    Mouse(MouseEvent),
    Keyboard(KeyboardEvent),
    Menu(MenuAction),
    Custom {
        name: String,
        data: String,
    },
}

impl Event {
    /// Which category does this event belong to?
    pub fn category(&self) -> EventCategory {
        match self {
            Event::Window(_) => EventCategory::Window,
            Event::Mouse(_) => EventCategory::Mouse,
            Event::Keyboard(_) => EventCategory::Keyboard,
            Event::Menu(_) => EventCategory::Custom,
            Event::Custom { .. } => EventCategory::Custom,
        }
    }

    /// If this is a window event targeting a specific window, return its id.
    pub fn target_window(&self) -> Option<WindowId> {
        match self {
            Event::Window(we) => match we {
                WindowEvent::Created(id)
                | WindowEvent::Shown(id)
                | WindowEvent::Hidden(id)
                | WindowEvent::Minimized(id)
                | WindowEvent::Maximized(id)
                | WindowEvent::Restored(id)
                | WindowEvent::CloseRequested(id)
                | WindowEvent::Destroyed(id)
                | WindowEvent::FocusGained(id)
                | WindowEvent::FocusLost(id) => Some(*id),
                WindowEvent::Resized { id, .. }
                | WindowEvent::Moved { id, .. }
                | WindowEvent::TitleChanged { id, .. } => Some(*id),
            },
            _ => None,
        }
    }
}

// ─── Event Propagation ───────────────────────────────────────

/// Result returned by an event handler to control propagation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Propagation {
    /// Continue dispatching to remaining handlers.
    Continue,
    /// Stop dispatching; no further handlers will be called.
    Stop,
}

// ─── Handler Trait ───────────────────────────────────────────

/// Trait for event handlers. Implemented for `Fn(&Event) -> Propagation`.
pub trait EventHandler {
    fn handle(&self, event: &Event) -> Propagation;
}

impl<F> EventHandler for F
where
    F: Fn(&Event) -> Propagation,
{
    fn handle(&self, event: &Event) -> Propagation {
        self(event)
    }
}

// ─── EventBus ────────────────────────────────────────────────

/// Subscription filter: which events a handler is interested in.
#[derive(Debug, Clone)]
pub enum EventFilter {
    /// Receive all events.
    All,
    /// Only events of a specific category.
    Category(EventCategory),
    /// Only events targeting a specific window.
    Window(WindowId),
    /// Only custom events with a given name.
    CustomName(String),
}

impl EventFilter {
    fn matches(&self, event: &Event) -> bool {
        match self {
            EventFilter::All => true,
            EventFilter::Category(cat) => event.category() == *cat,
            EventFilter::Window(wid) => event.target_window() == Some(*wid),
            EventFilter::CustomName(name) => match event {
                Event::Custom { name: n, .. } => n == name,
                _ => false,
            },
        }
    }
}

struct Subscription {
    handler: Box<dyn Fn(&Event) -> Propagation>,
    filter: EventFilter,
}

/// Central event bus for pub/sub event dispatch.
///
/// Handlers are stored as `Fn(&Event) -> Propagation` closures.
/// `emit()` dispatches to matching handlers in insertion order;
/// if any handler returns `Propagation::Stop`, no further handlers run.
pub struct EventBus {
    subscriptions: BTreeMap<HandlerId, Subscription>,
    /// Emission counter for statistics.
    emit_count: RefCell<u64>,
}

impl EventBus {
    /// Create an empty event bus.
    pub fn new() -> Self {
        Self {
            subscriptions: BTreeMap::new(),
            emit_count: RefCell::new(0),
        }
    }

    /// Subscribe a handler with a filter. Returns a `HandlerId` for later unsubscription.
    pub fn subscribe<H>(&mut self, filter: EventFilter, handler: H) -> HandlerId
    where
        H: Fn(&Event) -> Propagation + 'static,
    {
        let id = HandlerId::next();
        self.subscriptions.insert(
            id,
            Subscription {
                handler: Box::new(handler),
                filter,
            },
        );
        id
    }

    /// Unsubscribe a previously registered handler.
    pub fn unsubscribe(&mut self, id: HandlerId) -> GuiResult<()> {
        if self.subscriptions.remove(&id).is_some() {
            Ok(())
        } else {
            Err(GuiError::InvalidOperation(format!(
                "handler {:?} not found",
                id
            )))
        }
    }

    /// Emit an event. Returns the number of handlers that were invoked.
    pub fn emit(&self, event: &Event) -> usize {
        *self.emit_count.borrow_mut() += 1;
        let mut invoked = 0;
        let keys: Vec<HandlerId> = self.subscriptions.keys().copied().collect();
        for key in keys {
            if let Some(sub) = self.subscriptions.get(&key) {
                if sub.filter.matches(event) {
                    invoked += 1;
                    if sub.handler.as_ref()(event) == Propagation::Stop {
                        break;
                    }
                }
            }
        }
        invoked
    }

    /// Number of active subscriptions.
    pub fn subscriber_count(&self) -> usize {
        self.subscriptions.len()
    }

    /// Total number of emit() calls since creation.
    pub fn emit_count(&self) -> u64 {
        *self.emit_count.borrow()
    }

    /// Remove all subscriptions.
    pub fn clear(&mut self) {
        self.subscriptions.clear();
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

// ─── Tests ───────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::window::WindowId as WId;
    use std::cell::RefCell;
    use std::rc::Rc;

    // ── HandlerId ──

    #[test]
    fn handler_id_unique() {
        let a = HandlerId::next();
        let b = HandlerId::next();
        assert_ne!(a, b);
    }

    // ── EventCategory ──

    #[test]
    fn event_category_from_event() {
        let id = WId::next();
        assert_eq!(Event::Window(WindowEvent::Created(id)).category(), EventCategory::Window);
        assert_eq!(Event::Mouse(MouseEvent::Move { x: 0, y: 0 }).category(), EventCategory::Mouse);
        assert_eq!(
            Event::Keyboard(KeyboardEvent::KeyDown {
                key: KeyCode::Enter,
                modifiers: KeyModifiers::NONE,
            })
            .category(),
            EventCategory::Keyboard
        );
        assert_eq!(
            Event::Custom { name: "x".into(), data: "".into() }.category(),
            EventCategory::Custom
        );
    }

    // ── Event::target_window ──

    #[test]
    fn target_window_returns_id_for_window_events() {
        let id = WId::next();
        assert_eq!(Event::Window(WindowEvent::Shown(id)).target_window(), Some(id));
        assert_eq!(
            Event::Window(WindowEvent::Resized { id, width: 100, height: 200 }).target_window(),
            Some(id)
        );
        assert_eq!(Event::Mouse(MouseEvent::Move { x: 0, y: 0 }).target_window(), None);
    }

    // ── KeyModifiers ──

    #[test]
    fn key_modifiers_bitflags() {
        let mods = KeyModifiers::SHIFT | KeyModifiers::CTRL;
        assert!(mods.contains(KeyModifiers::SHIFT));
        assert!(mods.contains(KeyModifiers::CTRL));
        assert!(!mods.contains(KeyModifiers::ALT));
    }

    // ── EventFilter::matches ──

    #[test]
    fn filter_all_matches_everything() {
        let id = WId::next();
        assert!(EventFilter::All.matches(&Event::Window(WindowEvent::Created(id))));
        assert!(EventFilter::All.matches(&Event::Mouse(MouseEvent::Enter)));
    }

    #[test]
    fn filter_category_matches_correctly() {
        let id = WId::next();
        assert!(EventFilter::Category(EventCategory::Window).matches(&Event::Window(WindowEvent::Destroyed(id))));
        assert!(!EventFilter::Category(EventCategory::Window).matches(&Event::Mouse(MouseEvent::Leave)));
    }

    #[test]
    fn filter_window_matches_target() {
        let id_a = WId::next();
        let id_b = WId::next();
        assert!(EventFilter::Window(id_a).matches(&Event::Window(WindowEvent::Shown(id_a))));
        assert!(!EventFilter::Window(id_a).matches(&Event::Window(WindowEvent::Shown(id_b))));
    }

    #[test]
    fn filter_custom_name_matches() {
        let ev = Event::Custom { name: "my-event".into(), data: "payload".into() };
        assert!(EventFilter::CustomName("my-event".into()).matches(&ev));
        assert!(!EventFilter::CustomName("other".into()).matches(&ev));
    }

    // ── EventBus: subscribe / unsubscribe ──

    #[test]
    fn bus_subscribe_returns_unique_ids() {
        let mut bus = EventBus::new();
        let a = bus.subscribe(EventFilter::All, |_| Propagation::Continue);
        let b = bus.subscribe(EventFilter::All, |_| Propagation::Continue);
        assert_ne!(a, b);
        assert_eq!(bus.subscriber_count(), 2);
    }

    #[test]
    fn bus_unsubscribe_removes_handler() {
        let mut bus = EventBus::new();
        let id = bus.subscribe(EventFilter::All, |_| Propagation::Continue);
        assert_eq!(bus.subscriber_count(), 1);
        bus.unsubscribe(id).unwrap();
        assert_eq!(bus.subscriber_count(), 0);
    }

    #[test]
    fn bus_unsubscribe_missing_returns_error() {
        let mut bus = EventBus::new();
        let fake = HandlerId::next();
        let err = bus.unsubscribe(fake).unwrap_err();
        match err {
            GuiError::InvalidOperation(_) => {}
            other => panic!("expected InvalidOperation, got {:?}", other),
        }
    }

    // ── EventBus: emit ──

    #[test]
    fn bus_emit_with_no_subscribers() {
        let bus = EventBus::new();
        let invoked = bus.emit(&Event::Mouse(MouseEvent::Enter));
        assert_eq!(invoked, 0);
    }

    #[test]
    fn bus_emit_dispatches_to_matching_handler() {
        let mut bus = EventBus::new();
        let received = Rc::new(RefCell::new(false));
        let r = received.clone();
        bus.subscribe(EventFilter::Category(EventCategory::Mouse), move |_| {
            *r.borrow_mut() = true;
            Propagation::Continue
        });

        let invoked = bus.emit(&Event::Mouse(MouseEvent::Enter));
        assert_eq!(invoked, 1);
        assert!(*received.borrow());
    }

    #[test]
    fn bus_emit_skips_non_matching_handler() {
        let mut bus = EventBus::new();
        let received = Rc::new(RefCell::new(false));
        let r = received.clone();
        bus.subscribe(EventFilter::Category(EventCategory::Keyboard), move |_| {
            *r.borrow_mut() = true;
            Propagation::Continue
        });
        let invoked = bus.emit(&Event::Mouse(MouseEvent::Move { x: 1, y: 2 }));
        assert_eq!(invoked, 0);
        assert!(!*received.borrow());
    }

    #[test]
    fn bus_emit_multiple_handlers() {
        let mut bus = EventBus::new();
        let count = Rc::new(RefCell::new(0u32));
        let c1 = count.clone();
        bus.subscribe(EventFilter::All, move |_| {
            *c1.borrow_mut() += 1;
            Propagation::Continue
        });
        let c2 = count.clone();
        bus.subscribe(EventFilter::All, move |_| {
            *c2.borrow_mut() += 10;
            Propagation::Continue
        });
        let invoked = bus.emit(&Event::Window(WindowEvent::Shown(WId::next())));
        assert_eq!(invoked, 2);
        assert_eq!(*count.borrow(), 11); // 1 + 10
    }

    #[test]
    fn bus_emit_stop_propagation() {
        let mut bus = EventBus::new();
        let second_called = Rc::new(RefCell::new(false));
        bus.subscribe(EventFilter::All, |_| Propagation::Stop);
        let s = second_called.clone();
        bus.subscribe(EventFilter::All, move |_| {
            *s.borrow_mut() = true;
            Propagation::Continue
        });
        let invoked = bus.emit(&Event::Custom {
            name: "test".into(),
            data: "".into(),
        });
        // Only the first handler runs; it stops propagation
        assert_eq!(invoked, 1);
        assert!(!*second_called.borrow());
    }

    #[test]
    fn bus_emit_count_increments() {
        let bus = EventBus::new();
        assert_eq!(bus.emit_count(), 0);
        bus.emit(&Event::Window(WindowEvent::Created(WId::next())));
        assert_eq!(bus.emit_count(), 1);
        bus.emit(&Event::Mouse(MouseEvent::Move { x: 0, y: 0 }));
        assert_eq!(bus.emit_count(), 2);
    }

    // ── EventBus: clear ──

    #[test]
    fn bus_clear_removes_all() {
        let mut bus = EventBus::new();
        bus.subscribe(EventFilter::All, |_| Propagation::Continue);
        bus.subscribe(EventFilter::All, |_| Propagation::Continue);
        assert_eq!(bus.subscriber_count(), 2);
        bus.clear();
        assert_eq!(bus.subscriber_count(), 0);
    }

    // ── EventBus: window filter dispatch ──

    #[test]
    fn bus_window_filter_dispatches_to_correct_window() {
        let mut bus = EventBus::new();
        let id_a = WId::next();
        let id_b = WId::next();
        let received_a = Rc::new(RefCell::new(false));
        let received_b = Rc::new(RefCell::new(false));

        let ra = received_a.clone();
        bus.subscribe(EventFilter::Window(id_a), move |_| {
            *ra.borrow_mut() = true;
            Propagation::Continue
        });
        let rb = received_b.clone();
        bus.subscribe(EventFilter::Window(id_b), move |_| {
            *rb.borrow_mut() = true;
            Propagation::Continue
        });

        bus.emit(&Event::Window(WindowEvent::Destroyed(id_a)));
        assert!(*received_a.borrow());
        assert!(!*received_b.borrow());
    }

    // ── Integration: event roundtrip ──

    #[test]
    fn integration_event_bus_with_window_events() {
        let mut bus = EventBus::new();
        let events: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(vec![]));

        let id = WId::next();
        let ev = events.clone();
        bus.subscribe(EventFilter::Window(id), move |e| {
            let label = match e {
                Event::Window(WindowEvent::Shown(_)) => "shown",
                Event::Window(WindowEvent::Hidden(_)) => "hidden",
                Event::Window(WindowEvent::Destroyed(_)) => "destroyed",
                _ => "other",
            };
            ev.borrow_mut().push(label.into());
            Propagation::Continue
        });

        bus.emit(&Event::Window(WindowEvent::Shown(id)));
        bus.emit(&Event::Window(WindowEvent::Hidden(id)));
        bus.emit(&Event::Window(WindowEvent::Destroyed(id)));

        assert_eq!(
            *events.borrow(),
            vec!["shown".to_string(), "hidden".to_string(), "destroyed".to_string()]
        );
    }

    // ─── Error-path tests ───

    #[test]
    fn err_unsubscribe_twice_second_fails() {
        let mut bus = EventBus::new();
        let id = bus.subscribe(EventFilter::All, |_| Propagation::Continue);
        bus.unsubscribe(id).unwrap();
        // Second unsubscribe of same handler should fail
        let result = bus.unsubscribe(id);
        assert!(result.is_err());
    }

    #[test]
    fn err_emit_after_clear_returns_zero() {
        let mut bus = EventBus::new();
        bus.subscribe(EventFilter::All, |_| Propagation::Continue);
        bus.clear();
        let invoked = bus.emit(&Event::Mouse(MouseEvent::Enter));
        assert_eq!(invoked, 0);
    }

    #[test]
    fn err_emit_to_category_with_no_matching_handler() {
        let mut bus = EventBus::new();
        // Subscribe only to Window events
        bus.subscribe(EventFilter::Category(EventCategory::Window), |_| Propagation::Continue);
        // Emit a Mouse event — no matching handler
        let invoked = bus.emit(&Event::Mouse(MouseEvent::Leave));
        assert_eq!(invoked, 0);
    }

    #[test]
    fn err_unsubscribe_never_subscribed_fails() {
        let mut bus = EventBus::new();
        let fake = HandlerId::next();
        assert!(bus.unsubscribe(fake).is_err());
    }
}
