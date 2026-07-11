## ADDED Requirements

### Requirement: Named Pipe 跨会话通信
系统 SHALL 支持 daemon（session 0）通过 Named Pipe 连接 agent（RDP session），使用 JSON line 协议。

#### Scenario: daemon 连接 agent pipe
- **WHEN** agent 在 RDP session 内启动 Named Pipe server
- **THEN** daemon 通过 `CreateFileW` 轮询拨号连接成功，发送 JSON 请求并接收响应

### Requirement: JSON line 协议
系统 SHALL 使用 JSON line 协议（每行一个 JSON 对象）进行 IPC 通信，请求包含 `id`、`method`、`params`，响应包含 `id`、`result`、`error`。

#### Scenario: 请求-响应往返
- **WHEN** daemon 发送 `{"id":1,"method":"get-app-state","params":{"app":"calc"}}`
- **THEN** agent 返回 `{"id":1,"result":{...},"error":null}`

### Requirement: Pipe 安全配置
系统 SHALL 在创建 Named Pipe 时设置 SDDL `D:P(A;;GA;;;SY)(A;;GA;;;BA)`，仅允许 SYSTEM 和 Admin 访问。

#### Scenario: 跨会话 pipe 可访问
- **WHEN** daemon 以 Admin 运行，agent 在 RDP session 以 orca 用户运行
- **THEN** daemon 可成功连接 agent 的 Named Pipe
