use std::collections::HashMap;
use std::path::PathBuf;

use thiserror::Error;

use crate::model::Project;

#[derive(Debug, Error)]
pub enum ProjectError {
    #[error("project already exists: {0}")]
    AlreadyExists(String),
    #[error("project not found: {0}")]
    NotFound(String),
    #[error("failed to read projects file: {0}")]
    ReadError(std::io::Error),
    #[error("failed to write projects file: {0}")]
    WriteError(std::io::Error),
    #[error("failed to parse projects file: {0}")]
    ParseError(serde_json::Error),
}

pub type ProjectResult<T> = Result<T, ProjectError>;

/// Manages project CRUD with atomic file persistence.
///
/// The full projects.json is rewritten on every mutation (D5: full-rewrite + atomic write).
/// On startup, load() reads the file; if missing or empty, starts with an empty map.
pub struct ProjectManager {
    projects_file: PathBuf,
    projects: HashMap<String, Project>,
}

impl ProjectManager {
    pub fn new(projects_file: PathBuf) -> Self {
        Self {
            projects_file,
            projects: HashMap::new(),
        }
    }

    /// Load projects from disk. Missing file = empty map. Empty file = empty map.
    pub fn load(&mut self) -> ProjectResult<()> {
        if !self.projects_file.exists() {
            self.projects.clear();
            return Ok(());
        }

        let content = std::fs::read_to_string(&self.projects_file)
            .map_err(ProjectError::ReadError)?;

        if content.trim().is_empty() {
            self.projects.clear();
            return Ok(());
        }

        let map: HashMap<String, Project> =
            serde_json::from_str(&content).map_err(ProjectError::ParseError)?;

        self.projects = map;
        Ok(())
    }

    /// Atomically write projects to disk: write .tmp then rename.
    fn save(&self) -> ProjectResult<()> {
        if let Some(parent) = self.projects_file.parent() {
            std::fs::create_dir_all(parent).map_err(ProjectError::WriteError)?;
        }

        let json = serde_json::to_string_pretty(&self.projects)
            .map_err(|e| ProjectError::WriteError(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                e,
            )))?;

        let tmp = self.projects_file.with_extension("json.tmp");
        std::fs::write(&tmp, &json).map_err(ProjectError::WriteError)?;
        std::fs::rename(&tmp, &self.projects_file).map_err(ProjectError::WriteError)?;
        Ok(())
    }

    pub fn create(&mut self, name: String, cwd: String, headless: bool) -> ProjectResult<Project> {
        if self.projects.contains_key(&name) {
            return Err(ProjectError::AlreadyExists(name));
        }
        let project = Project::new(name.clone(), cwd, headless);
        self.projects.insert(name, project.clone());
        self.save()?;
        Ok(project)
    }

    pub fn list(&self) -> Vec<Project> {
        let mut items: Vec<Project> = self.projects.values().cloned().collect();
        items.sort_by(|a, b| a.name.cmp(&b.name));
        items
    }

    pub fn delete(&mut self, name: &str) -> ProjectResult<()> {
        if self.projects.remove(name).is_none() {
            return Err(ProjectError::NotFound(name.to_string()));
        }
        self.save()?;
        Ok(())
    }

    pub fn update(
        &mut self,
        name: &str,
        cwd: Option<String>,
        headless: Option<bool>,
    ) -> ProjectResult<Project> {
        let project = self
            .projects
            .get_mut(name)
            .ok_or_else(|| ProjectError::NotFound(name.to_string()))?;

        if let Some(cwd) = cwd {
            project.cwd = cwd;
        }
        if let Some(headless) = headless {
            project.headless = headless;
        }

        let updated = project.clone();
        self.save()?;
        Ok(updated)
    }

    pub fn get(&self, name: &str) -> Option<&Project> {
        self.projects.get(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mgr_in_tempdir() -> (ProjectManager, tempfile::TempDir) {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("projects.json");
        let mut mgr = ProjectManager::new(path);
        mgr.load().unwrap();
        (mgr, tmp)
    }

    #[test]
    fn create_list_delete_roundtrip() {
        let (mut mgr, _tmp) = mgr_in_tempdir();

        let p = mgr
            .create("foo".into(), "/tmp/foo".into(), false)
            .unwrap();
        assert_eq!(p.name, "foo");

        let list = mgr.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "foo");
        assert_eq!(list[0].cwd, "/tmp/foo");
        assert!(!list[0].headless);

        mgr.delete("foo").unwrap();
        assert!(mgr.list().is_empty());
    }

    #[test]
    fn create_duplicate_fails() {
        let (mut mgr, _tmp) = mgr_in_tempdir();
        mgr.create("foo".into(), "/tmp".into(), false).unwrap();

        let err = mgr
            .create("foo".into(), "/other".into(), true)
            .unwrap_err();
        assert!(matches!(err, ProjectError::AlreadyExists(_)));
    }

    #[test]
    fn delete_nonexistent_fails() {
        let (mut mgr, _tmp) = mgr_in_tempdir();
        let err = mgr.delete("nope").unwrap_err();
        assert!(matches!(err, ProjectError::NotFound(_)));
    }

    #[test]
    fn update_partial() {
        let (mut mgr, _tmp) = mgr_in_tempdir();
        mgr.create("foo".into(), "/tmp".into(), false).unwrap();

        let updated = mgr.update("foo", Some("/new".into()), None).unwrap();
        assert_eq!(updated.cwd, "/new");
        assert!(!updated.headless);

        let updated2 = mgr.update("foo", None, Some(true)).unwrap();
        assert_eq!(updated2.cwd, "/new");
        assert!(updated2.headless);
    }

    #[test]
    fn update_nonexistent_fails() {
        let (mut mgr, _tmp) = mgr_in_tempdir();
        let err = mgr.update("nope", Some("/x".into()), None).unwrap_err();
        assert!(matches!(err, ProjectError::NotFound(_)));
    }

    #[test]
    fn save_load_persistence() {
        let (mut mgr, tmp) = mgr_in_tempdir();
        mgr.create("foo".into(), "/tmp".into(), false).unwrap();
        mgr.create("bar".into(), "/bar".into(), true).unwrap();

        // Reload from the same file
        let path = tmp.path().join("projects.json");
        let mut mgr2 = ProjectManager::new(path);
        mgr2.load().unwrap();

        let list = mgr2.list();
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "bar");
        assert_eq!(list[1].name, "foo");
    }

    #[test]
    fn load_missing_file_is_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("nonexistent.json");
        let mut mgr = ProjectManager::new(path);
        mgr.load().unwrap();
        assert!(mgr.list().is_empty());
    }

    #[test]
    fn load_empty_file_is_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("projects.json");
        std::fs::write(&path, "").unwrap();

        let mut mgr = ProjectManager::new(path);
        mgr.load().unwrap();
        assert!(mgr.list().is_empty());
    }

    #[test]
    fn load_corrupted_file_fails() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("projects.json");
        std::fs::write(&path, "{ not valid json }").unwrap();

        let mut mgr = ProjectManager::new(path);
        let err = mgr.load().unwrap_err();
        assert!(matches!(err, ProjectError::ParseError(_)));
    }
}
