use async_trait::async_trait;
use serde_json::Value;
use std::sync::Arc;

use crate::handler::{DaemonState, Handler};
use crate::rpc::{RpcError, RpcErrorCode};
use project::ProjectError;

/// RPC handler for project.* methods.
pub struct ProjectHandler {
    state: Arc<DaemonState>,
}

impl ProjectHandler {
    /// Create a project handler backed by the given daemon state.
    pub fn new(state: Arc<DaemonState>) -> Self {
        Self { state }
    }
}

fn project_to_value(p: &project::Project) -> Value {
    serde_json::json!({
        "name": p.name,
        "cwd": p.cwd,
        "headless": p.headless,
        "created_at": p.created_at,
    })
}

fn map_project_error(e: ProjectError) -> RpcError {
    match e {
        ProjectError::AlreadyExists(name) => {
            RpcError::new(RpcErrorCode::ProjectExists, format!("project exists: {name}"))
        }
        ProjectError::NotFound(name) => {
            RpcError::new(RpcErrorCode::ProjectNotFound, format!("project not found: {name}"))
        }
        other => RpcError::new(RpcErrorCode::InternalError, other.to_string()),
    }
}

#[async_trait]
impl Handler for ProjectHandler {
    async fn handle(&self, method: &str, params: Value) -> Result<Value, RpcError> {
        match method {
            "project.create" => {
                let name = params
                    .get("name")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'name'"))?
                    .to_string();
                let cwd = params
                    .get("cwd")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'cwd'"))?
                    .to_string();
                let headless = params
                    .get("headless")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false);

                let mut mgr = self.state.projects.write().await;
                let project = mgr
                    .create(name, cwd, headless)
                    .map_err(map_project_error)?;
                Ok(project_to_value(&project))
            }
            "project.list" => {
                let mgr = self.state.projects.read().await;
                let list: Vec<Value> = mgr.list().iter().map(project_to_value).collect();
                Ok(Value::Array(list))
            }
            "project.delete" => {
                let name = params
                    .get("name")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'name'"))?;

                let mut mgr = self.state.projects.write().await;
                mgr.delete(name).map_err(map_project_error)?;
                Ok(serde_json::json!({"deleted": true}))
            }
            "project.update" => {
                let name = params
                    .get("name")
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| RpcError::new(RpcErrorCode::InvalidParams, "missing 'name'"))?;
                let cwd = params.get("cwd").and_then(|v| v.as_str()).map(String::from);
                let headless = params.get("headless").and_then(|v| v.as_bool());

                let mut mgr = self.state.projects.write().await;
                let project = mgr
                    .update(name, cwd, headless)
                    .map_err(map_project_error)?;
                Ok(project_to_value(&project))
            }
            _ => Err(RpcError::method_not_found(method)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handler::Handler;
    use std::sync::Arc;

    fn make_state() -> Arc<DaemonState> {
        let dir = std::env::temp_dir().join("test_project_handler");
        let pm = project::ProjectManager::new(dir);
        Arc::new(DaemonState::new(pm))
    }

    #[test]
    fn project_handler_new() {
        let state = make_state();
        let _handler = ProjectHandler::new(state);
    }

    #[tokio::test]
    async fn project_handler_create_success() {
        let state = make_state();
        let handler = ProjectHandler::new(state.clone());
        let params = serde_json::json!({
            "name": "testproj",
            "cwd": "/tmp/testproj",
            "headless": false
        });
        let result = handler.handle("project.create", params).await;
        assert!(result.is_ok(), "project.create should succeed: {:?}", result);
        let val = result.unwrap();
        assert_eq!(val["name"], "testproj");
    }

    #[tokio::test]
    async fn project_handler_list_empty() {
        let state = make_state();
        let handler = ProjectHandler::new(state.clone());
        let result = handler.handle("project.list", Value::Null).await;
        assert!(result.is_ok(), "project.list should succeed");
        let val = result.unwrap();
        assert!(val.is_array(), "project.list should return array");
    }

    #[tokio::test]
    async fn project_handler_create_missing_params() {
        let state = make_state();
        let handler = ProjectHandler::new(state.clone());
        let result = handler.handle("project.create", Value::Null).await;
        assert!(result.is_err(), "missing params should error");
        let err = result.unwrap_err();
        assert_eq!(err.code, RpcErrorCode::InvalidParams);
    }

    #[tokio::test]
    async fn project_handler_unknown_method() {
        let state = make_state();
        let handler = ProjectHandler::new(state.clone());
        let result = handler.handle("project.nonexistent", Value::Null).await;
        assert!(result.is_err());
        assert_eq!(result.unwrap_err().code, RpcErrorCode::MethodNotFound);
    }
}
