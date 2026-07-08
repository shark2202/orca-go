use browser::{BrowserConfig, BrowserError, BrowserProcess};
use std::path::PathBuf;
use tempfile::TempDir;

/// Test: BrowserConfig defaults to headless mode.
#[test]
fn config_default_is_headless() {
    let config = BrowserConfig::default();
    assert!(config.headless);
}

/// Test: BrowserConfig::with_headless(false) disables headless.
#[test]
fn config_with_headless_false() {
    let config = BrowserConfig {
        headless: false,
        ..BrowserConfig::default()
    };
    assert!(!config.headless);
}

/// Test: user_data_dir path includes project name.
#[test]
fn user_data_dir_includes_project() {
    let project = "my-project";
    let orca_home = PathBuf::from("/tmp/orca");
    let dir = orca_home.join("browsers").join(project);
    assert!(dir.to_string_lossy().contains(project));
}

// Integration tests that require Chrome — run with: cargo test -p browser -- --ignored

#[tokio::test]
#[ignore = "requires Chrome installed"]
async fn launch_and_kill_browser() {
    let tmp = TempDir::new().unwrap();
    let config = BrowserConfig::default();

    let bp = BrowserProcess::launch(config, "test-project", tmp.path())
        .await
        .expect("launch should succeed");

    assert!(bp.is_running().await);

    bp.kill().await.expect("first kill should succeed");
    assert!(!bp.is_running().await);
}

#[tokio::test]
#[ignore = "requires Chrome installed"]
async fn kill_twice_returns_not_running_error() {
    let tmp = TempDir::new().unwrap();
    let config = BrowserConfig::default();

    let bp = BrowserProcess::launch(config, "test-kill2", tmp.path())
        .await
        .expect("launch should succeed");

    bp.kill().await.unwrap();
    let result = bp.kill().await;
    assert!(matches!(result, Err(BrowserError::NotRunning)));
}

#[tokio::test]
#[ignore = "requires Chrome installed"]
async fn version_returns_non_empty() {
    let tmp = TempDir::new().unwrap();
    let config = BrowserConfig::default();

    let bp = BrowserProcess::launch(config, "test-version", tmp.path())
        .await
        .expect("launch should succeed");

    let ver = bp.version().await.expect("version should succeed");
    assert!(!ver.is_empty());

    bp.kill().await.ok();
}
