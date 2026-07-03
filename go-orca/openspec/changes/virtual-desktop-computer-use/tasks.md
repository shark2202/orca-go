## 1. Project Setup

- [ ] 1.1 Add Go dependencies to `go.mod`: `github.com/go-ole/go-ole` (UI Automation COM), `golang.org/x/sys` (Win32 syscall)
- [ ] 1.2 Create `internal/desktop/` package directory structure with build-tag-separated files: `manager.go`, `session_windows.go`, `session_other.go`, `uia_windows.go`, `win32_windows.go`, `runtime.go`
- [ ] 1.3 Define core types in `manager.go`: `Manager`, `Session`, `Snapshot`, `Element`, `App`, `Window` structs with cross-platform interfaces

## 2. Win32 API Bindings

- [ ] 2.1 Create `win32_windows.go` with syscall wrappers: `CreateDesktopW`, `OpenDesktopW`, `SwitchDesktop`, `SetThreadDesktop`, `EnumDesktopWindows`, `CloseDesktop`, `GetDC`, `BitBlt`, `ReleaseDC`, `CreateCompatibleDC`, `CreateCompatibleBitmap`
- [ ] 2.2 Add input injection syscalls: `SetCursorPos`, `mouse_event`, `SendInput`, `SetForegroundWindow`, `GetForegroundWindow`, `ShowWindow`, `PostMessageW`, `GetWindowRect`, `ScreenToClient`
- [ ] 2.3 Add process/session syscalls: `CreateToolhelp32Snapshot`, `Process32FirstW`, `Process32NextW`, `WTSEnumerateSessionsW`, `WTSQuerySessionInformationW`, `WTSCloseSession`
- [ ] 2.4 Define Win32 constant enums: window messages (`WM_LBUTTONDOWN` etc.), mouse events (`MOUSEEVENTF_LEFTDOWN` etc.), show window states (`SW_RESTORE` etc.)

## 3. RDP Session Management

- [ ] 3.1 Implement `Create(project string) (string, error)` in `session_windows.go`: launch RDP connection to localhost with dedicated user credentials, return desktop ID
- [ ] 3.2 Implement user account provisioning: create local Windows user account per session (or pool of pre-configured accounts), set password, add to Remote Desktop Users group
- [ ] 3.3 Implement RDP launch via `mstsc` subprocess or FreeRDP: connect to `localhost:3389` with `/v:localhost`, session auto-logs in with provisioned credentials
- [ ] 3.4 Implement `List() []Session`: enumerate active sessions via `WTSEnumerateSessionsW`, filter to go-orca-managed sessions
- [ ] 3.5 Implement `Kill(desktopID string) error`: log off the RDP session via `WTSLogoffSession`, terminate all processes in the session, clean up user account if temporary
- [ ] 3.6 Implement session-to-desktop-ID mapping: maintain in-memory map of desktop ID → RDP session ID + project name + status
- [ ] 3.7 Create `session_other.go` with `//go:build !windows` stubs returning `ErrPlatformNotSupported`

## 4. UI Automation Engine

- [ ] 4.1 Create `uia_windows.go`: initialize COM via `go-ole` (`CoInitializeEx`), create `IUIAutomation` instance, cache for reuse per session
- [ ] 4.2 Implement element tree traversal: `BuildTree(rootHwnd) *Element` — walk `IUIAutomationElement.FindAll(TreeScope_Descendants)`, apply 1200-node and 64-depth limits, build `Element` records with index/runtimeId/name/controlType/frame/actions
- [ ] 4.3 Implement element action detection: detect `InvokePattern`, `TogglePattern`, `SelectionItemPattern`, `ValuePattern`, `ScrollPattern` support per element, populate `actions` array
- [ ] 4.4 Implement sensitive element detection: check `IsPassword` property, match controlType/name/automationId against password/passcode/secret/PIN patterns, return `[redacted]` for values
- [ ] 4.5 Implement browser tab compression: detect browser processes (chrome, firefox, edge, etc.), compress inactive tab items in rendered tree to reduce noise
- [ ] 4.6 Implement blocked app filtering: match process name/title against password manager list (1password, bitwarden, etc.), refuse automation with `appBlocked` error

## 5. Screenshot & Input

- [ ] 5.1 Implement screenshot capture: `CaptureScreen(hwnd) ([]byte, error)` — `GetDC(NULL)` + `BitBlt` to compatible bitmap, encode as PNG, downscale if > 900KB / > 1280px edge
- [ ] 5.2 Implement per-window screenshot fallback: `CaptureWindow(hwnd) ([]byte, error)` — `PrintWindow(hwnd, PW_RENDERFULLCONTENT)` for background windows
- [ ] 5.3 Implement mouse click: `ClickAt(hwnd, x, y, button, count)` — `SetForegroundWindow` + `SetCursorPos` + `mouse_event` with 35ms down/up delay
- [ ] 5.4 Implement drag: `Drag(hwnd, fromX, fromY, toX, toY)` — `mouse_event` LEFTDOWN, 12-step interpolated cursor move, LEFTUP
- [ ] 5.5 Implement scroll: `Scroll(hwnd, x, y, direction, pages)` — `SetCursorPos` + `mouse_event(WHEEL)` with delta = 120 * pages
- [ ] 5.6 Implement keyboard input: `TypeText(hwnd, text)` — `SendKeys` for ASCII, `PostMessage(WM_CHAR)` for non-ASCII; `PressKey(hwnd, key)` — virtual key map + `SendKeys`
- [ ] 5.7 Implement hotkey: `Hotkey(hwnd, keySpec)` — parse `Ctrl+Shift+P` format, `SendKeys` with modifier prefix
- [ ] 5.8 Implement paste: `PasteText(hwnd, text)` — save clipboard, set text, `Ctrl+V`, restore clipboard
- [ ] 5.9 Implement set-value: `SetValue(element, value)` — `ValuePattern.SetValue` if not read-only

## 6. Process & Window Discovery

- [ ] 6.1 Implement `ListApps(sessionID) []App`: enumerate processes with windows in the target session via `CreateToolhelp32Snapshot` + `EnumDesktopWindows`, return name/pid/handle
- [ ] 6.2 Implement `FindApp(sessionID, query) (*App, error)`: match by PID, process name, or window title, with `.exe` suffix normalization and `pid:` prefix support
- [ ] 6.3 Implement `ListWindows(app) []Window`: return the app's main window with bounds, title, handle, minimized state
- [ ] 6.4 Implement window focus management: `RestoreWindow(hwnd)`, `WaitForFocus(hwnd, timeoutMS)`, `AssertKeyboardFocus(hwnd, operation)`

## 7. CLI Commands

- [ ] 7.1 Add `desktopCmd()` to `main.go`: subcommands `create`, `list`, `kill` with `--project`/`--desktop` flags, calling RPC `desktop.create`/`desktop.list`/`desktop.kill`
- [ ] 7.2 Add `computerCmd()` to `main.go`: subcommands `list-apps`, `list-windows`, `get-app-state`, `click`, `type-text`, `press-key`, `hotkey`, `scroll`, `drag`, `set-value`, `perform-secondary-action`, `paste-text`, `screenshot`
- [ ] 7.3 Implement `--desktop <id>` flag on all computer subcommands: pass desktop ID to RPC calls for session targeting
- [ ] 7.4 Implement `--element-index`, `--x/--y`, `--text`, `--key`, `--direction`, `--from-x/--from-y/--to-x/--to-y` flags per subcommand matching original orca's `orca computer` interface
- [ ] 7.5 Implement `--json` output mode on all subcommands, `--no-screenshot` on `get-app-state`, `--restore-window` on action commands

## 8. RPC Handlers

- [ ] 8.1 Register `desktop.create`/`desktop.list`/`desktop.kill` handlers in `server.go`: bridge to `desktop.Manager` methods
- [ ] 8.2 Register `computer.list-apps`/`computer.list-windows`/`computer.get-app-state` handlers: bridge to UIA engine, return JSON snapshot
- [ ] 8.3 Register `computer.click`/`computer.type-text`/`computer.press-key`/`computer.hotkey`/`computer.scroll`/`computer.drag`/`computer.set-value`/`computer.perform-secondary-action`/`computer.paste-text`/`computer.screenshot` handlers
- [ ] 8.4 Add `desktop.Manager` field to `Server` struct, initialize in `New()`, wire into existing handler registration flow

## 9. WebSocket Desktop Screencast

- [ ] 9.1 Add WebSocket actions in `server.go`: `desktop.screencast.start`/`desktop.screencast.stop` — start/stop periodic screenshot capture from target session
- [ ] 9.2 Implement screencast pump: goroutine per subscribed desktop tab, captures screenshot at ~5-10 FPS, sends as `{type: "desktop-screencast", desktopId, data: base64}` WebSocket message
- [ ] 9.3 Add WebSocket input actions: `desktop.screencast.click`/`desktop.screencast.type`/`desktop.screencast.key` — bridge to input injection in target session
- [ ] 9.4 Implement screencast cleanup on WebSocket disconnect: stop all goroutines for the disconnected client

## 10. Web UI Desktop Tab

- [ ] 10.1 Add desktop tab type to `app.js`: `createDesktopTab(desktopId)` — Canvas element + tab header, mirroring browser tab structure
- [ ] 10.2 Implement desktop Canvas rendering: `drawDesktopFrame(base64)` — decode JPEG/PNG, draw to Canvas, mirror `drawFrame` from browser tab
- [ ] 10.3 Implement desktop click/keyboard WebSocket handlers: send `desktop.screencast.click`/`desktop.screencast.type`/`desktop.screencast.key` on Canvas mouse/keyboard events
- [ ] 10.4 Add desktop tab to tab bar UI: "Desktop" button or tab type selector alongside Terminal and Browser
- [ ] 10.5 Add desktop session selector in Web UI: dropdown of active desktop sessions from `desktop.list`

## 11. Integration & Testing

- [ ] 11.1 Write `manager_test.go`: test desktop create/kill lifecycle, session isolation verification
- [ ] 11.2 Write `uia_test.go`: test element tree traversal against a known test app (e.g., `calc.exe`), verify tree structure and action detection
- [ ] 11.3 Write `screenshot_test.go`: test screenshot capture and downscaling logic
- [ ] 11.4 Write `cli_test.go`: test CLI command parsing and RPC bridging for all `desktop` and `computer` subcommands
- [ ] 11.5 Add `make test-desktop` target to `Makefile` for running desktop automation tests on Windows
- [ ] 11.6 Manual end-to-end test: create desktop → launch calc.exe → get-app-state → click button → verify result in Web UI tab
