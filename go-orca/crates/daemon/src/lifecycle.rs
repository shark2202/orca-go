use std::fs;

/// PID file management for duplicate daemon prevention (D7).
pub struct PidFile {
    path: std::path::PathBuf,
}

impl PidFile {
    /// Create a PID file manager for the given path.
    pub fn new(path: std::path::PathBuf) -> Self {
        Self { path }
    }

    /// Check if another daemon is already running. Returns the live PID if so.
    pub fn check_existing(&self) -> Result<Option<u32>, std::io::Error> {
        if !self.path.exists() {
            return Ok(None);
        }

        let content = fs::read_to_string(&self.path)?;
        let pid: u32 = content
            .trim()
            .parse()
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;

        if is_process_alive(pid) {
            Ok(Some(pid))
        } else {
            // Stale PID file, remove it
            let _ = fs::remove_file(&self.path);
            Ok(None)
        }
    }

    /// Write the current PID to the file.
    pub fn write(&self) -> Result<(), std::io::Error> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        let pid = std::process::id();
        fs::write(&self.path, pid.to_string())
    }

    /// Remove the PID file (called on shutdown).
    pub fn remove(&self) {
        let _ = fs::remove_file(&self.path);
    }
}

impl Drop for PidFile {
    fn drop(&mut self) {
        self.remove();
    }
}

#[cfg(unix)]
fn is_process_alive(pid: u32) -> bool {
    // kill(pid, 0) returns 0 if process exists, ESRCH if not
    unsafe { libc::kill(pid as i32, 0) == 0 }
}

#[cfg(windows)]
fn is_process_alive(pid: u32) -> bool {
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::Foundation::CloseHandle;

    unsafe {
        let handle = match OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            Ok(h) => h,
            Err(_) => return false,
        };
        if handle.is_invalid() {
            return false;
        }
        let _ = CloseHandle(handle);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pid_file_write_and_read() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.pid");
        let pid = PidFile::new(path.clone());

        // No existing PID
        assert!(pid.check_existing().unwrap().is_none());

        // Write current PID
        pid.write().unwrap();
        assert!(path.exists());

        // Current process should be alive
        let existing = pid.check_existing().unwrap();
        assert!(existing.is_some());
        assert_eq!(existing.unwrap(), std::process::id());
    }

    #[test]
    fn stale_pid_file_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("stale.pid");
        fs::write(&path, "99999999").unwrap(); // PID that doesn't exist

        let pid = PidFile::new(path.clone());
        assert!(pid.check_existing().unwrap().is_none());
        // Stale file should have been removed
        assert!(!path.exists());
    }
}
