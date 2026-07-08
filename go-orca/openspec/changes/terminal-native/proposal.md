## Why

终端是 go-orca 的第一支柱。Go 版使用 xterm.js + WebSocket 帧流方案，Rust 版改为原生终端——portable-pty 管理 PTY，vte 解析 ANSI/VT100，wxdragon DeviceContext 自绘字符网格。参考 herdr（Rust 终端 multiplexer，portable-pty + vte）的成熟实践。终端必须支持 full-screen TUI（vim/htop/less/top/emacs），否则不可用。

## What Changes

- 新增 `crates/terminal/`：PTY 管理（portable-pty）、ANSI 解析（vte）、字符网格模型、DeviceContext 渲染
- 新增 `terminal.*` RPC handler：`create` / `send` / `read` / `stop` / `list` / `show` / `wait` / `close` / `rename`
- PTY resize：`set_size(rows, cols)` → 通知 vim/htop 重新绘制
- SGR mouse mode 转发：鼠标事件 → ANSI 序列写入 PTY stdin
- 滚动缓冲区：环形缓冲区，10k 行可配置
- 24bit 真彩色：vte 全量支持

## Capabilities

### New Capabilities

- `pty-management`: PTY 生命周期管理。跨平台 spawn shell（Linux/macOS 默认 `$SHELL`，Windows `conhost.exe` + `cmd/powershell`）。stdin 写入零延迟，stdout/stdout 异步读取。
- `ansi-rendering`: VT100/ANSI 转义序列解析（vte），更新字符网格模型（cell[row][col] = {char, fg, bg, attrs}）。支持 24bit 真彩色、SGR mouse mode、光标控制、滚动区域。
- `terminal-rpc`: `terminal.*` RPC 方法。`create` 创建新 PTY 会话，`send` 写入 stdin，`read` 读取最近输出，`stop`/`close` 终止会话，`list` 列举活跃会话。

### Modified Capabilities

- `rpc-handler-registry`（来自 C1）: 新增 `terminal.*` 方法注册

## Impact

- **新增代码**:
  - `crates/terminal/src/` — `lib.rs`、`pty.rs`(portable-pty 封装)、`grid.rs`(字符网格模型)、`parser.rs`(vte 集成)、`render.rs`(DeviceContext 绘制接口)
  - `crates/daemon/src/handlers/terminal.rs` — `terminal.*` RPC handler
- **新增依赖**:
  - `portable-pty` — PTY 管理（WezTerm 出品）
  - `vte` — ANSI/VT100 解析器
- **依赖 change**: `rust-daemon-core` (C1) — RPC 框架 + handler 注册
