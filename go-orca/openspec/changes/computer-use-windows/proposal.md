## Why

桌面 GUI 自动化是 go-orca 的第三支柱。参考 Go 版 `internal/desktop/`（89% 完成的 40+ 文件实现）和原版 orca 的 `orca computer` CLI。Rust 版使用 `windows` crate 的 typed COM 绑定替代 Go 的 `go-ole` late binding，更安全更高效。Phase 1 仅 Windows（RDP 隔离 + IUIAutomation），Linux/macOS 标记 🔜。

## What Changes

- 新增 `crates/desktop/`：虚拟桌面会话管理（Windows RDP）、screencast 帧流
- 新增 `crates/computer-use/`：UI Automation COM 引擎、截图、输入注入、安全防护
- 新增 `computer.*` RPC handler：`list-apps` / `list-windows` / `get-app-state` / `click` / `type-text` / `press-key` / `hotkey` / `scroll` / `drag` / `set-value` / `perform-secondary-action` / `paste-text` / `is` / `get` / `capabilities` / `permissions`
- 新增 `desktop.*` RPC handler：`create` / `list` / `start` / `stop` / `screenshot` / `exec` / `kill`
- 双进程模型：daemon（控制面）+ agent（数据面，运行在 RDP 会话内）
- Named pipe IPC：daemon ↔ agent（`\\.\pipe\orca-desktop-<id>`）
- 安全防护：blocked apps 黑名单 + 密码字段 redaction

## Capabilities

### New Capabilities

- `desktop-session-lifecycle`: Windows RDP 虚拟桌面会话的创建、列举、启动、停止、销毁。每会话独立用户账户 + winsta0 + DWM + Shell。
- `computer-use-uia`: Windows UI Automation COM 引擎（IUIAutomation）。元素树遍历、属性查询、Pattern 调用（Invoke/Value/ScrollItem/Toggle）。元素缓存 + refcount。
- `computer-screenshot`: GDI BitBlt 截图 → PNG/JPEG base64。per-session 虚拟屏幕。
- `computer-input`: SendInput 输入注入。鼠标点击/移动/拖拽/滚动 + 键盘输入/快捷键。per-session 输入队列。
- `computer-safety`: blocked apps 黑名单（1Password/Bitwarden/Dashlane 等）+ 密码字段检测 + redaction。
- `desktop-screencast`: 周期截图（100ms/帧）→ JPEG → WebSocket 推流。点击/键盘 WebSocket → agent SendInput。

### Modified Capabilities

- `rpc-handler-registry`（来自 C1）: 新增 `computer.*` 和 `desktop.*` 方法注册

## Impact

- **新增代码**:
  - `crates/desktop/src/` — `lib.rs`、`manager.rs`(会话生命周期)、`session.rs`(状态)、`screencast.rs`(帧流)
  - `crates/computer-use/src/` — `lib.rs`(agent 入口 + IPC)、`windows/`(IUIAutomation + BitBlt + SendInput)、`tree.rs`(元素树序列化)、`screenshot.rs`、`input.rs`、`safety.rs`
  - `crates/daemon/src/handlers/desktop.rs` — `desktop.*` RPC handler
  - `crates/daemon/src/handlers/computer.rs` — `computer.*` RPC handler（转发到 agent）
- **新增依赖**:
  - `windows` — Win32/COM 绑定（IUIAutomation、GDI、SendInput、WTS、NetApi32）
- **运行时**: Windows Server（多并发 RDP）或 Windows 10/11 Pro + RDPWrap；daemon 需 SYSTEM 权限（SE_TCB_NAME）
- **依赖 change**: `rust-daemon-core` (C1) — RPC 框架 + handler 注册
