## ADDED Requirements

### Requirement: Desktop tab in Web UI
The system SHALL add a "desktop" tab type to the Web UI. Each desktop tab SHALL display a live screenshot stream of an RDP session rendered on a Canvas element, mirroring the existing browser tab's `drawFrame` pattern.

#### Scenario: Open desktop tab in Web UI
- **WHEN** user opens a desktop tab in the Web UI for a given desktop ID
- **THEN** the Web UI SHALL establish a WebSocket connection
- **AND** the Canvas element SHALL render incoming screenshot frames from the RDP session

#### Scenario: Desktop tab coexists with terminal and browser tabs
- **WHEN** the Web UI has terminal tabs, browser tabs, and desktop tabs open simultaneously
- **THEN** each tab type SHALL operate independently
- **AND** switching between tabs SHALL NOT interrupt the screencast of other tabs

### Requirement: WebSocket screencast streaming
The system SHALL stream periodic screenshots from an RDP session to connected Web UI clients via WebSocket. The system SHALL use the action prefix `desktop.screencast.*` to distinguish from browser screencast actions.

#### Scenario: Start screencast
- **WHEN** Web UI sends `{"action":"desktop.screencast.start","desktop":"<id>"}`
- **THEN** system SHALL begin capturing periodic screenshots from the RDP session
- **AND** stream each frame as base64-encoded PNG via WebSocket messages of type `desktop.screencast`

#### Scenario: Stop screencast
- **WHEN** Web UI sends `{"action":"desktop.screencast.stop","desktop":"<id>"}`
- **THEN** system SHALL stop capturing screenshots for that desktop
- **AND** no further screencast frames SHALL be sent to the client

#### Scenario: Screencast frame includes metadata
- **WHEN** a screencast frame is sent to the Web UI
- **THEN** the message SHALL include `desktopId`, `width`, `height`, and `scale` fields
- **AND** the `scale` field SHALL allow the client to convert visual pixels to action coordinates

### Requirement: WebSocket input injection
The system SHALL accept mouse and keyboard input from Web UI clients via WebSocket and inject it into the corresponding RDP session. Input SHALL use native Win32 input APIs (`SendInput`/`SetCursorPos`/`mouse_event`) within the target session.

#### Scenario: Click via WebSocket
- **WHEN** Web UI sends `{"action":"desktop.screencast.click","desktop":"<id>","x":100,"y":200}`
- **THEN** system SHALL inject a mouse click at the specified coordinates within the RDP session
- **AND** the click SHALL use `SetCursorPos` + `mouse_event` in the target session's input queue

#### Scenario: Type text via WebSocket
- **WHEN** Web UI sends `{"action":"desktop.screencast.type","desktop":"<id>","text":"hello"}`
- **THEN** system SHALL inject the text into the focused window of the RDP session
- **AND** the text SHALL be delivered via `SendInput` keyboard events

#### Scenario: Press key via WebSocket
- **WHEN** Web UI sends `{"action":"desktop.screencast.key","desktop":"<id>","keyCode":13}`
- **THEN** system SHALL inject the key press into the focused window of the RDP session

### Requirement: CLI and Web UI dual-channel control
The system SHALL support both CLI commands (RPC-based, request-response) and WebSocket actions (streaming, interactive) for controlling desktop sessions. Both channels SHALL operate on the same underlying desktop session state.

#### Scenario: CLI command and Web UI tab control same session
- **WHEN** user runs `go-orca computer click --desktop <id> --app <app> --x 100 --y 100` via CLI
- **AND** a Web UI desktop tab is streaming the same session
- **THEN** the click SHALL be visible in the Web UI's next screencast frame
- **AND** the Web UI tab and CLI SHALL share the same session state
