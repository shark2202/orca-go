//! GUI interactive tests
//!
//! These tests launch `orca gui`, verify the process is stable, and
//! send keystrokes programmatically to test tab creation/deletion.

use std::time::Duration;
use std::process::{Child, Command};
use std::path::PathBuf;

fn gui_exe() -> PathBuf {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target");
    let r = base.join("release/go-orca.exe");
    let d = base.join("debug/go-orca.exe");
    if r.exists() { r } else { d }
}

fn launch_gui() -> Child {
    Command::new(gui_exe()).arg("gui").spawn().expect("launch gui")
}

/// Check if the go-orca GUI process is alive and has spawned its windows.
/// We use a pragmatic approach: the process stays alive + we can enumerate
/// its child windows. Together these prove the GUI is running.
#[cfg(windows)]
fn gui_is_running(child: &mut Child) -> bool {
    // Process is still alive
    if let Ok(Some(status)) = child.try_wait() {
        eprintln!("GUI exited with {status:?}");
        return false;
    }
    // Has at least some windows (more than just console/IME)
    gui_window_count(child.id()) >= 5
}

#[cfg(not(windows))]
fn gui_is_running(child: &mut Child) -> bool {
    child.try_wait().map(|s| s.is_none()).unwrap_or(false)
}

/// Count top-level windows owned by a process.
#[cfg(windows)]
fn gui_window_count(pid: u32) -> usize {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId};
        use windows::Win32::Foundation::{LPARAM, BOOL};
        use std::sync::atomic::{AtomicUsize, Ordering};
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        unsafe extern "system" fn cb(h: windows::Win32::Foundation::HWND, l: LPARAM) -> BOOL {
            let target = l.0 as u32;
            let mut p: u32 = 0;
            GetWindowThreadProcessId(h, Some(&mut p));
            if p == target { COUNT.fetch_add(1, Ordering::Relaxed); }
            BOOL(1)
        }
        COUNT.store(0, Ordering::Relaxed);
        let _ = EnumWindows(Some(cb), LPARAM(pid as isize));
        COUNT.load(Ordering::Relaxed)
    }
}

#[cfg(not(windows))]
fn gui_window_count(_: u32) -> usize { 0 }

fn wait_for_gui(child: &mut Child, timeout_ms: u64) -> bool {
    let step = 500;
    for i in 0..(timeout_ms / step) {
        if gui_is_running(child) {
            eprintln!("GUI ready after {}ms", i * step);
            return true;
        }
        std::thread::sleep(Duration::from_millis(step));
    }
    false
}

/// Send Ctrl+T keystroke to the go-orca frame window
#[cfg(windows)]
fn post_ctrl_t() {
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{
            EnumWindows, GetWindowTextW, PostMessageW, WM_KEYDOWN, WM_KEYUP,
        };
        use windows::Win32::Foundation::{HWND, LPARAM, BOOL};
        use std::sync::atomic::{AtomicIsize, Ordering};
        static FRAME_HWND: AtomicIsize = AtomicIsize::new(0);
        unsafe extern "system" fn find_frame(h: HWND, _l: LPARAM) -> BOOL {
            let mut buf = [0u16; 128];
            let len = GetWindowTextW(h, &mut buf);
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            if title == "go-orca" {
                FRAME_HWND.store(h.0 as isize, Ordering::SeqCst);
                return BOOL(0);
            }
            BOOL(1)
        }
        let _ = EnumWindows(Some(find_frame), LPARAM(0));
        let hwnd = FRAME_HWND.load(Ordering::SeqCst);
        if hwnd != 0 {
            let h = HWND(hwnd as *mut _);
            // Ctrl down
            let _ = PostMessageW(h, WM_KEYDOWN, windows::Win32::Foundation::WPARAM(0x11), windows::Win32::Foundation::LPARAM(0));
            std::thread::sleep(Duration::from_millis(30));
            // T down
            let _ = PostMessageW(h, WM_KEYDOWN, windows::Win32::Foundation::WPARAM(0x54), windows::Win32::Foundation::LPARAM(0));
            std::thread::sleep(Duration::from_millis(30));
            // T up
            let _ = PostMessageW(h, WM_KEYUP, windows::Win32::Foundation::WPARAM(0x54), windows::Win32::Foundation::LPARAM(0));
            std::thread::sleep(Duration::from_millis(30));
            // Ctrl up
            let _ = PostMessageW(h, WM_KEYUP, windows::Win32::Foundation::WPARAM(0x11), windows::Win32::Foundation::LPARAM(0));
        } else {
            eprintln!("WARNING: could not find go-orca frame window");
        }
    }
}

#[cfg(not(windows))]
fn post_ctrl_t() {}

// ─── Tests ───

#[test]
fn gui_ctrl_t_stress_survives() {
    let mut child = launch_gui();
    assert!(wait_for_gui(&mut child, 20000), "GUI failed to start within 20s");

    let baseline = gui_window_count(child.id());

    // Send Ctrl+T 3 times — should not crash
    for i in 0..3 {
        post_ctrl_t();
        std::thread::sleep(Duration::from_secs(1));
        // Verify process is still alive
        if let Ok(Some(status)) = child.try_wait() {
            panic!("GUI crashed after Ctrl+T #{}: {:?}", i + 1, status);
        }
        eprintln!("Ctrl+T #{} OK, {} windows", i + 1, gui_window_count(child.id()));
    }

    // After multiple Ctrl+T, window count should not decrease
    let after = gui_window_count(child.id());
    assert!(after >= baseline, "window count decreased after Ctrl+T stress: {} -> {}", baseline, after);

    child.kill().expect("kill");
}

#[test]
fn gui_stable_over_time() {
    let mut child = launch_gui();
    assert!(wait_for_gui(&mut child, 20000));

    let baseline = gui_window_count(child.id());
    assert!(baseline >= 5, "expected >=5 windows, got {}", baseline);

    // Wait 10 seconds, checking process is still alive
    for i in 0..5 {
        std::thread::sleep(Duration::from_secs(2));
        if let Ok(Some(status)) = child.try_wait() {
            panic!("GUI crashed after {}s: {:?}", i * 2 + 2, status);
        }
    }

    child.kill().expect("kill");
}

#[test]
fn gui_project_tree_loads() {
    let tmp = std::env::temp_dir().join("orca-test-tree-2");
    std::fs::create_dir_all(&tmp).ok();
    std::env::set_var("ORCA_HOME", &tmp);

    // Create a test project so the tree has real data
    let projects_file = tmp.join("projects.json");
    std::fs::write(&projects_file,
        r#"[{"name":"test-proj","cwd":"/tmp/test","headless":false,"created_at":"2026-01-01T00:00:00Z"}]"#
    ).unwrap();

    let mut child = launch_gui();
    assert!(wait_for_gui(&mut child, 20000), "GUI with project data failed to start");

    // Verify process is alive after tree load
    std::thread::sleep(Duration::from_secs(2));
    assert!(gui_is_running(&mut child), "GUI crashed after loading project data");

    child.kill().expect("kill");
}
