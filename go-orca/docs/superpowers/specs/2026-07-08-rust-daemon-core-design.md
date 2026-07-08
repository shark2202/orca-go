---
comet_change: rust-daemon-core
role: technical-design
canonical_spec: openspec
---

# Design: Rust Daemon Core (C1)

## 1. 概述

go-orca Rust 迁移的基础设施层。建立 daemon + RPC + 项目管理 + CLI 命令树，作为后续终端（C2）、浏览器（C3）、GUI（C4）、computer-use（C5）、持久化（C6）的共同依赖。

## 2. 架构

### 2.1 二进制架构

单二进制 `orca`，通过子命令区分 daemon 模式与 CLI 客户端模式：

```
orca serve [--fork]          → daemon 模式: 监听 socket, 处理 RPC
orca project <subcommand>    → CLI 模式: 构造 RPC → 连接 daemon → 打印结果
orca status [--json]         → CLI 模式: 查询 daemon 状态
```

### 2.2 Crate 布局

```
Cargo.toml                    # workspace 根
crates/
├── paths/                    # 纯 lib: 跨平台 $ORCA_HOME 路径
│   ├── Cargo.toml
│   └── src/lib.rs            # OrcaHome struct, init(), socket_path(), pid_path()
├── project/                  # 纯 lib: 项目 CRUD
│   ├── Cargo.toml
│   └── src/
│       ├── lib.rs
│       ├── model.rs          # Project struct
│       └── manager.rs        # ProjectManager
└── daemon/                   # binary "orca"
    ├── Cargo.toml
    └── src/
        ├── main.rs           # 入口: 模式分派
        ├── cli.rs            # clap derive 命令树
        ├── rpc.rs            # RpcServer + RpcClient + 协议结构
        ├── handler.rs        # trait Handler + HandlerRegistry
        ├── project_handler.rs  # project.* 实现
        └── status_handler.rs   # status 实现
```

依赖关系: `daemon → project → paths`

### 2.3 数据流

**Daemon 启动流程:**
```
main() → parse cli args
       → "serve" → check PID file → if alive: exit "already running"
                              → OrcaHome::init() 创建目录
                              → ProjectManager::load() 读 projects.json
                              → 注册 handlers (project.*, status, placeholders)
                              → 写 PID 文件
                              → tokio::net::UnixListener::bind(socket_path)
                              → accept loop: spawn task per connection
                              → 等待 Ctrl+C / SIGTERM
                              → CancellationToken::cancel()
                              → 等待 in-flight 请求 (5s timeout)
                              → 删除 socket + PID 文件
                              → exit
```

**CLI 请求流程:**
```
main() → parse cli args
       → "project create --name foo --cwd /tmp"
       → cli::run(cmd) → RpcClient::connect(socket_path) (5s timeout)
                       → send("project.create", {name, cwd, headless})
                       → read response line
                       → if error: stderr + exit(1)
                       → if --json: serde_json::to_string_pretty
                       → else: 人类可读输出
                       → close connection
```

## 3. 关键技术决策

### D1: Workspace 结构 — Cargo workspace + 3 crates

修正: CLI 不独立为 crate。`crates/daemon/src/cli.rs` 作为模块与 daemon 主体在同一二进制中。

### D2: RPC 协议 — Newline-JSON over domain socket

```
请求: {"id":<n>,"method":"<string>","params":<obj>}\n
响应: {"id":<n>,"result":<obj>,"error":null|{"code":"<string>","message":"<string>"}}\n
```

C1 只实现一次性单请求模式（每连接 1 请求）。多请求复用留给 C2 `terminal.attach` 长连接。

### D3: Handler 路由 — 两层查找

```rust
trait Handler: Send + Sync {
    async fn handle(&self, method: &str, params: Value) -> Result<Value, RpcError>;
}

struct HandlerRegistry {
    exact: HashMap<String, Arc<dyn Handler>>,      // "status" → StatusHandler
    prefix: Vec<(String, Arc<dyn Handler>)>,        // "project." → ProjectHandler
}
```

路由逻辑: 先精确匹配，再前缀匹配。未命中返回 `METHOD_NOT_FOUND`。

### D4: 错误类型

```rust
#[derive(Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum RpcErrorCode {
    ParseError,        // JSON 解析失败
    InvalidRequest,    // 缺少 id/method
    MethodNotFound,    // handler 未注册
    InvalidParams,     // 参数 schema 不匹配
    NotImplemented,    // placeholder (terminal.* 等)
    InternalError,     // handler 内部异常
    ProjectExists,     // create 重名
    ProjectNotFound,   // delete/update 不存在
}

struct RpcError { code: RpcErrorCode, message: String }
```

### D5: 项目管理 — 全量写回 + atomic write

- `projects.json` 单文件，daemon 启动时读入 `HashMap<String, Project>`
- 每次 create/update/delete 后立即全量写回
- Atomic write: 写 `.tmp` → `std::fs::rename()` 覆盖

```rust
struct Project {
    name: String,
    cwd: String,
    headless: bool,
    created_at: chrono::DateTime<chrono::Utc>,
}
```

### D6: 优雅关闭 — CancellationToken + PID 清理

- `tokio::signal::ctrl_c()` + Unix `SIGTERM` / Windows `ctrl_close`/`ctrl_shutdown`
- `CancellationToken` 级联取消所有子任务
- 退出前: 删除 socket 文件 + PID 文件
- PID 文件清理用 `scopeguard::defer!` 确保 panic 路径也清理

### D7: PID 文件 — 防重复启动

- `$ORCA_HOME/run/orca.pid` 写入 daemon PID
- 启动前检查: 读 PID → `kill(pid, 0)` / `OpenProcess` 探活 → 存活则拒绝启动

### D8: `--fork` 后台启动

- Unix: `daemonize` crate (fork + setsid + chdir / + umask)
- Windows: `Command::new(current_exe).arg("serve").spawn()` + detach
- 子进程写 PID 文件后父进程退出

### D9: 跨平台 socket — Unix domain socket / Windows named pipe

```rust
// paths::socket_path()
#[cfg(unix)]
fn socket_path() -> PathBuf { orca_home.join("run/orca.sock") }

#[cfg(windows)]
fn socket_path() -> String { r"\\.\pipe\orca".to_string() }
```

- Unix: `tokio::net::UnixListener`
- Windows: `tokio::net::windows::named_pipe::NamedPipeServer`
- 协议层（newline-JSON）不变，传输层在 `rpc.rs` 内 cfg 分支

### D10: `--json` 输出

- 无 `--json`: 人类可读表格（对齐输出）
- `--json`: `serde_json::to_string_pretty`
- 错误始终到 stderr，退出码非零

## 4. $ORCA_HOME 目录布局

```
$ORCA_HOME/
├── run/
│   ├── orca.sock        # Unix domain socket (Linux/macOS)
│   ├── orca.pid         # daemon PID
│   └── orca.lock        # 启动锁（atomic create, 防并发启动竞争）
├── projects.json        # 项目数据库
├── terminals/           # (C2 未来)
├── browsers/            # (C3 未来)
├── desktops/            # (C5 未来)
├── sessions/            # (C6 未来)
└── history/             # (C6 未来)
```

平台默认路径:
- Linux: `~/.orca`
- macOS: `~/Library/Application Support/orca`
- Windows: `%APPDATA%\orca`

环境变量 `ORCA_HOME` 可覆盖。

## 5. RPC 方法清单

| 方法 | 参数 | 结果 | Handler |
|---|---|---|---|
| `status` | `{}` | `{version, pid, uptime_secs, active_connections}` | StatusHandler |
| `project.create` | `{name, cwd, headless?}` | `{name, cwd, headless, created_at}` | ProjectHandler |
| `project.list` | `{}` | `[{name, cwd, headless, created_at}, ...]` | ProjectHandler |
| `project.delete` | `{name}` | `{deleted: true}` | ProjectHandler |
| `project.update` | `{name, cwd?, headless?}` | `{name, cwd, headless, created_at}` | ProjectHandler |
| `terminal.*` | — | — | Placeholder (NOT_IMPLEMENTED) |
| `browser.*` | — | — | Placeholder |
| `desktop.*` | — | — | Placeholder |
| `computer.*` | — | — | Placeholder |

## 6. CLI 命令树

```
orca
├── serve [--fork] [--json]              # 启动 daemon
├── project
│   ├── create --name <n> --cwd <path> [--headless] [--json]
│   ├── list [--json]
│   ├── delete --name <n> [--json]
│   └── update --name <n> [--cwd <path>] [--headless <bool>] [--json]
├── status [--json]                      # 查询 daemon 状态
├── terminal ...                         # (C2 placeholder, 返回 not_implemented)
├── browser ...                          # (C3 placeholder)
├── desktop ...                          # (C5 placeholder)
└── computer ...                         # (C5 placeholder)
```

## 7. 测试策略

### 7.1 Unit Tests

- `ProjectManager`: create → save → load 往返; delete 不存在 key 返回 Err; 空文件恢复; atomic write 中途不损坏
- `OrcaHome`: 三平台路径解析; `init()` 创建目录; `socket_path()` 平台分支
- `RpcError`: 序列化/反序列化 round-trip; error code 枚举覆盖
- `HandlerRegistry`: 精确匹配优先于前缀; 未命中返回 MethodNotFound

### 7.2 Integration Tests

- RPC round-trip: 启动 daemon（临时 $ORCA_HOME）→ `RpcClient::connect` → `project.create` → 验证响应 → `project.list` → 验证包含 → 关闭 daemon
- PID 文件: 启动 → 检查 PID 文件存在; 二次启动 → 拒绝
- 优雅关闭: 启动 → 发 SIGTERM → 验证 socket 文件删除

### 7.3 Platform Tests

- `#[cfg(unix)]`: UnixListener bind + connect
- `#[cfg(windows)]`: NamedPipeServer create + connect
- 三平台 `cargo build --release` 通过

### 7.4 CLI Tests

- `assert_cmd`: `orca project create --name foo --cwd .` → `orca project list` → 包含 foo → `orca project delete --name foo` → `orca project list` → 不含 foo
- `--json` 输出: 验证 JSON 可解析
- daemon 未运行时: 提示 "daemon not running"

## 8. 依赖清单

```toml
[workspace.dependencies]
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
clap = { version = "4", features = ["derive"] }
chrono = { version = "0.4", features = ["serde"] }
uuid = { version = "1", features = ["v4"] }
thiserror = "1"
scopeguard = "1"

# Unix only
[target.'cfg(unix)'.dependencies]
daemonize = "0.5"

# Windows only
[target.'cfg(windows)'.dependencies]
windows = { version = "0.58", features = ["Win32_System_Threading"] }

[dev-dependencies]
tempfile = "3"
assert_cmd = "2"
predicates = "3"
```

## 9. 风险与缓解

| 风险 | 缓解 |
|---|---|
| Windows named pipe tokio API 成熟度 | 回退到 `interprocess` crate 或同步 `std` + 线程池 |
| CLI/daemon 版本不匹配 | `status` 返回版本号; CLI 检查 major 版本兼容 |
| PID 文件竞争（两个 daemon 同时启动） | atomic create `orca.lock` 文件 + flock/LockFileExclusive |
| projects.json 损坏 | atomic write; 启动时解析失败则备份 + 重新初始化 |

## 10. 非目标

- 终端 PTY 管理（C2）
- 浏览器 CDP 自动化（C3）
- GUI 窗口 / CEF 嵌入（C4）
- computer-use 无障碍 API（C5）
- 会话持久化 / 历史记录（C6）
- `terminal.send` 等业务 handler（本 change 返回 NOT_IMPLEMENTED）
- 多请求复用同一连接（留给 C2）
