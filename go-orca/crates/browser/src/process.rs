use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use chromiumoxide::browser::{Browser, BrowserConfig as CdpBrowserConfig};
use chromiumoxide::cdp::browser_protocol::browser::GetVersionReturns;
use futures::StreamExt;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::config::BrowserConfig;
use crate::error::BrowserError;
use crate::page::Page;

/// Resolve the user data directory for a project.
///
/// If `user_data_dir` is explicitly set in config, use that.
/// Otherwise, auto-generate: `$ORCA_HOME/browsers/<project>`.
fn resolve_user_data_dir(config: &BrowserConfig, orca_home: &Path, project: &str) -> PathBuf {
    config.user_data_dir
        .clone()
        .unwrap_or_else(|| orca_home.join("browsers").join(project))
}

/// A managed Chrome browser process with CDP connection.
///
/// Each `BrowserProcess` instance owns one Chrome process
/// with an isolated user-data-dir under `$ORCA_HOME/browsers/<project>`.
pub struct BrowserProcess {
    /// The chromiumoxide Browser (CDP connection).
    browser: Arc<Mutex<Browser>>,

    /// The Handler task that drives the CDP message loop.
    /// Dropping this JoinHandle will abort the handler task.
    _handler_task: JoinHandle<()>,

    /// Path to the user-data-dir used by this browser.
    user_data_dir: PathBuf,

    /// Whether `kill()` has been called.
    killed: Arc<AtomicBool>,
}

impl BrowserProcess {
    /// Launch a new Chrome process with the given config.
    ///
    /// `project` is used to isolate the profile directory:
    /// `$ORCA_HOME/browsers/<project>`.
    pub async fn launch(
        config: BrowserConfig,
        project: &str,
        orca_home: &Path,
    ) -> Result<Self, BrowserError> {
        let user_data_dir = resolve_user_data_dir(&config, orca_home, project);

        // Ensure the user-data-dir exists
        std::fs::create_dir_all(&user_data_dir)?;

        // Build the CDP browser config
        // Note: CdpBrowserConfig::builder() does not have with_user_data_dir(),
        // so we pass it as a Chrome arg instead.
        let mut cdp_builder = CdpBrowserConfig::builder()
            .no_sandbox()
            .arg(format!("--user-data-dir={}", user_data_dir.display()))
            .arg("--disable-gpu");

        if !config.headless {
            cdp_builder = cdp_builder.with_head();
        }

        if let Some(ref chrome_path) = config.chrome_path {
            cdp_builder = cdp_builder.chrome_executable(chrome_path);
        }

        for extra in &config.extra_args {
            cdp_builder = cdp_builder.arg(extra.as_str());
        }

        let cdp_config = cdp_builder
            .build()
            .map_err(|e| BrowserError::LaunchFailed(e.to_string()))?;

        // Launch Chrome and get (Browser, Handler)
        let (browser, handler) = Browser::launch(cdp_config)
            .await
            .map_err(|e| BrowserError::LaunchFailed(e.to_string()))?;

        // Spawn the Handler as a background task to drive the CDP event loop.
        // Handler impl Stream — polling .next() drives the CDP connection.
        let handler_task = tokio::spawn(async move {
            let mut h = handler;
            while h.next().await.is_some() {
                // keep the event loop alive
            }
        });

        Ok(Self {
            browser: Arc::new(Mutex::new(browser)),
            _handler_task: handler_task,
            user_data_dir,
            killed: Arc::new(AtomicBool::new(false)),
        })
    }

    /// Query the browser version string (e.g. "HeadlessChrome/120.0.6099.109").
    pub async fn version(&self) -> Result<String, BrowserError> {
        let browser = self.browser.lock().await;
        let ver: GetVersionReturns = browser
            .version()
            .await
            .map_err(|e| BrowserError::CdpError(e.to_string()))?;
        Ok(ver.product)
    }

    /// Kill the browser process. Returns error if already killed.
    pub async fn kill(&self) -> Result<(), BrowserError> {
        if self.killed.load(Ordering::SeqCst) {
            return Err(BrowserError::NotRunning);
        }
        self.killed.store(true, Ordering::SeqCst);
        let mut browser = self.browser.lock().await;
        browser
            .kill()
            .await
            .ok_or(BrowserError::NotRunning)?
            .map_err(|e| BrowserError::LaunchFailed(e.to_string()))?;
        // Abort the handler task so is_running() reflects the kill.
        self._handler_task.abort();
        Ok(())
    }

    /// Gracefully close the browser via CDP.
    pub async fn close(&self) -> Result<(), BrowserError> {
        let mut browser = self.browser.lock().await;
        browser
            .close()
            .await
            .map_err(|e| BrowserError::CdpError(e.to_string()))?;
        Ok(())
    }

    /// Get a reference to the inner Browser for advanced CDP operations.
    pub fn browser(&self) -> Arc<Mutex<Browser>> {
        Arc::clone(&self.browser)
    }

    /// Get the user-data-dir path.
    pub fn user_data_dir(&self) -> &Path {
        &self.user_data_dir
    }

    /// Check if the browser process is still running.
    ///
    /// Returns `true` if the handler task is still alive (not finished/aborted)
    /// and `kill()` has not been called.
    pub async fn is_running(&self) -> bool {
        !self.killed.load(Ordering::SeqCst) && !self._handler_task.is_finished()
    }

    /// Open a new blank page (tab) in the browser.
    ///
    /// Returns a `Page` wrapper for the new tab.
    pub async fn new_page(&self) -> Result<Page, BrowserError> {
        let browser = self.browser.lock().await;
        let cdp_page = browser
            .new_page("about:blank")
            .await
            .map_err(|e| BrowserError::CdpError(e.to_string()))?;
        Ok(Page::new(cdp_page))
    }

    /// Get all currently open pages (tabs).
    pub async fn pages(&self) -> Result<Vec<Page>, BrowserError> {
        let browser = self.browser.lock().await;
        let cdp_pages = browser
            .pages()
            .await
            .map_err(|e| BrowserError::CdpError(e.to_string()))?;
        Ok(cdp_pages.into_iter().map(Page::new).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn config_resolves_user_data_dir() {
        let config = BrowserConfig::default();
        let orca_home = PathBuf::from("/tmp/orca");
        let dir = resolve_user_data_dir(&config, &orca_home, "my-project");
        assert!(dir.ends_with("browsers/my-project"));
    }

    #[test]
    fn config_default_is_headless() {
        assert!(BrowserConfig::default().headless);
    }

    #[test]
    fn config_with_headless_false() {
        let config = BrowserConfig {
            headless: false,
            ..BrowserConfig::default()
        };
        assert!(!config.headless);
    }
}
