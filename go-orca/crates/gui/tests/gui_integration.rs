//! GUI Integration Tests — wxDragon + UIActionSimulator + Business Assertions
//!
//! Test categories:
//! - GUI process smoke test (launch → window → stability → cleanup)
//! - Terminal grid content test (PTY → VTE → Grid assertions)
//! - Window metrics verification (size, title, validity)

use std::time::Duration;

// ─── GUI Process Smoke Test ───

/// Verifies the GUI process lifecycle:
/// 1. Launch go-orca gui
/// 2. Main window "go-orca" appears
/// 3. Window has valid dimensions (>=200x200)
/// 4. Window persists (no crash within 3s)
/// 5. Clean shutdown
#[test]
fn gui_smoke_launch_window_and_metrics() {
    let mut child = gui::testing::launch_gui()
        .expect("failed to launch go-orca gui");

    // Wait for window (max 15s — wxWidgets init takes time)
    let appeared = gui::testing::wait_for_window("go-orca", 15_000);
    assert!(appeared, "go-orca window did not appear within 15 seconds");

    std::thread::sleep(Duration::from_secs(1));

    // Verify metrics
    let metrics = gui::testing::verify_main_window()
        .expect("failed to verify main window");
    assert!(metrics.is_valid(),
        "window too small: {}x{}", metrics.width, metrics.height);
    assert_eq!(metrics.title, "go-orca");

    // Stability check
    std::thread::sleep(Duration::from_secs(2));
    assert!(
        gui::testing::window_exists("go-orca"),
        "go-orca window disappeared (possible crash)"
    );

    // Clean shutdown
    child.kill().expect("failed to kill GUI process");
}

// ─── Terminal Grid Content Test ───

/// Verifies terminal PTY/VTE pipeline without GUI:
/// 1. Spawn PTY shell session
/// 2. Read initial output via pump thread
/// 3. Process bytes through VTE → Grid
/// 4. Assert grid contains shell prompt
/// 5. Assert grid is not empty
#[test]
fn terminal_grid_contains_shell_prompt() {
    use terminal::pty::PtySize;
    use terminal::session::TerminalSession;
    use std::io::Read;
    use std::sync::mpsc;
    use std::time::Duration;

    let size = PtySize { rows: 24, cols: 80, pixel_width: 0, pixel_height: 0 };
    let mut session = TerminalSession::new(size).expect("failed to create session");

    let mut reader = session.take_reader().expect("no PTY reader");
    let (tx, rx) = mpsc::channel::<Vec<u8>>();

    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => { if tx.send(buf[..n].to_vec()).is_err() { break; } }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    std::thread::sleep(Duration::from_millis(500));
    while let Ok(data) = rx.try_recv() { session.process_bytes(&data); }

    let grid = session.grid();
    let content = grid.to_string_contents();
    assert!(!content.trim().is_empty(), "terminal grid is empty");
    assert!(
        gui::testing::assert_terminal_prompt(grid),
        "no shell prompt in output:\n{}", content
    );

    let _ = session.kill();
}

// ─── Terminal Echo Test ───

/// End-to-end terminal test: write command, verify output.
#[test]
fn terminal_echo_command_output() {
    use terminal::pty::PtySize;
    use terminal::session::TerminalSession;
    use std::io::Read;
    use std::sync::mpsc;
    use std::time::Duration;

    let size = PtySize { rows: 10, cols: 60, pixel_width: 0, pixel_height: 0 };
    let mut session = TerminalSession::new(size).expect("failed to create session");

    let mut reader = session.take_reader().expect("no PTY reader");
    let (tx, rx) = mpsc::channel::<Vec<u8>>();

    std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => { if tx.send(buf[..n].to_vec()).is_err() { break; } }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(10));
                }
                Err(_) => break,
            }
        }
    });

    // Drain initial output
    std::thread::sleep(Duration::from_millis(300));
    while let Ok(data) = rx.try_recv() { session.process_bytes(&data); }

    // Write echo command
    #[cfg(windows)]
    session.write_str("echo HELLO_ORCA_TEST\r\n").unwrap();
    #[cfg(not(windows))]
    session.write_str("echo HELLO_ORCA_TEST\n").unwrap();

    std::thread::sleep(Duration::from_millis(500));
    while let Ok(data) = rx.try_recv() { session.process_bytes(&data); }

    let content = session.grid().to_string_contents();
    assert!(
        content.contains("HELLO_ORCA_TEST"),
        "echo output not found in:\n{}", content
    );

    let _ = session.kill();
}
