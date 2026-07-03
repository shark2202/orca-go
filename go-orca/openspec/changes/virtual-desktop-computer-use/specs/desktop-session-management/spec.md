## ADDED Requirements

### Requirement: Create desktop session
The system SHALL create an isolated Windows RDP session on demand. Each session SHALL be a full desktop environment with DWM compositing, Shell (explorer.exe), independent input queue, and independent framebuffer. The system SHALL return a unique desktop ID upon successful creation.

#### Scenario: Create session for a project
- **WHEN** user runs `go-orca desktop create --project <name>`
- **THEN** system creates an RDP session on localhost with a dedicated user account
- **AND** returns a JSON response containing a unique `desktopId`

#### Scenario: Session has full desktop environment
- **WHEN** an RDP session is created
- **THEN** the session SHALL have DWM compositing active
- **AND** the session SHALL have explorer.exe Shell running
- **AND** the session SHALL have an independent input queue separate from the console session

### Requirement: List desktop sessions
The system SHALL list all active desktop sessions with their IDs, project associations, and status.

#### Scenario: List active sessions
- **WHEN** user runs `go-orca desktop list --json`
- **THEN** system returns a JSON array of all active desktop sessions
- **AND** each entry includes `desktopId`, `project`, and `status`

### Requirement: Kill desktop session
The system SHALL terminate an RDP session and all processes running within it. No residual processes SHALL remain after termination.

#### Scenario: Kill a session
- **WHEN** user runs `go-orca desktop kill --desktop <id>`
- **THEN** system terminates the RDP session
- **AND** all processes spawned within the session are killed
- **AND** the desktop ID is no longer listed in `desktop list`

#### Scenario: Kill non-existent session
- **WHEN** user runs `go-orca desktop kill --desktop <invalid-id>`
- **THEN** system returns an error indicating the session was not found

### Requirement: Session isolation
The system SHALL ensure that windows, input, and screenshots from one RDP session do not leak to the console session or other RDP sessions. Each session SHALL be hard-isolated at the OS session boundary.

#### Scenario: Windows do not leak to console
- **WHEN** an application is launched inside an RDP session
- **THEN** the application's windows SHALL NOT be visible on the console session's desktop
- **AND** the application SHALL NOT appear in the console session's taskbar

#### Scenario: Input does not leak between sessions
- **WHEN** input is injected into RDP session A
- **THEN** the input SHALL only affect applications in session A
- **AND** applications in session B or the console session SHALL NOT receive the input

#### Scenario: Multiple sessions run in parallel
- **WHEN** two or more RDP sessions are active
- **AND** GUI automation is running in each session simultaneously
- **THEN** each session's automation SHALL operate independently without interference
