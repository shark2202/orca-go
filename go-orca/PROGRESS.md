# Terminal Crate TDD Progress

## Project: D:/orca-go/go-orca
## BBS Task: terminal-native (C2) TDD

### Completed
- pty.rs: Rewritten with portable-pty v0.8.1 (PtySession, clone_killer+Sync, take_writer, for-loop arg)
- grid.rs: Added DirtyRegion
- mouse.rs: SGR-1006 mouse input
- renderer.rs: TextRenderer (no changes needed)
- lib.rs: Has pty/grid/vte_handler/mouse/renderer/session modules
- Integration tests: Rewritten for PtySession API

### Current Blockers (3 compilation errors)
1. **session.rs:9,31,39** - `PtyProcess` should be `PtySession` (old name from before rename)
2. **vte_handler.rs:103** - `esc_dispatch` has `char` param, vte 0.14.1 uses `u8`
3. **vte_handler.rs:108** - Borrow conflict: `self.parser.advance(&mut Adapter{handler: self})` borrows self mutably twice

### Fix Plan
1. session.rs: Replace PtyProcess→PtySession, remove `PtyProcess::new()` call (use `spawn` instead)
2. vte_handler.rs: Change `action: char` → `action: u8` in esc_dispatch, hook
3. vte_handler.rs: Use `std::mem::replace` to take parser out, advance, put back (or restructure)

### Test Status
- 23/24 unit tests pass (before vte_handler errors appeared)
- Only `test_pty_kill` fails at runtime (kill returns Err on Windows)

### Key API: PtySession
- `spawn(cmd, args, size)` → Result<Self, PtyError>
- `spawn_default_shell(size)` → Result<Self, PtyError>
- `write(&mut self, &[u8])`, `write_str(&mut self, &str)`
- `read(&mut self, &mut [u8])` → Result<usize, PtyError>
- `resize(&mut self, PtySize)`, `size(&self) -> PtySize`
- `is_alive(&mut self) -> bool`
- `kill(&mut self) -> Result<(), PtyError>`
- `process_id(&self) -> Option<u32>`
