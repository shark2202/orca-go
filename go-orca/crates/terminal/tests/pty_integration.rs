//! Integration tests for PTY session management

use terminal::{PtySession, PtySize};
use std::io::Read;
use std::time::Duration;

#[test]
fn test_pty_spawn_echo() {
    let size = PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 };
    
    // On Windows, use cmd.exe; on Unix, use /bin/echo
    #[cfg(target_os = "windows")]
    let result = PtySession::spawn("cmd.exe", &["/C", "echo hello"], size);
    
    #[cfg(not(target_os = "windows"))]
    let result = PtySession::spawn("/bin/echo", &["hello"], size);
    
    let mut pty = result.expect("PTY spawn failed");
    assert!(pty.is_alive());
    assert_eq!(pty.size().rows, 24);
    assert_eq!(pty.size().cols, 80);
    
    // Wait a bit for output
    std::thread::sleep(Duration::from_millis(500));
    
    // Read output
    let mut buf = [0u8; 4096];
    let read_result = pty.read(&mut buf);
    assert!(read_result.is_ok(), "PTY read failed: {:?}", read_result.err());
    
    let n = read_result.unwrap();
    if n > 0 {
        let output = String::from_utf8_lossy(&buf[..n]);
        assert!(output.contains("hello"), "Expected 'hello' in output, got: {:?}", output);
    }
}

#[test]
fn test_pty_write_read() {
    let size = PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 };
    
    #[cfg(target_os = "windows")]
    let result = PtySession::spawn("cmd.exe", &[], size);
    
    #[cfg(not(target_os = "windows"))]
    let result = PtySession::spawn("/bin/cat", &[], size);
    
    let mut pty = result.expect("PTY spawn failed");
    
    // Give the process time to start
    std::thread::sleep(Duration::from_millis(300));
    
    // Write something
    #[cfg(target_os = "windows")]
    {
        let write_result = pty.write_str("echo test123\r\n");
        assert!(write_result.is_ok(), "PTY write failed: {:?}", write_result.err());
    }
    
    #[cfg(not(target_os = "windows"))]
    {
        let write_result = pty.write_str("test123\n");
        assert!(write_result.is_ok(), "PTY write failed: {:?}", write_result.err());
    }
    
    // Wait for echo
    std::thread::sleep(Duration::from_millis(500));
    
    // Read output
    let mut buf = [0u8; 4096];
    let read_result = pty.read(&mut buf);
    assert!(read_result.is_ok());
    
    let n = read_result.unwrap();
    if n > 0 {
        let output = String::from_utf8_lossy(&buf[..n]);
        assert!(output.contains("test123"), "Expected 'test123' in output, got: {:?}", output);
    }
}

#[test]
fn test_pty_resize() {
    let size = PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 };
    
    #[cfg(target_os = "windows")]
    let result = PtySession::spawn("cmd.exe", &[], size);
    
    #[cfg(not(target_os = "windows"))]
    let result = PtySession::spawn("/bin/bash", &["-i"], size);
    
    let mut pty = result.expect("PTY spawn failed");
    
    // Resize
    let resize_result = pty.resize(PtySize { rows: 40, cols: 120, pixel_width: 0, pixel_height: 0 });
    assert!(resize_result.is_ok(), "PTY resize failed: {:?}", resize_result.err());
    assert_eq!(pty.size().rows, 40);
    assert_eq!(pty.size().cols, 120);
}

#[test]
fn test_pty_kill() {
    let size = PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 };
    let mut pty = PtySession::spawn_default_shell(size)
        .expect("spawn default shell failed");
    assert!(pty.is_alive());
    
    let kill_result = pty.kill();
    assert!(kill_result.is_ok(), "PTY kill failed: {:?}", kill_result.err());
    
    // Wait for process to exit
    std::thread::sleep(Duration::from_millis(500));
    assert!(!pty.is_alive(), "Process should be dead after kill");
}
