use serde_json::Value;
use std::sync::Arc;

use crate::handler::{DaemonState, Handler};
use crate::rpc::{RpcError, RpcErrorCode};
use browser::{BrowserConfig, BrowserProcess};

/// RPC handler for browser.* methods.
pub struct BrowserHandler {
    state: Arc<DaemonState>,
}

impl BrowserHandler {
    pub fn new(state: Arc<DaemonState>) -> Self {
        Self { state }
    }
}

#[async_trait::async_trait]
impl Handler for BrowserHandler {
    async fn handle(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        match method {
            "browser.launch" => self.launch(params).await,
            "browser.version" => self.version(params).await,
            "browser.kill" => self.kill(params).await,
            "browser.close" => self.close(params).await,
            "browser.list" => self.list().await,
            "browser.newPage" => self.new_page(params).await,
            _ => Err(RpcError::new(
                RpcErrorCode::MethodNotFound,
                format!("unknown method: {method}"),
            )),
        }
    }
}

impl BrowserHandler {
    /// browser.launch — launch a browser for a project.
    async fn launch(&self, params: Value) -> Result<Value, RpcError> {
        let project = params
            .get("project")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'project'"))?
            .to_string();

        let headless = params
            .get("headless")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);

        let mut config = BrowserConfig::default();
        config.headless = headless;

        if let Some(path) = params.get("chrome_path").and_then(|v| v.as_str()) {
            config.chrome_path = Some(std::path::PathBuf::from(path));
        }

        let bp = BrowserProcess::launch(config, &project, &self.state.orca_home)
            .await
            .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?;

        let browser_id = project.clone();
        self.state
            .browser_sessions
            .write()
            .await
            .insert(browser_id.clone(), Arc::new(bp));

        Ok(serde_json::json!({
            "browser_id": browser_id,
            "status": "launched"
        }))
    }

    /// browser.version — return the browser version string.
    async fn version(&self, params: Value) -> Result<Value, RpcError> {
        let browser_id = params
            .get("browser_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'browser_id'"))?;

        let browsers = self.state.browser_sessions.read().await;
        let bp = browsers
            .get(browser_id)
            .ok_or_else(|| RpcError::new(
                RpcErrorCode::InvalidParams,
                format!("browser not found: {browser_id}"),
            ))?;

        let ver = bp
            .version()
            .await
            .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?;

        Ok(serde_json::json!({ "version": ver }))
    }

    /// browser.kill — forcefully kill the browser process.
    async fn kill(&self, params: Value) -> Result<Value, RpcError> {
        let browser_id = params
            .get("browser_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'browser_id'"))?;

        let bp = {
            let browsers = self.state.browser_sessions.read().await;
            browsers
                .get(browser_id)
                .ok_or_else(|| RpcError::new(
                    RpcErrorCode::InvalidParams,
                    format!("browser not found: {browser_id}"),
                ))?
                .clone()
        };

        bp.kill()
            .await
            .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?;

        self.state.browser_sessions.write().await.remove(browser_id);

        Ok(serde_json::json!({ "status": "killed" }))
    }

    /// browser.close — gracefully close the browser.
    async fn close(&self, params: Value) -> Result<Value, RpcError> {
        let browser_id = params
            .get("browser_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'browser_id'"))?;

        let bp = {
            let browsers = self.state.browser_sessions.read().await;
            browsers
                .get(browser_id)
                .ok_or_else(|| RpcError::new(
                    RpcErrorCode::InvalidParams,
                    format!("browser not found: {browser_id}"),
                ))?
                .clone()
        };

        bp.close()
            .await
            .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?;

        self.state.browser_sessions.write().await.remove(browser_id);

        Ok(serde_json::json!({ "status": "closed" }))
    }

    /// browser.list — list all running browser instances.
    async fn list(&self) -> Result<Value, RpcError> {
        let browsers = self.state.browser_sessions.read().await;
        let ids: Vec<&String> = browsers.keys().collect();
        Ok(serde_json::json!({ "browsers": ids }))
    }

    /// browser.newPage — open a new blank page (tab).
    async fn new_page(&self, params: Value) -> Result<Value, RpcError> {
        let browser_id = params
            .get("browser_id")
            .and_then(|v| v.as_str())
            .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'browser_id'"))?;

        let bp = {
            let browsers = self.state.browser_sessions.read().await;
            browsers
                .get(browser_id)
                .ok_or_else(|| RpcError::new(
                    RpcErrorCode::InvalidParams,
                    format!("browser not found: {browser_id}"),
                ))?
                .clone()
        };

        let page = bp
            .new_page()
            .await
            .map_err(|e| RpcError::new(RpcErrorCode::InternalError, e.to_string()))?;

        let url = page
            .current_url()
            .await
            .unwrap_or_else(|_| "about:blank".to_string());

        Ok(serde_json::json!({
            "page_url": url,
            "status": "opened"
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use project::ProjectManager;
    use std::path::PathBuf;

    fn make_state() -> Arc<DaemonState> {
        let pm = ProjectManager::new(PathBuf::from("/tmp/orca-test"));
        Arc::new(DaemonState::with_home(pm, PathBuf::from("/tmp/orca-test")))
    }

    #[tokio::test]
    async fn browser_handler_routes_launch() {
        let state = make_state();
        let handler = BrowserHandler::new(state);
        let result = handler.handle("browser.launch", serde_json::json!({"project": "test"})).await;
        // Launch will fail without Chrome, but routing works
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, RpcErrorCode::InternalError);
    }

    #[tokio::test]
    async fn browser_handler_unknown_method() {
        let state = make_state();
        let handler = BrowserHandler::new(state);
        let result = handler.handle("browser.foobar", Value::Null).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, RpcErrorCode::MethodNotFound);
    }
}
