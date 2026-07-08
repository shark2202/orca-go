## ADDED Requirements

### Requirement: CLI command tree
The system SHALL provide a CLI with clap derive, supporting subcommands: `serve`, `project` (with `create`/`list`/`delete`/`update`), and `status`. All commands except `serve` SHALL connect to a running daemon via RPC.

#### Scenario: Serve command
- **WHEN** user runs `orca serve`
- **THEN** the daemon starts and listens on the socket

#### Scenario: Client command without daemon
- **WHEN** user runs `orca project list` and no daemon is running
- **THEN** the CLI prints "daemon not running, run `orca serve` first" to stderr and exits with code 1

### Requirement: JSON output flag
The system SHALL support a `--json` global flag. Without `--json`, output is human-readable. With `--json`, output is `serde_json::to_string_pretty` to stdout.

#### Scenario: Human-readable output
- **WHEN** user runs `orca project list` (no `--json`)
- **THEN** projects are displayed in an aligned table format

#### Scenario: JSON output
- **WHEN** user runs `orca project list --json`
- **THEN** output is a pretty-printed JSON array

### Requirement: Fork background mode
The `serve` command SHALL support `--fork` flag. With `--fork`, the daemon detaches from the terminal and runs in the background. On Unix, this uses fork+setsid; on Windows, this spawns a detached child process.

#### Scenario: Fork on Unix
- **WHEN** user runs `orca serve --fork` on Linux/macOS
- **THEN** the daemon forks, the parent exits immediately, and the child runs in the background

### Requirement: RPC client timeout
The CLI SHALL connect to the daemon with a 5-second timeout. If the connection cannot be established within the timeout, the CLI prints an error message and exits.

#### Scenario: Connection timeout
- **WHEN** the daemon is not running and the CLI tries to connect
- **THEN** the CLI times out after 5 seconds and prints "daemon not running"

### Requirement: Version compatibility check
The `status` command SHALL return the daemon's version string. The CLI SHALL compare its own version with the daemon's version and warn if major versions differ.

#### Scenario: Version mismatch
- **WHEN** CLI version 2.x connects to daemon version 1.x
- **THEN** the CLI prints a warning to stderr but continues processing
