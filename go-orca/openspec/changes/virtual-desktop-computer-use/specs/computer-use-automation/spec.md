## ADDED Requirements

### Requirement: List apps in desktop session
The system SHALL enumerate all applications with visible windows in the specified desktop session. Each app entry SHALL include process name, PID, window title, and bundle identifier.

#### Scenario: List apps in an active session
- **WHEN** user runs `go-orca computer list-apps --desktop <id> --json`
- **THEN** system returns a JSON array of applications running in that session
- **AND** each entry includes `name`, `pid`, `bundleIdentifier`, and `bundleId`

#### Scenario: List apps in empty session
- **WHEN** no applications with windows are running in the session
- **THEN** system returns an empty JSON array

### Requirement: List windows for an app
The system SHALL enumerate all top-level windows for a specified application within a desktop session. Each window entry SHALL include window ID, title, position, and size.

#### Scenario: List windows for a multi-window app
- **WHEN** user runs `go-orca computer list-windows --desktop <id> --app <app> --json`
- **THEN** system returns a JSON array of windows for that app
- **AND** each entry includes `id`, `title`, `x`, `y`, `width`, and `height`

### Requirement: Get app state
The system SHALL return a snapshot of an application's UI state, including a screenshot (PNG base64), element tree (UI Automation), window bounds, and truncation metadata. The element tree SHALL include element index, runtime ID, control type, name, value, frame, and supported actions.

#### Scenario: Get state of a running app
- **WHEN** user runs `go-orca computer get-app-state --desktop <id> --app <app> --json`
- **THEN** system returns a JSON object with `screenshotPngBase64`, `screenshotWidth`, `screenshotHeight`, `screenshotScale`
- **AND** the object includes `elements` array with each element's `index`, `controlType`, `name`, `value`, `frame`, and `actions`
- **AND** the object includes `treeLines` array of rendered tree text
- **AND** the object includes `truncation` metadata

#### Scenario: Get state with no screenshot
- **WHEN** user runs `go-orca computer get-app-state --desktop <id> --app <app> --no-screenshot --json`
- **THEN** system returns the element tree without screenshot data

#### Scenario: Get state of non-existent app
- **WHEN** user runs `go-orca computer get-app-state --desktop <id> --app <invalid> --json`
- **THEN** system returns an `app_not_found` error

### Requirement: Click element or coordinate
The system SHALL click a UI element by element index or by window-local coordinates. For element-based clicks, the system SHALL attempt accessibility-pattern invocation first (InvokePattern, TogglePattern, SelectionItemPattern), falling back to synthetic mouse input if the pattern is not supported.

#### Scenario: Click by element index
- **WHEN** user runs `go-orca computer click --desktop <id> --app <app> --element-index <n> --json`
- **THEN** system attempts the element's primary accessibility action
- **AND** if the action is unsupported, falls back to synthetic mouse click at the element's center
- **AND** returns the updated app state snapshot

#### Scenario: Click by coordinates
- **WHEN** user runs `go-orca computer click --desktop <id> --app <app> --x 100 --y 100 --json`
- **THEN** system performs a synthetic mouse click at the window-local coordinates
- **AND** returns the updated app state snapshot

### Requirement: Type text
The system SHALL type text into the focused element of the target application. For non-ASCII characters, the system SHALL use `PostMessage(WM_CHAR)` per character. For ASCII text, the system SHALL use `SendKeys`.

#### Scenario: Type ASCII text
- **WHEN** user runs `go-orca computer type-text --desktop <id> --app <app> --text "hello" --json`
- **THEN** system sends the text to the focused element via `SendKeys`
- **AND** returns the updated app state snapshot

#### Scenario: Type non-ASCII text
- **WHEN** user runs `go-orca computer type-text --desktop <id> --app <app> --text "你好" --json`
- **THEN** system sends each character via `PostMessage(WM_CHAR)`
- **AND** returns the updated app state snapshot

### Requirement: Press key
The system SHALL press a single navigation or special key (Return, Tab, Escape, Backspace, Delete, arrows, etc.) in the target application.

#### Scenario: Press Return key
- **WHEN** user runs `go-orca computer press-key --desktop <id> --app <app> --key Return --json`
- **THEN** system sends the key press via `SendKeys`
- **AND** returns the updated app state snapshot

### Requirement: Hotkey
The system SHALL press a modifier-plus-key combination (e.g., `CmdOrCtrl+A`, `CmdOrCtrl+Shift+P`) in the target application.

#### Scenario: Press Ctrl+A
- **WHEN** user runs `go-orca computer hotkey --desktop <id> --app <app> --key CmdOrCtrl+A --json`
- **THEN** system sends the modifier chord via `SendKeys`
- **AND** returns the updated app state snapshot

### Requirement: Scroll
The system SHALL scroll vertically or horizontally at a specified element or coordinate. The scroll amount SHALL be specified in pages.

#### Scenario: Scroll down at coordinates
- **WHEN** user runs `go-orca computer scroll --desktop <id> --app <app> --x 100 --y 100 --direction down --json`
- **THEN** system injects mouse wheel events at the specified coordinates
- **AND** returns the updated app state snapshot

### Requirement: Drag
The system SHALL drag from one element or coordinate to another element or coordinate.

#### Scenario: Drag by coordinates
- **WHEN** user runs `go-orca computer drag --desktop <id> --app <app> --from-x 100 --from-y 100 --to-x 300 --to-y 300 --json`
- **THEN** system performs a synthetic drag operation via `mouse_event`
- **AND** returns the updated app state snapshot

### Requirement: Set value
The system SHALL set the value of an editable element via the UI Automation `ValuePattern`. The system SHALL reject setting values on read-only elements.

#### Scenario: Set value on editable field
- **WHEN** user runs `go-orca computer set-value --desktop <id> --app <app> --element-index <n> --value "text" --json`
- **THEN** system invokes `ValuePattern.SetValue` on the element
- **AND** returns the updated app state snapshot

#### Scenario: Set value on read-only field
- **WHEN** the target element is read-only or does not support `ValuePattern`
- **THEN** system returns a `value_not_settable` error

### Requirement: Perform secondary action
The system SHALL invoke a named accessibility action (Invoke, Select, Toggle) on a specified element.

#### Scenario: Toggle a checkbox
- **WHEN** user runs `go-orca computer perform-secondary-action --desktop <id> --app <app> --element-index <n> --action Toggle --json`
- **THEN** system invokes `TogglePattern.Toggle` on the element
- **AND** returns the updated app state snapshot

### Requirement: Paste text
The system SHALL paste text via clipboard (`Ctrl+V`). The system SHALL preserve and restore the previous clipboard contents.

#### Scenario: Paste text into focused field
- **WHEN** user runs `go-orca computer paste-text --desktop <id> --app <app> --text "text" --json`
- **THEN** system saves the current clipboard contents
- **AND** sets the clipboard to the specified text
- **AND** sends `Ctrl+V`
- **AND** restores the previous clipboard contents
- **AND** returns the updated app state snapshot

### Requirement: Sensitive element detection
The system SHALL detect password fields and sensitive input elements, and SHALL redact their values in the element tree output.

#### Scenario: Password field value is redacted
- **WHEN** an element is detected as a password field (IsPassword property, or name/type contains "password", "passcode", "secret", "PIN", etc.)
- **THEN** the element's `value` field in the output SHALL be `[redacted]`

### Requirement: Blocked apps
The system SHALL block automation of known password manager applications (1Password, Bitwarden, Dashlane, LastPass, NordPass, Proton Pass).

#### Scenario: Blocked app rejected
- **WHEN** user attempts to automate a blocked password manager app
- **THEN** system returns an `app_blocked` error
