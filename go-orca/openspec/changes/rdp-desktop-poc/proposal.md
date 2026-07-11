## Why

PRD 定义了虚拟桌面 + computer-use 桌面 GUI 自动化能力（M3-M4 阶段），但 Rust 版尚无任何实现——`crates/desktop/` 和 `crates/computer-use/` 不存在。Go 参照实现（89% 完成，62/70 tasks）验证了技术路线可行，但 Rust 版需要独立验证核心链路：RDP 会话隔离、IUIAutomation COM 绑定、GDI 截图、SendInput 注入、以及 wxdragon GUI 桌面标签的帧渲染与交互。本次 change 不做完整实现，仅端到端验证核心链路可行。

## What Changes

- **新增 `crates/desktop/`**：RDP 会话管理（WTS 枚举 + NetUserAdd + wfreerdp 启动 + agent 注入 + Named Pipe IPC）
- **新增 `crates/computer-use/`**：UIA 无障碍引擎（COM STA 线程 + IUIAutomation + 元素树枚举 + 截图 + SendInput 输入注入）
- **扩展 `crates/gui/`**：wxdragon 桌面标签页（screencast 帧流渲染 + 鼠标/键盘事件转发，支持人工直接交互操作）
- **扩展 `crates/daemon/`**：注册 `desktop.*` + `computer.*` RPC handler，DaemonState 新增 desktop_sessions 字段
- **扩展 CLI**：`orca desktop create/list/kill` + `orca computer list-apps/get-app-state/click/type-text/press-key/screenshot`

## Capabilities

### New Capabilities

- `rdp-session`: RDP 虚拟桌面会话生命周期管理（创建用户账户、启动 wfreerdp、WTS 会话发现、agent 进程注入、会话终止与清理）
- `uia-engine`: UIA 无障碍树获取与桌面 GUI 自动化（COM STA 线程、IUIAutomation 元素枚举、GDI BitBlt 截图、SendInput 输入注入）
- `desktop-tab`: wxdragon GUI 桌面标签页（screencast 帧流实时渲染、鼠标/键盘事件转发、人工交互操作）
- `desktop-ipc`: Named Pipe 跨会话 IPC（daemon ↔ agent 通信、JSON line 协议、心跳）

### Modified Capabilities

（无已有 spec 需修改）

## Impact

- **新增依赖**：`windows` crate 需扩展 feature flags（WTS、UIA、GDI、NamedPipe、Security）；`image` crate（JPEG 编解码）
- **workspace Cargo.toml**：新增 `desktop`、`computer-use` 成员
- **crates/daemon/**：新增 `desktop_handler.rs`、`computer_handler.rs`，DaemonState 扩展
- **crates/gui/**：`orca_gui_app.rs` 新增桌面标签创建逻辑，新增 `desktop_tab.rs` 模块
- **构建影响**：`windows` crate feature 扩展可能增加编译时间；`image` crate 为新依赖
- **运行时影响**：需要 Admin 权限（NetUserAdd）；wfreerdp 二进制需预装或首次运行下载
