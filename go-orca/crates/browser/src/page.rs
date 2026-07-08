use std::sync::Arc;

use chromiumoxide::Page as CdpPage;
use chromiumoxide::cdp::browser_protocol::page::NavigateParams;
use chromiumoxide::page::ScreenshotParams;
use chromiumoxide::js::EvaluationResult;
use tokio::sync::Mutex;

use crate::error::BrowserError;

/// A browser page (tab) with CDP connection.
///
/// Wraps `chromiumoxide::Page` to provide high-level operations
/// like navigation, JS evaluation, and element interaction.
pub struct Page
{
    inner: Arc<Mutex<CdpPage>>,
}

impl Page
{
    /// Create a new Page wrapper from a chromiumoxide CdpPage.
    pub fn new(page: CdpPage) -> Self {
        Self {
            inner: Arc::new(Mutex::new(page)),
        }
    }

    /// Navigate to a URL.
    ///
    /// Uses `NavigateParams::builder()` with the URL.
    /// Returns the final URL after any redirects.
    pub async fn goto(&self, url: &str) -> Result<String, BrowserError> {
        let page = self.inner.lock().await;
        let params = NavigateParams::builder()
            .url(url)
            .build()
            .map_err(|e| BrowserError::NavigationError(e))?;
        page.goto(params)
            .await
            .map_err(|e| BrowserError::NavigationError(e.to_string()))?;
        // After navigation, get the current URL
        drop(page);
        self.current_url().await
    }

    /// Get the current page URL.
    pub async fn current_url(&self) -> Result<String, BrowserError> {
        let page = self.inner.lock().await;
        page.url()
            .await
            .map_err(|e| BrowserError::CdpError(e.to_string()))?
            .ok_or_else(|| BrowserError::CdpError("no url returned".into()))
    }

    /// Get the page title.
    pub async fn title(&self) -> Result<String, BrowserError> {
        let page = self.inner.lock().await;
        page.get_title()
            .await
            .map_err(|e| BrowserError::CdpError(e.to_string()))?
            .ok_or_else(|| BrowserError::CdpError("no title returned".into()))
    }

    /// Evaluate a JavaScript expression and return the result as a serde_json::Value.
    pub async fn evaluate(&self, expression: &str) -> Result<serde_json::Value, BrowserError> {
        let page = self.inner.lock().await;
        let result: EvaluationResult = page
            .evaluate(expression)
            .await
            .map_err(|e| BrowserError::CdpError(e.to_string()))?;
        result
            .value()
            .cloned()
            .ok_or_else(|| BrowserError::CdpError("evaluation returned no value".into()))
    }

    /// Take a screenshot of the page and return PNG bytes.
    pub async fn screenshot(&self) -> Result<Vec<u8>, BrowserError> {
        let page = self.inner.lock().await;
        let params = ScreenshotParams::builder()
            .build();
        page.screenshot(params)
            .await
            .map_err(|e| BrowserError::CdpError(e.to_string()))
    }

    /// Access the underlying chromiumoxide Page for advanced CDP operations.
    pub fn inner(&self) -> &Arc<Mutex<CdpPage>> {
        &self.inner
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_new_creates_wrapper() {
        // Page::new() just wraps the CdpPage, no async needed for construction
        // This test validates the type exists and can be referenced
        let _: fn(chromiumoxide::Page) -> Page = Page::new;
    }
}
