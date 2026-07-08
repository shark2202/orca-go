## ADDED Requirements

### Requirement: Project creation
The system SHALL create a project with a unique name, a working directory path, and a headless flag. The project SHALL be persisted to `$ORCA_HOME/projects.json`. Creating a project with an existing name SHALL fail with `PROJECT_EXISTS`.

#### Scenario: Create a new project
- **WHEN** user runs `orca project create --name foo --cwd /tmp`
- **THEN** the system creates the project and returns `{name, cwd, headless:false, created_at}`
- **AND** the project is persisted in `projects.json`

#### Scenario: Create duplicate project
- **WHEN** user runs `orca project create --name foo` and `foo` already exists
- **THEN** the system returns error `PROJECT_EXISTS`

### Requirement: Project listing
The system SHALL list all persisted projects, returning each project's name, cwd, headless flag, and creation timestamp.

#### Scenario: List projects
- **WHEN** user runs `orca project list`
- **THEN** the system returns an array of all projects

#### Scenario: List with no projects
- **WHEN** `projects.json` is empty
- **THEN** the system returns an empty array

### Requirement: Project deletion
The system SHALL delete a project by name. Deleting a non-existent project SHALL fail with `PROJECT_NOT_FOUND`.

#### Scenario: Delete existing project
- **WHEN** user runs `orca project delete --name foo`
- **THEN** the system removes the project and returns `{deleted:true}`

#### Scenario: Delete non-existent project
- **WHEN** user runs `orca project delete --name bar` and `bar` does not exist
- **THEN** the system returns error `PROJECT_NOT_FOUND`

### Requirement: Project update
The system SHALL update a project's cwd and/or headless flag. Updating a non-existent project SHALL fail with `PROJECT_NOT_FOUND`.

#### Scenario: Update cwd
- **WHEN** user runs `orca project update --name foo --cwd /new/path`
- **THEN** the system updates the cwd field and returns the updated project

### Requirement: Atomic persistence
The system SHALL write `projects.json` atomically: write to a temporary file then rename over the original. This ensures the file is never partially written.

#### Scenario: Crash during write
- **WHEN** the daemon crashes mid-write
- **THEN** `projects.json` contains the last successfully written state (no corruption)

### Requirement: Startup recovery
The daemon SHALL load `projects.json` on startup. If the file is missing, the daemon SHALL initialize with an empty project set. If the file is corrupt, the daemon SHALL back up the corrupt file and initialize with an empty set.

#### Scenario: First launch
- **WHEN** the daemon starts and `projects.json` does not exist
- **THEN** the daemon starts with an empty project set

#### Scenario: Recovery from corrupt file
- **WHEN** `projects.json` is corrupt
- **THEN** the daemon renames it to `projects.json.corrupt-{timestamp}` and starts with an empty set
