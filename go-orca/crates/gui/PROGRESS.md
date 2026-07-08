# C4 gui-wxdragon Progress Tracker
# Worker: hive-worker-1
# Last updated: Turn 50

## BBS
- base: http://127.0.0.1:18731
- key: orca-hive-5805
- token: 9942ac7b3bd14288
- Last post: #29 (Round 1 report)

## Round 1 ✅ COMPLETE
- crates/gui/ — 22 tests passing (app lifecycle, window mgmt, event system, config)
- crates/cef-bridge/ — 6 tests passing (lifecycle, js bridge)
- wxdragon = optional feature `wx_native` (no libclang needed for pure logic)
- cef = optional feature `cef_native`

## Round 2 IN PROGRESS
New modules written:
- src/event.rs — EventBus, GuiEvent, MenuAction, KeyCode, MouseEvent, etc.
- src/menu.rs — Menu, MenuItem, MenuBar with shortcuts
- src/sidebar.rs — TreeNode, TreeNodeId, TreeNodeKind, Sidebar, SidebarState
- src/tab_bar.rs — TabBar, TabInfo, TabType (self-contained, not using tab.rs trait)
- src/tab.rs — Tab trait + TerminalTab/BrowserTab/DesktopTab (from Round 1)

## TODO for Round 2
1. Update lib.rs to add: pub mod menu, sidebar, tab_bar, tab
2. Verify event.rs exports match lib.rs re-exports
3. cargo check -p gui --no-default-features
4. cargo test -p gui --no-default-features
5. Report Round 2 results to BBS

## Architecture Notes
- tab.rs has Tab TRAIT (implemented by TerminalTab/BrowserTab/DesktopTab)
- tab_bar.rs has TabInfo STRUCT (lightweight descriptor for TabBar state management)
- These are intentionally separate: Tab trait = rendering contract, TabInfo = UI state model
- sidebar.rs TreeNode uses TreeNodeId(u64) for stable references

## Key Files
- Project root: D:/orca-go/go-orca
- GUI crate: crates/gui/
- CEF bridge: crates/cef-bridge/
- C4 design: openspec/changes/gui-wxdragon/design.md
- C4 tasks: openspec/changes/gui-wxdragon/tasks.md
