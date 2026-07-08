## ADDED Requirements

### Requirement: RPC transport protocol
The system SHALL implement a newline-delimited JSON RPC protocol over Unix domain socket (Linux/macOS) or Windows named pipe. Each request SHALL be a single JSON object terminated by `\n`: `{"id":<number>,"method":"<string>","params":<object>}`. Each response SHALL be `{"id":<number>,"result":<object>,"error":null|{"code":"<string>","message":"<string>"}}` terminated by `\n`.

#### Scenario: Successful round-trip
- **WHEN** a client sends `{"id":1,"method":"status","params":{}}\n`
- **THEN** the daemon responds with `{"id":1,"result":{...},"error":null}\n`

#### Scenario: Parse error
- **WHEN** a client sends invalid JSON
- **THEN** the daemon responds with `{"id":null,"result":null,"error":{"code":"PARSE_ERROR","message":"..."}}\n`

#### Scenario: Method not found
- **WHEN** a client sends a method with no registered handler
- **THEN** the daemon responds with error code `METHOD_NOT_FOUND`

### Requirement: Connection handling
The daemon SHALL accept connections on a domain socket (Unix) or named pipe (Windows). Each connection SHALL be handled by a dedicated tokio task. Within a single connection, requests SHALL be processed serially (read line → dispatch → write response → next line).

#### Scenario: Single connection single request
- **WHEN** a CLI client connects, sends one request, receives the response, and disconnects
- **THEN** the daemon processes the request and cleans up the connection

#### Scenario: Connection drops mid-request
- **WHEN** a client disconnects before receiving a response
- **THEN** the daemon completes the in-flight handler and discards the response without error

### Requirement: Error taxonomy
The system SHALL define the following RPC error codes: `PARSE_ERROR`, `INVALID_REQUEST`, `METHOD_NOT_FOUND`, `INVALID_PARAMS`, `NOT_IMPLEMENTED`, `INTERNAL_ERROR`, `PROJECT_EXISTS`, `PROJECT_NOT_FOUND`.

#### Scenario: Not implemented placeholder
- **WHEN** a client calls `terminal.send` before C2 is implemented
- **THEN** the daemon responds with error code `NOT_IMPLEMENTED`

### Requirement: Socket path resolution
The system SHALL resolve the socket path platform-appropriately: `$ORCA_HOME/run/orca.sock` on Unix, `\\.\pipe\orca` on Windows. The `$ORCA_HOME` directory SHALL be overridable via `ORCA_HOME` environment variable with platform-specific defaults.

#### Scenario: Custom ORCA_HOME
- **WHEN** `ORCA_HOME=/tmp/orca-test` is set
- **THEN** the daemon binds to `/tmp/orca-test/run/orca.sock`
