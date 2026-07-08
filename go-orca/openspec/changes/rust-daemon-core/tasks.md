## 1. Workspace & Crate Scaffold

- [ ] 1.1 创建根 `Cargo.toml` — workspace 定义，members = `crates/*`
- [ ] 1.2 创建 `crates/paths/Cargo.toml` + `src/lib.rs` — `OrcaHome` 路径解析（Linux `~/.orca`，macOS `~/Library/Application Support/orca`，Windows `%APPDATA%\orca`）
- [ ] 1.3 创建 `crates/project/Cargo.toml` + `src/lib.rs` — `Project` struct + `ProjectManager` trait 声明
- [ ] 1.4 创建 `crates/daemon/Cargo.toml` + `src/main.rs` — `[[bin]] name = "orca"`，依赖 `project` + `paths`
- [ ] 1.5 `cargo build` 全 workspace 编译通过

## 2. 数据模型 & 项目管理

- [ ] 2.1 `crates/project/src/model.rs` — `Project { name, cwd, headless, created_at }`，serde Serialize/Deserialize
- [ ] 2.2 `crates/project/src/manager.rs` — `ProjectManager { projects_file: PathBuf, projects: HashMap<String, Project> }`，`load()/save()/create()/list()/delete()/update()`
- [ ] 2.3 `ProjectManager` 单测 — create → save → load 往返、delete 不存在 key 返回 Err、空文件恢复
- [ ] 2.4 `crates/paths/src/lib.rs` — `OrcaHome` struct + `init()` 创建目录、`socket_path()` 返回 `$ORCA_HOME/run/orca.sock`

## 3. RPC 协议

- [ ] 3.1 `crates/daemon/src/rpc.rs` — `RpcRequest { id, method, params }` + `RpcResponse { id, result, error }` 结构
- [ ] 3.2 `RpcServer` — `tokio::net::UnixListener` accept 循环，每连接 spawn 任务，`AsyncBufReadExt::read_line` 分帧
- [ ] 3.3 并发请求处理 — 同一连接上可交错发送多个请求，每个请求独立 spawn，响应按 id 回写
- [ ] 3.4 错误处理 — 无效 JSON 返回 parse error、未知 method 返回 not_implemented、连接断开自动清理

## 4. Handler 注册框架

- [ ] 4.1 `crates/daemon/src/handler.rs` — `trait Handler: Send + Sync { fn handle(&self, method: &str, params: Value) -> Result<Value, RpcError>; }`
- [ ] 4.2 `HandlerRegistry` — `HashMap<String, Arc<dyn Handler>>`，按方法名前缀匹配路由（`project.create` 匹配到 `ProjectHandler`）
- [ ] 4.3 `ProjectHandler` — 实现 `project.create/list/delete/update`，委托给 `ProjectManager`
- [ ] 4.4 `StatusHandler` — 实现 `status`（返回 daemon 版本 + 活跃连接数）
- [ ] 4.5 Placeholder handler — `terminal.*`、`browser.*`、`desktop.*`、`computer.*` 返回 `not_implemented`

## 5. CLI 命令树

- [ ] 5.1 `crates/daemon/src/cli.rs` — clap `#[derive(Parser)]` 顶层，`#[command(subcommand)] enum Commands { Serve, Project(ProjectCmd), Status }`
- [ ] 5.2 `orca serve [--fork]` — 启动 daemon（如已运行则提示 port in use；--fork 后台化）
- [ ] 5.3 `orca project create --name <name> --cwd <path> [--headless] [--json]` — 发 RPC `project.create`
- [ ] 5.4 `orca project list [--json]` — 发 RPC `project.list`
- [ ] 5.5 `orca project delete --name <name> [--json]` — 发 RPC `project.delete`
- [ ] 5.6 `orca project update --name <name> [--cwd <path>] [--headless <bool>] [--json]` — 发 RPC `project.update`
- [ ] 5.7 `orca status [--json]` — 发 RPC `status`

## 6. RPC Client (CLI → Daemon)

- [ ] 6.1 `crates/daemon/src/client.rs` — `RpcClient { stream: UnixStream }`，`connect(socket_path)` → `send(method, params) -> Result<Response>`
- [ ] 6.2 超时 + 重连 — 默认 5s 超时，连接失败时提示 "daemon not running, run `orca serve` first"
- [ ] 6.3 `--json` 输出 — CLI 根据 flag 决定是人类可读还是 `serde_json::to_string_pretty`
- [ ] 6.4 CLI 集成测试 — 启动 daemon → `project create` → `project list` → `project delete` → 关闭 daemon

## 7. 优雅关闭 & 生命周期

- [ ] 7.1 `tokio::signal::ctrl_c()` + Unix `SIGTERM` 监听 — `CancellationToken`
- [ ] 7.2 关闭流程: cancel token → 拒绝新连接 → 等待已有请求完成（5s timeout）→ 关闭 listener → 删除 socket 文件
- [ ] 7.3 `orca serve --fork` — 后台进程 fork（Unix: `daemonize` crate; Windows: spawn + detach）
- [ ] 7.4 daemon 启动时从 `projects.json` 恢复项目列表

## 8. 跨平台适配

- [ ] 8.1 Windows: 用 `\\.\pipe\orca` named pipe 替代 domain socket — `tokio::net::windows::named_pipe`
- [ ] 8.2 `crates/paths/src/lib.rs` — 三平台 `$ORCA_HOME` 默认路径测试
- [ ] 8.3 Windows `cargo build --release` 通过，`orca serve` 可启动
- [ ] 8.4 macOS `cargo build --release` 通过，`orca serve` 可启动
- [ ] 8.5 Linux `cargo build --release` 通过，`orca serve` 可启动
