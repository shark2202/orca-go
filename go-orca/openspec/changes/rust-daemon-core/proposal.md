## Why

go-orca 正在从 Go 迁移到 Rust 技术栈（详见 `go-orca/PRD.md`）。三大支柱——终端、浏览器、computer-use——共享同一个 daemon 基础设施：RPC 通信、项目管理、CLI 命令树、路径管理。没有这一层，后续支柱无法独立开发和测试。

当前代码库的 Go 版 `internal/server/` + `internal/project/` + `internal/rpc/` + `main.go` 提供了参考实现，但 Go→Rust 的语言迁移不是机械翻译——需要基于 Rust 的所有权模型、tokio 异步生态、clap CLI 框架重新设计模块边界。

## What Changes

- 新增 `crates/daemon/`：tokio 异步 daemon 进程，监听 Unix domain socket，实现 newline-JSON RPC 协议
- 新增 `crates/cli/`：clap CLI 命令树，通过 domain socket 连接 daemon，所有命令转为 RPC 调用
- 新增 `crates/project/`：项目管理 CRUD，持久化在 `$ORCA_HOME/projects.json`
- 新增 `crates/paths/`：跨平台 `$ORCA_HOME` 路径解析（Linux `~/.orca`、macOS `~/Library/Application Support/orca`、Windows `%APPDATA%\orca`）
- RPC handler 注册框架：`terminal.*` / `browser.*` / `desktop.*` / `computer.*` 方法名注册，但本 change 只实现 `project.*` 和 `status`，其余返回 `not_implemented`

## Capabilities

### New Capabilities

- `rpc-transport`: Newline-JSON over Unix domain socket 的 RPC 协议。请求 `{id, method, params}` → 响应 `{id, result, error}`。支持并发请求（ID 复用）。
- `project-management`: 项目的创建、列表、删除、更新。每个项目持久化在 `projects.json`，包含 name、cwd、headless 标志、创建时间。
- `cli-command-tree`: clap 驱动的 CLI 命令树，`orca serve` / `orca project *` / `orca status`，通过 RPC 连接运行中的 daemon。
- `daemon-lifecycle`: daemon 进程的启动、优雅关闭（SIGTERM/SIGINT）、socket 文件清理、项目列表恢复。

### Modified Capabilities

(无 — 这是 Rust 迁移的第一个 change，不修改已有 Go capability)

## Impact

- **新增代码**:
  - `crates/daemon/src/` — `main.rs`(daemon 入口)、`rpc.rs`(RPC server)、`handler.rs`(handler 注册)
  - `crates/cli/src/` — `main.rs`(CLI 入口)、`commands/`(子命令)
  - `crates/project/src/` — `lib.rs`、`manager.rs`、`model.rs`
  - `crates/paths/src/` — `lib.rs`(跨平台路径解析)
  - `Cargo.toml` (workspace 根)
- **新增依赖**:
  - `tokio` — 异步运行时
  - `clap` — CLI 参数解析
  - `serde` / `serde_json` — 序列化
  - `chrono` — 时间处理
  - `uuid` — session/tab ID 生成
  - `dunce` — 路径规范化（跨平台）
- **构建**: `cargo build --release` 生成 `orca` 单二进制（CLI + daemon 合一）
- **平台**: Linux / macOS / Windows 全支持（domain socket 在 Windows 用 named pipe 兼容层）
