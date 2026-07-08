use serde::{Deserialize, Serialize};

/// A project managed by orca. Each project maps a name to a working directory
/// and configuration, serving as the root context for terminal/browser/desktop sessions.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub cwd: String,
    pub headless: bool,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl Project {
    pub fn new(name: String, cwd: String, headless: bool) -> Self {
        Self {
            name,
            cwd,
            headless,
            created_at: chrono::Utc::now(),
        }
    }
}
