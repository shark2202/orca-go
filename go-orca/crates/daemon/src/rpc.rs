use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::io;
use thiserror::Error;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

/// RPC error codes — SCREAMING_SNAKE_CASE for wire compatibility.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RpcErrorCode {
    ParseError,
    InvalidRequest,
    MethodNotFound,
    InvalidParams,
    NotImplemented,
    InternalError,
    ProjectExists,
    ProjectNotFound,
}

/// An RPC error with a machine-readable code and human-readable message.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RpcError {
    /// The error code categorizing this failure.
    pub code: RpcErrorCode,
    /// A human-readable description of the error.
    pub message: String,
}

impl RpcError {
    /// Create a new RPC error from a code and message.
    pub fn new(code: RpcErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    /// Convenience: create a `MethodNotFound` error for the given method name.
    pub fn method_not_found(method: &str) -> Self {
        Self::new(
            RpcErrorCode::MethodNotFound,
            format!("method not found: {method}"),
        )
    }

    /// Convenience: create a `NotImplemented` error for the given method name.
    pub fn not_implemented(method: &str) -> Self {
        Self::new(
            RpcErrorCode::NotImplemented,
            format!("not implemented: {method}"),
        )
    }

    /// Build an error response with the given RPC error.
    /// Convenience: create a `ParseError` with a descriptive message.
    pub fn parse_error(msg: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::ParseError, msg)
    }

    /// Convenience: create an `InternalError` with a descriptive message.
    #[allow(dead_code)]
    pub fn internal(msg: impl Into<String>) -> Self {
        Self::new(RpcErrorCode::InternalError, msg)
    }
}

#[derive(Debug, Serialize, Deserialize)]
/// A JSON-RPC request: id + method + optional params.
pub struct RpcRequest {
    pub id: Value,
    pub method: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize, Deserialize)]
/// A JSON-RPC response: id + either result or error.
pub struct RpcResponse {
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<RpcError>,
}

impl RpcResponse {
    /// Build a successful response with the given result value.
    pub fn success(id: Value, result: Value) -> Self {
        Self {
            id,
            result: Some(result),
            error: None,
        }
    }

    /// Build an error response with the given RPC error.
    pub fn error(id: Value, err: RpcError) -> Self {
        Self {
            id,
            result: None,
            error: Some(err),
        }
    }
}

/// Client side: connect to daemon socket, send one request, read one response.
#[allow(dead_code)]
pub struct RpcClient;

impl RpcClient {
    /// Connect to the daemon and send a single request. Returns the response.
    #[cfg(unix)]
/// Send an RPC request over a Unix domain socket and return the response.
    pub async fn send_unix(
        socket_path: &str,
        request: &RpcRequest,
        timeout: std::time::Duration,
    ) -> Result<RpcResponse, RpcClientError> {
        use tokio::net::UnixStream;
        let stream = tokio::time::timeout(timeout, UnixStream::connect(socket_path))
            .await
            .map_err(|_| RpcClientError::Timeout)?
            .map_err(RpcClientError::Connect)?;

        Self::send_on_stream(stream, request).await
    }

    #[allow(dead_code)]
    async fn send_on_stream<S>(stream: S, request: &RpcRequest) -> Result<RpcResponse, RpcClientError>
    where
        S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    {
        let (reader, mut writer) = tokio::io::split(stream);
        let mut reader = BufReader::new(reader);

        let line = serde_json::to_string(request)
            .map_err(|e| RpcClientError::Serialize(e.to_string()))?;
        writer
            .write_all(line.as_bytes())
            .await
            .map_err(RpcClientError::Io)?;
        writer
            .write_all(b"\n")
            .await
            .map_err(RpcClientError::Io)?;
        writer.flush().await.map_err(RpcClientError::Io)?;

        let mut response_line = String::new();
        reader
            .read_line(&mut response_line)
            .await
            .map_err(RpcClientError::Io)?;

        if response_line.is_empty() {
            return Err(RpcClientError::Closed);
        }

        let response: RpcResponse = serde_json::from_str(&response_line)
            .map_err(|e| RpcClientError::Deserialize(e.to_string()))?;
        Ok(response)
    }
}

#[derive(Debug, Error)]
/// Errors that can occur when using the RPC client.
pub enum RpcClientError {
    #[error("connection timeout")]
    #[allow(dead_code)]
    Timeout,
    #[error("connection failed: {0} (is the daemon running? try `go-orca serve`)")]
    Connect(io::Error),
    #[error("io error: {0}")]
    Io(io::Error),
    #[error("connection closed by daemon")]
    Closed,
    #[error("serialize request: {0}")]
    Serialize(String),
    #[error("deserialize response: {0}")]
    Deserialize(String),
}

/// Server side: read a line, dispatch to handler, write response.
/// The dispatch closure returns a Future that resolves to RpcResponse.
pub async fn handle_connection<S, F, Fut>(
    stream: S,
    dispatch: F,
) where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
    F: Fn(RpcRequest) -> Fut + Send + Sync,
    Fut: std::future::Future<Output = RpcResponse> + Send,
{
    let (reader, mut writer) = tokio::io::split(stream);
    let mut reader = BufReader::new(reader);
    let mut line = String::new();

    loop {
        line.clear();
        match reader.read_line(&mut line).await {
            Ok(0) => break, // EOF
            Ok(_) => {}
            Err(_) => break,
        }

        let request: RpcRequest = match serde_json::from_str(&line) {
            Ok(req) => req,
            Err(e) => {
                let response = RpcResponse::error(
                    Value::Null,
                    RpcError::parse_error(e.to_string()),
                );
                let resp_json = serde_json::to_string(&response).unwrap_or_default();
                let _ = writer
                    .write_all(format!("{resp_json}\n").as_bytes())
                    .await;
                let _ = writer.flush().await;
                continue;
            }
        };

        let response = dispatch(request).await;
        let resp_json = serde_json::to_string(&response).unwrap_or_default();
        if writer
            .write_all(format!("{resp_json}\n").as_bytes())
            .await
            .is_err()
        {
            break;
        }
        if writer.flush().await.is_err() {
            break;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rpc_request_serialize() {
        let req = RpcRequest {
            id: Value::from(1),
            method: "project.create".into(),
            params: serde_json::json!({"name": "foo"}),
        };
        let json = serde_json::to_string(&req).unwrap();
        assert!(json.contains("\"method\":\"project.create\""));
    }

    #[test]
    fn rpc_response_success() {
        let resp = RpcResponse::success(Value::from(1), serde_json::json!({"ok": true}));
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("\"result\""));
        assert!(!json.contains("\"error\""));
    }

    #[test]
    fn rpc_response_error() {
        let resp = RpcResponse::error(
            Value::from(1),
            RpcError::new(RpcErrorCode::MethodNotFound, "nope"),
        );
        let json = serde_json::to_string(&resp).unwrap();
        assert!(json.contains("\"error\""));
        assert!(json.contains("METHOD_NOT_FOUND"));
        assert!(!json.contains("\"result\""));
    }

    #[test]
    fn error_code_serde_screaming_snake() {
        let code = RpcErrorCode::ParseError;
        let json = serde_json::to_string(&code).unwrap();
        assert_eq!(json, "\"PARSE_ERROR\"");

        let parsed: RpcErrorCode = serde_json::from_str("\"PARSE_ERROR\"").unwrap();
        assert_eq!(parsed, RpcErrorCode::ParseError);
    }

    // --- RpcError convenience constructors ---

    #[test]
    fn rpc_error_method_not_found() {
        let err = RpcError::method_not_found("test.method");
        assert_eq!(err.code, RpcErrorCode::MethodNotFound);
        assert!(err.message.contains("test.method"));
    }

    #[test]
    fn rpc_error_not_implemented() {
        let err = RpcError::not_implemented("future_group");
        assert_eq!(err.code, RpcErrorCode::NotImplemented);
        assert!(err.message.contains("future_group"));
    }

    #[test]
    fn rpc_error_parse_error() {
        let err = RpcError::parse_error("bad json");
        assert_eq!(err.code, RpcErrorCode::ParseError);
        assert!(err.message.contains("bad json"));
    }

    #[test]
    fn rpc_error_internal() {
        let err = RpcError::internal("something broke");
        assert_eq!(err.code, RpcErrorCode::InternalError);
        assert!(err.message.contains("something broke"));
    }

    #[test]
    fn rpc_error_new_custom_code() {
        let err = RpcError::new(RpcErrorCode::InternalError, "custom msg");
        assert_eq!(err.code, RpcErrorCode::InternalError);
        assert_eq!(err.message, "custom msg");
    }

    // --- RpcResponse roundtrip (serialize + deserialize) ---

    #[test]
    fn rpc_response_success_roundtrip() {
        let resp = RpcResponse::success(Value::from(42), serde_json::json!({"data": "hello"}));
        let json = serde_json::to_string(&resp).unwrap();
        let parsed: RpcResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.id, Value::from(42));
        assert!(parsed.result.is_some());
        assert!(parsed.error.is_none());
        assert_eq!(parsed.result.unwrap()["data"], "hello");
    }

    #[test]
    fn rpc_response_error_roundtrip() {
        let resp = RpcResponse::error(
            Value::from(7),
            RpcError::new(RpcErrorCode::ParseError, "parse fail"),
        );
        let json = serde_json::to_string(&resp).unwrap();
        let parsed: RpcResponse = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.id, Value::from(7));
        assert!(parsed.result.is_none());
        assert!(parsed.error.is_some());
        let err = parsed.error.unwrap();
        assert_eq!(err.code, RpcErrorCode::ParseError);
        assert_eq!(err.message, "parse fail");
    }

    // --- RpcRequest deserialize ---

    #[test]
    fn rpc_request_deserialize() {
        let json = r#"{"id":1,"method":"status","params":null}"#;
        let req: RpcRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.id, Value::from(1));
        assert_eq!(req.method, "status");
        assert_eq!(req.params, Value::Null);
    }

    // --- handle_connection: use split duplex for bidirectional test ---

    #[tokio::test]
    async fn handle_connection_roundtrip_valid() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let (client, server) = tokio::io::duplex(4096);
        let (mut client_read, mut client_write) = tokio::io::split(client);

        // Spawn server handler with timeout
        let server_handle = tokio::spawn(async move {
            tokio::time::timeout(
                std::time::Duration::from_secs(3),
                handle_connection(server, |req| async move {
                    RpcResponse::success(req.id, serde_json::json!({"echo": req.method}))
                }),
            )
            .await
            .ok();
        });

        // Send valid request
        let request = serde_json::json!({"id": 99, "method": "test.echo", "params": null});
        client_write
            .write_all(format!("{}\n", request).as_bytes())
            .await
            .unwrap();
        client_write.flush().await.unwrap();

        // Read response
        let mut buf = vec![0u8; 4096];
        let n = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            client_read.read(&mut buf),
        )
        .await
        .unwrap()
        .unwrap();
        let resp_str = String::from_utf8(buf[..n].to_vec()).unwrap();
        let resp: RpcResponse = serde_json::from_str(resp_str.trim()).unwrap();
        assert_eq!(resp.id, Value::from(99));
        assert!(resp.result.is_some());
        assert_eq!(resp.result.unwrap()["echo"], "test.echo");

        // Close client to let server finish
        drop(client_write);
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            server_handle,
        )
        .await;
    }

    // --- EDGE CASE: handle_connection with invalid JSON returns parse error ---

    #[tokio::test]
    async fn handle_connection_invalid_json_returns_parse_error_roundtrip() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let (client, server) = tokio::io::duplex(4096);
        let (mut client_read, mut client_write) = tokio::io::split(client);

        let server_handle = tokio::spawn(async move {
            tokio::time::timeout(
                std::time::Duration::from_secs(3),
                handle_connection(server, |_req| async move {
                    RpcResponse::success(Value::from(1), Value::Null)
                }),
            )
            .await
            .ok();
        });

        // Send invalid JSON
        client_write.write_all(b"{{broken json}}\n").await.unwrap();
        client_write.flush().await.unwrap();

        // Read error response
        let mut buf = vec![0u8; 4096];
        let n = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            client_read.read(&mut buf),
        )
        .await
        .unwrap()
        .unwrap();
        let resp_str = String::from_utf8(buf[..n].to_vec()).unwrap();
        let resp: RpcResponse = serde_json::from_str(resp_str.trim()).unwrap();
        assert!(resp.error.is_some(), "invalid JSON should produce error response");
        assert_eq!(resp.error.unwrap().code, RpcErrorCode::ParseError);

        drop(client_write);
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            server_handle,
        )
        .await;
    }

    // --- EDGE CASE: handle_connection with empty line (valid JSON null but invalid request) ---

    #[tokio::test]
    async fn handle_connection_empty_line_returns_parse_error() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let (client, server) = tokio::io::duplex(4096);
        let (mut client_read, mut client_write) = tokio::io::split(client);

        let server_handle = tokio::spawn(async move {
            tokio::time::timeout(
                std::time::Duration::from_secs(3),
                handle_connection(server, |_req| async move {
                    RpcResponse::success(Value::from(1), Value::Null)
                }),
            )
            .await
            .ok();
        });

        // Send an empty line (just newline) — serde_json::from_str("") is error
        client_write.write_all(b"\n").await.unwrap();
        client_write.flush().await.unwrap();

        let mut buf = vec![0u8; 4096];
        let n = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            client_read.read(&mut buf),
        )
        .await
        .unwrap()
        .unwrap();
        let resp_str = String::from_utf8(buf[..n].to_vec()).unwrap();
        let resp: RpcResponse = serde_json::from_str(resp_str.trim()).unwrap();
        assert!(resp.error.is_some(), "empty line should produce parse error");

        drop(client_write);
        let _ = tokio::time::timeout(
            std::time::Duration::from_secs(2),
            server_handle,
        )
        .await;
    }

    // --- RpcErrorCode variants roundtrip ---

    #[test]
    fn rpc_error_code_all_variants_serde() {
        let variants = vec![
            RpcErrorCode::ParseError,
            RpcErrorCode::MethodNotFound,
            RpcErrorCode::NotImplemented,
            RpcErrorCode::InternalError,
        ];
        for v in &variants {
            let json = serde_json::to_string(v).unwrap();
            let parsed: RpcErrorCode = serde_json::from_str(&json).unwrap();
            assert_eq!(*v, parsed, "roundtrip failed for {:?}", v);
        }
    }

    #[test]
    fn rpc_error_code_invalid_params_serde() {
        let json = serde_json::to_string(&RpcErrorCode::InvalidParams).unwrap();
        let parsed: RpcErrorCode = serde_json::from_str(&json).unwrap();
        assert_eq!(RpcErrorCode::InvalidParams, parsed);
    }

    #[test]
    fn rpc_error_code_project_variants_serde() {
        let variants = vec![
            RpcErrorCode::ProjectNotFound,
            RpcErrorCode::ProjectExists,
        ];
        for v in &variants {
            let json = serde_json::to_string(v).unwrap();
            let parsed: RpcErrorCode = serde_json::from_str(&json).unwrap();
            assert_eq!(*v, parsed, "roundtrip failed for {:?}", v);
        }
    }

    #[test]
    fn rpc_error_helper_methods() {
        let e1 = RpcError::parse_error("test parse error");
        assert_eq!(e1.code, RpcErrorCode::ParseError);
        assert!(!e1.message.is_empty());

        let e2 = RpcError::method_not_found("test.method");
        assert_eq!(e2.code, RpcErrorCode::MethodNotFound);
        assert!(e2.message.contains("test.method"));

        let e3 = RpcError::internal("boom");
        assert_eq!(e3.code, RpcErrorCode::InternalError);
        assert!(e3.message.contains("boom"));
    }

    #[test]
    fn rpc_request_id_variants() {
        // Test with numeric id
        let json = r#"{"jsonrpc":"2.0","method":"foo","id":42}"#;
        let req: RpcRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.method, "foo");

        // Test with string id
        let json = r#"{"jsonrpc":"2.0","method":"bar","id":"abc"}"#;
        let req: RpcRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.method, "bar");

        // Test with null id (notification)
        let json = r#"{"jsonrpc":"2.0","method":"baz","id":null}"#;
        let req: RpcRequest = serde_json::from_str(json).unwrap();
        assert_eq!(req.method, "baz");
    }
}
