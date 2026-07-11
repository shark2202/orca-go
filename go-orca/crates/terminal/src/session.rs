//! Terminal session combining PTY, Grid, VTE handler, and mouse input.
//!
//! `TerminalSession` is the top-level object that ties together all terminal
//! components: a PTY process for I/O, a VTE parser for ANSI processing,
//! a grid for display, and optional mouse input.

use crate::grid::Grid;
use crate::mouse::{MouseInput, MouseEvent};
use crate::pty::{PtySession, PtyError, PtySize};
use crate::vte_handler::VteHandler;

/// Errors that can occur during terminal session operations.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("PTY error: {0}")]
    Pty(#[from] PtyError),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

/// A complete terminal session connecting PTY I/O with grid rendering.
pub struct TerminalSession {
    pty: PtySession,
    vte: VteHandler,
    mouse: MouseInput,
}

impl TerminalSession {
    /// Create a new terminal session with default shell and given dimensions.
    pub fn new(size: PtySize) -> Result<Self, SessionError> {
        let pty = PtySession::spawn_default_shell(size)?;
        let vte = VteHandler::new(size.rows as usize, size.cols as usize);
        let mouse = MouseInput::new();
        Ok(TerminalSession { pty, vte, mouse })
    }

    /// Create a terminal session running a specific command.
    pub fn with_command(cmd: &str, args: &[&str], size: PtySize) -> Result<Self, SessionError> {
        let pty = PtySession::spawn(cmd, args, size)?;
        let vte = VteHandler::new(size.rows as usize, size.cols as usize);
        let mouse = MouseInput::new();
        Ok(TerminalSession { pty, vte, mouse })
    }

    /// Read output from the PTY and process it through VTE parser.
    pub fn process_output(&mut self) -> Result<usize, SessionError> {
        let mut buf = [0u8; 4096];
        let n = self.pty.read(&mut buf)?;
        if n > 0 {
            self.vte.process(&buf[..n]);
        }
        Ok(n)
    }

    /// Process raw bytes through the VTE parser (without reading from PTY).
    /// Use this when a separate thread owns the PTY reader and sends bytes via channel.
    pub fn process_bytes(&mut self, data: &[u8]) {
        if !data.is_empty() {
            self.vte.process(data);
        }
    }

    /// Take the PTY reader out, allowing a separate thread to read without the session lock.
    pub fn take_reader(&mut self) -> Option<Box<dyn std::io::Read + Send>> {
        self.pty.take_reader()
    }

    /// Write input to the PTY.
    pub fn write_input(&mut self, data: &[u8]) -> Result<(), SessionError> {
        self.pty.write(data)?;
        Ok(())
    }

    /// Write a string to the PTY.
    pub fn write_str(&mut self, s: &str) -> Result<(), SessionError> {
        self.write_input(s.as_bytes())
    }

    /// Send a mouse event (SGR-1006 encoded) to the PTY.
    pub fn send_mouse_event(&mut self, event: MouseEvent) -> Result<(), SessionError> {
        if self.mouse.is_enabled() {
            let encoded = MouseInput::encode_sgr(event);
            self.write_str(&encoded)?;
        }
        Ok(())
    }

    /// Resize the terminal session (PTY + grid).
    pub fn resize(&mut self, size: PtySize) -> Result<(), SessionError> {
        self.pty.resize(size)?;
        self.vte.resize(size.rows as usize, size.cols as usize);
        Ok(())
    }

    /// Check if the PTY process is still alive.
    pub fn is_alive(&mut self) -> bool {
        self.pty.is_alive()
    }

    /// Get the current PTY size.
    pub fn pty_size(&self) -> PtySize {
        self.pty.size()
    }

    /// Get a reference to the grid.
    pub fn grid(&self) -> &Grid {
        self.vte.grid()
    }

    /// Enable mouse reporting.
    pub fn enable_mouse(&mut self) {
        self.mouse.enable();
    }

    /// Disable mouse reporting.
    pub fn disable_mouse(&mut self) {
        self.mouse.disable();
    }

    /// Kill the PTY process.
    pub fn kill(&mut self) -> Result<(), PtyError> {
        self.pty.kill()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Helper: create a session with a short-lived command for reliable testing.
    fn make_test_session(rows: u16, cols: u16) -> Result<TerminalSession, SessionError> {
        let size = PtySize { rows, cols, pixel_width: 0, pixel_height: 0 };
        #[cfg(windows)]
        return TerminalSession::with_command("cmd.exe", &["/C", "pause"], size);
        #[cfg(not(windows))]
        return TerminalSession::with_command("/bin/cat", &[], size);
    }

    #[test]
    fn test_session_with_command() {
        let size = PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 };
        #[cfg(windows)]
        let (cmd, args) = ("cmd.exe", vec!["/C", "echo", "hello"]);
        #[cfg(not(windows))]
        let (cmd, args) = ("echo", vec!["hello"]);

        let session = TerminalSession::with_command(cmd, &args, size);
        assert!(session.is_ok(), "with_command failed: {:?}", session.err());
    }

    #[test]
    fn test_session_new() {
        let session = make_test_session(24, 80);
        assert!(session.is_ok(), "session creation failed: {:?}", session.err());
        let mut session = session.unwrap();
        assert!(session.is_alive());
        assert_eq!(session.pty_size().rows, 24);
        assert_eq!(session.pty_size().cols, 80);
        let _ = session.kill();
    }

    #[test]
    fn test_session_resize() {
        let session = make_test_session(24, 80);
        assert!(session.is_ok(), "session creation failed: {:?}", session.err());
        let mut session = session.unwrap();
        let new_size = PtySize { rows: 30, cols: 120, pixel_width: 0, pixel_height: 0 };
        let result = session.resize(new_size);
        assert!(result.is_ok(), "resize failed: {:?}", result.err());
        assert_eq!(session.pty_size().rows, 30);
        assert_eq!(session.pty_size().cols, 120);
        assert_eq!(session.grid().size(), (30, 120));
        let _ = session.kill();
    }

    #[test]
    fn test_session_mouse() {
        let session = make_test_session(24, 80);
        assert!(session.is_ok(), "session creation failed: {:?}", session.err());
        let mut session = session.unwrap();
        assert!(!session.mouse.is_enabled());
        session.enable_mouse();
        assert!(session.mouse.is_enabled());
        session.disable_mouse();
        assert!(!session.mouse.is_enabled());
        let _ = session.kill();
    }

    #[test]
    fn test_session_write_and_read() {
        let session = make_test_session(24, 80);
        assert!(session.is_ok(), "session creation failed: {:?}", session.err());
        let mut session = session.unwrap();

        // Write something to the process
        #[cfg(windows)]
        let cmd = "echo test_output\r\n";
        #[cfg(not(windows))]
        let cmd = "echo test_output\n";

        let write_result = session.write_str(cmd);
        assert!(write_result.is_ok(), "write failed: {:?}", write_result.err());

        // Wait a bit for output
        std::thread::sleep(std::time::Duration::from_millis(500));

        // Read and process output — may get 0 bytes on some platforms
        let read_result = session.process_output();
        assert!(read_result.is_ok(), "process_output failed: {:?}", read_result.err());

        let _ = session.kill();
    }
}
