//! PTY process management using portable-pty.
//!
//! Provides `PtySession` which wraps portable-pty to manage PTY lifecycle:
//! spawn, resize, read, write, and process status checking.

use portable_pty::{
    native_pty_system, CommandBuilder, MasterPty,
    PtySize as NativePtySize, Child, ChildKiller,
};
use std::io::{Read, Write};
use thiserror::Error;

/// PTY-specific errors.
#[derive(Debug, Error)]
pub enum PtyError {
    #[error("PTY system error: {0}")]
    System(String),
    #[error("PTY not initialized (no process spawned)")]
    NotInitialized,
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// Terminal size (rows × cols).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PtySize {
    pub rows: u16,
    pub cols: u16,
    pub pixel_width: u16,
    pub pixel_height: u16,
}

impl Default for PtySize {
    fn default() -> Self {
        PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        }
    }
}

impl From<PtySize> for NativePtySize {
    fn from(s: PtySize) -> Self {
        NativePtySize {
            rows: s.rows,
            cols: s.cols,
            pixel_width: s.pixel_width,
            pixel_height: s.pixel_height,
        }
    }
}

impl From<NativePtySize> for PtySize {
    fn from(s: NativePtySize) -> Self {
        PtySize {
            rows: s.rows,
            cols: s.cols,
            pixel_width: s.pixel_width,
            pixel_height: s.pixel_height,
        }
    }
}

/// A PTY process wrapping portable-pty.
///
/// Manages the lifecycle of a child process running in a pseudo-terminal,
/// providing read/write/resize/kill operations.
pub struct PtySession {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    reader: Option<Box<dyn Read + Send>>,
    child: Option<Box<dyn Child + Send + Sync>>,
    killer: Option<Box<dyn ChildKiller + Send + Sync>>,
    size: PtySize,
}

impl PtySession {
    /// Spawn a command in a new PTY.
    pub fn spawn(command: &str, args: &[&str], size: PtySize) -> Result<Self, PtyError> {
        let pty_system = native_pty_system();

        let pair = pty_system
            .openpty(NativePtySize::from(size))
            .map_err(|e| PtyError::System(e.to_string()))?;

        let mut cmd = CommandBuilder::new(command);
        for arg in args {
            cmd.arg(arg);
        }

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| PtyError::System(e.to_string()))?;

        let killer = child.clone_killer();

        let writer = pair
            .master
            .take_writer()
            .map_err(|e| PtyError::System(e.to_string()))?;

        let reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| PtyError::System(e.to_string()))
            .ok();

        Ok(PtySession {
            master: pair.master,
            writer,
            reader,
            child: Some(child),
            killer: Some(killer),
            size,
        })
    }

    /// Spawn the default system shell in a new PTY.
    pub fn spawn_default_shell(size: PtySize) -> Result<Self, PtyError> {
        // On Windows, use cmd.exe; on Unix, use /bin/sh
        #[cfg(windows)]
        let shell = "cmd.exe";
        #[cfg(not(windows))]
        let shell = "/bin/sh";

        Self::spawn(shell, &[], size)
    }

    /// Write bytes to the PTY (stdin of the child process).
    pub fn write(&mut self, data: &[u8]) -> Result<(), PtyError> {
        self.writer
            .write_all(data)?;
        self.writer.flush()?;
        Ok(())
    }

    /// Write a string to the PTY.
    pub fn write_str(&mut self, s: &str) -> Result<(), PtyError> {
        self.write(s.as_bytes())
    }

    /// Read available bytes from the PTY (stdout/stderr of child).
    ///
    /// Returns the number of bytes read. If no reader is available,
    /// returns an error.
    /// Take the PTY reader out, leaving `None` in its place.
    /// This allows reading from the PTY without holding the session lock.
    pub fn take_reader(&mut self) -> Option<Box<dyn Read + Send>> {
        self.reader.take()
    }

    pub fn read(&mut self, buf: &mut [u8]) -> Result<usize, PtyError> {
        match &mut self.reader {
            Some(reader) => {
                match reader.read(buf) {
                    Ok(n) => Ok(n),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => Ok(0),
                    Err(e) => Err(PtyError::Io(e)),
                }
            }
            None => Err(PtyError::NotInitialized),
        }
    }

    /// Resize the PTY.
    pub fn resize(&mut self, size: PtySize) -> Result<(), PtyError> {
        self.master
            .resize(NativePtySize::from(size))
            .map_err(|e| PtyError::System(e.to_string()))?;
        self.size = size;
        Ok(())
    }

    /// Get current PTY size.
    pub fn size(&self) -> PtySize {
        self.size
    }

    /// Check if the child process is still alive.
    pub fn is_alive(&mut self) -> bool {
        if let Some(child) = &mut self.child {
            match child.try_wait() {
                Ok(None) => true,   // Still running
                Ok(Some(_)) => false, // Exited
                Err(_) => false,      // Error = probably dead
            }
        } else {
            false
        }
    }

    /// Force-kill the child process.
    ///
    /// On Windows, the process may have already exited, so we treat
    /// "already dead" as success rather than an error.
    pub fn kill(&mut self) -> Result<(), PtyError> {
        if let Some(ref mut killer) = self.killer {
            match killer.kill() {
                Ok(()) => Ok(()),
                Err(e) => {
                    // On Windows, killing an already-exited process can fail.
                    // If the process is no longer alive, treat this as success.
                    if !self.is_alive() {
                        Ok(())
                    } else {
                        Err(PtyError::System(e.to_string()))
                    }
                }
            }
        } else {
            Err(PtyError::NotInitialized)
        }
    }

    /// Get the child process ID, if available.
    pub fn process_id(&self) -> Option<u32> {
        self.child.as_ref().map(|c| c.process_id().unwrap_or(0))
    }
}

impl Drop for PtySession {
    fn drop(&mut self) {
        // Best-effort kill on drop
        let _ = self.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use std::time::Duration;

    #[test]
    fn test_pty_size_default() {
        let size = PtySize::default();
        assert_eq!(size.rows, 24);
        assert_eq!(size.cols, 80);
    }

    #[test]
    fn test_pty_size_conversion() {
        let size = PtySize {
            rows: 30,
            cols: 100,
            pixel_width: 800,
            pixel_height: 600,
        };
        let native: NativePtySize = size.into();
        assert_eq!(native.rows, 30);
        assert_eq!(native.cols, 100);
    }

    #[test]
    fn test_pty_spawn_default_shell() {
        let result = PtySession::spawn_default_shell(PtySize::default());
        assert!(result.is_ok(), "Spawn failed: {:?}", result.err());
        let mut pty = result.unwrap();
        assert!(pty.is_alive());
        let _ = pty.kill();
    }

    #[test]
    fn test_pty_write() {
        let mut pty = PtySession::spawn_default_shell(PtySize::default())
            .expect("spawn failed");
        // Write a simple command
        #[cfg(windows)]
        let cmd = "echo hello\r\n";
        #[cfg(not(windows))]
        let cmd = "echo hello\n";

        let result = pty.write_str(cmd);
        assert!(result.is_ok(), "Write failed: {:?}", result.err());
        let _ = pty.kill();
    }

    #[test]
    fn test_pty_resize() {
        let mut pty = PtySession::spawn_default_shell(PtySize::default())
            .expect("spawn failed");
        let new_size = PtySize {
            rows: 40,
            cols: 120,
            pixel_width: 0,
            pixel_height: 0,
        };
        let result = pty.resize(new_size);
        assert!(result.is_ok(), "Resize failed: {:?}", result.err());
        assert_eq!(pty.size(), new_size);
        let _ = pty.kill();
    }

    #[test]
    fn test_pty_process_id() {
        let pty = PtySession::spawn_default_shell(PtySize::default())
            .expect("spawn failed");
        let pid = pty.process_id();
        assert!(pid.is_some());
        assert!(pid.unwrap() > 0);
    }

    #[test]
    fn test_pty_kill() {
        let mut pty = PtySession::spawn_default_shell(PtySize::default())
            .expect("spawn failed");
        assert!(pty.is_alive());
        let result = pty.kill();
        assert!(result.is_ok(), "kill should succeed");
        thread::sleep(Duration::from_millis(500));
        assert!(!pty.is_alive(), "Process should be dead after kill");
    }
}
