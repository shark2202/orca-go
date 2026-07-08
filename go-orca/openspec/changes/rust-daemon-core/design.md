## Context

go-orca 的 Rust 迁移从最底层基础设施开始。daemon + RPC + 项目管理 + CLI 是三大支柱（终端、浏览器、computer-use）的共同依赖。本 change 建立这一层，后续 change 在此之上叠加能力。

参考 Go 版实现：`internal/rpc/`（newline-JSON RPC server）、`internal/project/`（CRUD + projects.json）、`internal/server/`（daemon 入口 + handler 注册）、`main.go`（CLI 命令树）。但 Rust 迁移不是逐文件翻译——需要利用 Rust 的所有权、tokio 异步、clap derive 宏重新设计模块边界。

## Goals / Non-Goals

**Goals:**
- daemon 进程通过 tokio 监听 Unix domain socket，处理 newline-JSON RPC 请求
- CLI 通过 clap derive 定义命令树，连接 daemon socket 发送 RPC
- 项目管理持久化到 `projects.json`，daemon 启动时恢复
- `$ORCA_HOME` 跨平台路径解析
- 优雅关闭：SIGTERM/SIGINT → 清理 socket → 退出
- RPC handler 注册框架可扩展（后续 change 注册 `terminal.*` / `browser.*` 等）

**Non-Goals:**
- 终端 PTY 管理（C2 `terminal-native`）
- 浏览器 CDP 自动化（C3 `browser-chromiumoxide`）
- GUI 窗口 / CEF 嵌入（C4 `gui-wxdragon`）
- computer-use 无障碍 API（C5 `computer-use-windows`）
- 会话持久化 / 历史记录（C6 `session-persistence`）
- `terminal.send` / `browser.goto` 等实际业务 handler（本 change 返回 `not_implemented`）

## Decisions

### D1: Workspace 结构 — Cargo workspace + 4 crates

**选择:** 根 `Cargo.toml` 定义 workspace，members 为 `crates/daemon`、`crates/cli`、`crates/project`、`crates/paths`。

**理由:**
- workspace 共享 `Cargo.lock` 和 `target/`，构建一致
- crate 分离使后续 change 可独立添加 `crates/terminal`、`crates/browser` 等
- `daemon` 依赖 `project` + `paths`；`cli` 依赖 `paths`（仅用于 socket 路径）；`project` 依赖 `paths`
- `orca` 二进制由 `daemon` crate 产出（`[[bin]] name = "orca"`），CLI 逻辑也在 daemon crate 内（单一二进制）

**备选:**
- 单 crate + features：模块边界模糊，不利后续并行开发
- 每个 crate 独立 Cargo.toml（非 workspace）：依赖版本可能漂移

### D2: RPC 协议 — Newline-JSON over domain socket

**选择:** 沿用 Go 版的 newline-JSON RPC 协议。请求 `{"id":<n>,"method":"<string>","params":<obj>}\n`，响应 `{"id":<n>,"result":<obj>,"error":null|{"code":"<string>","message":"<string>"}}\n`。

**理由:**
- 与 Go 版协议兼容，CLI 可连旧 daemon 测试
- newline 分帧简单可靠，无需长度前缀
- JSON 可读，便于调试

**实现:**
- daemon: `tokio::net::UnixListener` → `tokio::io::AsyncBufReadExt::read_line` → `serde_json::from_slice` → dispatch → `serde_json::to_vec` + `\n`
- CLI: `tokio::net::UnixStream` → 写请求 + `\n` → 读响应行 → 反序列化
- Windows: `tokio::net::windows::named_pipe`（或回退到 `\\.\pipe\orca` 路径的 named pipe）

### D3: Handler 注册 — trait-based dispatch

**选择:** 定义 `trait Handler { async fn handle(&self, method: &str, params: Value) -> Result<Value, RpcError>; }`，daemon 持有 `HashMap<String, Arc<dyn Handler>>`，按方法名前缀路由。

**理由:**
- 后续 change 只需实现 `TerminalHandler`、`BrowserHandler` 并注册，不修改 daemon 核心
- trait object 比 enum dispatch 灵活（crate 边界清晰）
- 方法名前缀路由（`terminal.*` → TerminalHandler）避免 flat map 膨胀

**备选:**
- 函数指针 `HashMap<String, fn(Value) -> Result>`：不支持 async
- enum dispatch：每加一个 pillar 要改 enum，违反开闭原则

### D4: CLI 命令树 — clap derive + subcommand enum

**选择:** `clap::Parser` derive，顶层 `#[command(subcommand)] enum Commands { Serve, Project(ProjectCmd), Status }`。

**理由:**
- clap derive 宏提供类型安全的参数解析
- subcommand enum 自然映射命令树
- `--json` 全局 flag 控制输出格式
- CLI 不直接执行业务逻辑，而是构造 RPC 请求发往 daemon

### D5: 项目管理 — JSON 文件 + 内存索引

**选择:** `projects.json` 单文件持久化，daemon 启动时读入 `HashMap<String, Project>`，每次变更全量写回。

**理由:**
- 项目数量小（通常 <100），全量写回性能足够
- 避免引入数据库依赖
- 文件格式可读，便于人工检查

**备选:**
- SQLite：过度设计，增加构建依赖
- 每项目一个 JSON：碎片化，列表查询要扫目录

### D6: 优雅关闭 — tokio signal + CancellationToken

**选择:** `tokio::signal::ctrl_c()` + `tokio::signal::unix::signal(SIGTERM)` → `CancellationToken::cancel()` → 等待所有连接处理完毕 → 删除 socket 文件 → 退出。

**理由:**
- 确保 socket 文件清理，避免下次启动 "address already in use"
- CancellationToken 可传递给子任务，实现级联取消
- Windows 只有 ctrl_c，SIGTERM 用 `tokio::signal::windows` 模块

### D7: Windows domain socket — named pipe 兼容

**选择:** 在 Windows 上用 `\\.\pipe\orca` named pipe 替代 Unix domain socket。路径通过 `paths::socket_path()` 返回平台适当的值。

**理由:**
- `tokio::net::windows::named_pipe` 提供 async API
- 协议层（newline-JSON）不变，只是传输层替换
- `paths::socket_path()` 统一抽象，上层不感知平台差异

## Risks / Trade-offs

### [风险] Windows named pipe 权限
→ 缓解: 默认 DACL 允许当前用户访问；服务器场景文档说明调整权限

### [风险] tokio named pipe API 成熟度
→ 缓解: 回退到同步 `std::os::windows::fs` + 线程池；或用 `interprocess` crate

### [权衡] 全量写回 projects.json vs 增量
→ 项目数量小，全量写回简单可靠；若未来量大可改 WAL

### [风险] CLI 与 daemon 版本不匹配
→ 缓解: `orca status` 返回 daemon 版本号；CLI 检查版本兼容性
