## ADDED Requirements

### Requirement: Daemon startup
The daemon SHALL create `$ORCA_HOME` directory structure on startup if it does not exist. The daemon SHALL write its PID to `$ORCA_HOME/run/orca.pid`. The daemon SHALL load `projects.json` on startup.

#### Scenario: First startup
- **WHEN** the daemon starts with no existing `$ORCA_HOME`
- **THEN** the daemon creates `$ORCA_HOME/run/` and `$ORCA_HOME/` directories
- **AND** writes its PID to `orca.pid`
- **AND** starts with an empty project set

### Requirement: Duplicate instance prevention
The daemon SHALL check `$ORCA_HOME/run/orca.pid` on startup. If the file exists and the PID corresponds to a running process, the daemon SHALL refuse to start and print "daemon already running, pid={n}".

#### Scenario: Second instance blocked
- **WHEN** a daemon is already running with PID 12345
- **AND** a second `orca serve` is executed
- **THEN** the second instance exits with an error message

#### Scenario: Stale PID file
- **WHEN** `orca.pid` exists but the PID does not correspond to a running process
- **THEN** the daemon overwrites the PID file and starts normally

### Requirement: Graceful shutdown
The daemon SHALL handle SIGTERM (Unix) and Ctrl+C/Ctrl+Break (Windows). On shutdown signal, the daemon SHALL: stop accepting new connections, wait up to 5 seconds for in-flight requests to complete, delete the socket file, delete the PID file, and exit.

#### Scenario: Clean shutdown
- **WHEN** the daemon receives SIGTERM
- **THEN** it stops accepting connections, waits for in-flight requests, cleans up files, and exits with code 0

#### Scenario: Shutdown with in-flight request
- **WHEN** the daemon receives SIGTERM while handling a long request
- **THEN** it waits up to 5 seconds for the request to complete before cleaning up

### Requirement: PID file cleanup on panic
The daemon SHALL clean up `orca.pid` and the socket file even if the daemon panics, using a scopeguard/defer pattern.

#### Scenario: Panic cleanup
- **WHEN** the daemon panics during operation
- **THEN** `orca.pid` and the socket file are deleted before the process exits

### Requirement: Lock file for concurrent startup
The daemon SHALL use an atomic file creation (`orca.lock`) to prevent two instances from starting simultaneously and racing on PID file creation. The lock file SHALL be released on shutdown.

#### Scenario: Simultaneous startup
- **WHEN** two `orca serve` commands are executed at the same time
- **THEN** only one acquires the lock and starts; the other fails with "daemon already starting"
