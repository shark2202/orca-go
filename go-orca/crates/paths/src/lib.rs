use std::path::{Path, PathBuf};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PathsError {
    #[error("failed to create directory {0}: {1}")]
    CreateDir(String, std::io::Error),
    #[error("home directory not found")]
    HomeNotFound,
}

/// Cross-platform $ORCA_HOME path resolver.
///
/// Resolution order: ORCA_HOME env var → platform default.
/// Linux: ~/.orca
/// macOS: ~/Library/Application Support/orca
/// Windows: %APPDATA%\orca
pub struct OrcaHome {
    root: PathBuf,
}

impl OrcaHome {
    /// Resolve $ORCA_HOME from env or platform default.
    pub fn resolve() -> Result<Self, PathsError> {
        let root = if let Ok(env) = std::env::var("ORCA_HOME") {
            PathBuf::from(env)
        } else {
            platform_default()?
        };
        Ok(Self { root })
    }

    /// Use an explicit path (for testing).
    pub fn from_path(root: PathBuf) -> Self {
        Self { root }
    }

    /// Create all required subdirectories.
    pub fn init(&self) -> Result<(), PathsError> {
        let dirs = ["run", "terminals", "browsers", "desktops", "sessions", "history"];
        for dir in &dirs {
            let path = self.root.join(dir);
            if !path.exists() {
                std::fs::create_dir_all(&path)
                    .map_err(|e| PathsError::CreateDir(path.display().to_string(), e))?;
            }
        }
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn projects_file(&self) -> PathBuf {
        self.root.join("projects.json")
    }

    pub fn run_dir(&self) -> PathBuf {
        self.root.join("run")
    }

    /// Socket path for RPC.
    /// Unix: $ORCA_HOME/run/orca.sock
    /// Windows: \\.\pipe\orca
    #[cfg(unix)]
    pub fn socket_path(&self) -> PathBuf {
        self.root.join("run/orca.sock")
    }

    #[cfg(windows)]
    pub fn socket_path(&self) -> String {
        r"\\.\pipe\orca".to_string()
    }

    pub fn pid_path(&self) -> PathBuf {
        self.root.join("run/orca.pid")
    }

    pub fn lock_path(&self) -> PathBuf {
        self.root.join("run/orca.lock")
    }
}

#[cfg(unix)]
fn platform_default() -> Result<PathBuf, PathsError> {
    let home = std::env::var("HOME").map_err(|_| PathsError::HomeNotFound)?;

    #[cfg(target_os = "macos")]
    {
        Ok(PathBuf::from(home).join("Library/Application Support/orca"))
    }

    #[cfg(not(target_os = "macos"))]
    {
        Ok(PathBuf::from(home).join(".go-orca"))
    }
}

#[cfg(windows)]
fn platform_default() -> Result<PathBuf, PathsError> {
    let appdata = std::env::var("APPDATA").map_err(|_| PathsError::HomeNotFound)?;
    Ok(PathBuf::from(appdata).join("go-orca"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_from_env() {
        let tmp = tempfile::tempdir().unwrap();
        std::env::set_var("ORCA_HOME", tmp.path());
        let home = OrcaHome::resolve().unwrap();
        assert_eq!(home.root(), tmp.path());
        std::env::remove_var("ORCA_HOME");
    }

    #[test]
    fn init_creates_dirs() {
        let tmp = tempfile::tempdir().unwrap();
        let home = OrcaHome::from_path(tmp.path().to_path_buf());
        home.init().unwrap();
        assert!(home.run_dir().exists());
        assert!(home.root().join("terminals").exists());
        assert!(home.root().join("browsers").exists());
    }

    #[test]
    fn projects_file_path() {
        let tmp = tempfile::tempdir().unwrap();
        let home = OrcaHome::from_path(tmp.path().to_path_buf());
        assert_eq!(home.projects_file(), tmp.path().join("projects.json"));
    }

    #[test]
    fn pid_and_lock_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let home = OrcaHome::from_path(tmp.path().to_path_buf());
        assert_eq!(home.pid_path(), tmp.path().join("run/orca.pid"));
        assert_eq!(home.lock_path(), tmp.path().join("run/orca.lock"));
    }

    #[cfg(unix)]
    #[test]
    fn socket_path_unix() {
        let tmp = tempfile::tempdir().unwrap();
        let home = OrcaHome::from_path(tmp.path().to_path_buf());
        assert_eq!(home.socket_path(), tmp.path().join("run/orca.sock"));
    }

    #[cfg(windows)]
    #[test]
    fn socket_path_windows() {
        let home = OrcaHome::from_path(PathBuf::from("C:\\test"));
        assert_eq!(home.socket_path(), r"\\.\pipe\orca");
    }
}
