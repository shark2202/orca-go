# Comet Design Handoff

- Change: rdp-desktop-poc
- Phase: design
- Mode: compact
- Context hash: 9aaef4552b6f004cd1d328a69bb6f905d1505348dd27cc00c89d4f1e653904bb

Generated-by: comet-handoff.sh

OpenSpec remains the canonical capability spec. This handoff is a deterministic, source-traceable context pack, not an agent-authored summary.

## openspec/changes/rdp-desktop-poc/proposal.md

- Source: openspec/changes/rdp-desktop-poc/proposal.md
- Lines: 1-33
- SHA256: 8254e1bf541a3bf18065c82cef9456dec60659d9b00378991b45301ca437015d

```md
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

```

## openspec/changes/rdp-desktop-poc/design.md

- Source: openspec/changes/rdp-desktop-poc/design.md
- Lines: 1-80
- SHA256: 557132cb4b7d1f74ac6b2b09573b12e8c8876f561b677b7e15f66b73f6b86529

```md
## Context

PRD M3-M4 阶段定义了虚拟桌面 + computer-use 能力。Go 参照实现（`internal/desktop/`，~40 文件，~110KB）已验证技术路线可行，但 Rust 版从零开始。现有 Rust 代码库已有 daemon + RPC + GUI 骨架，但缺少 `crates/desktop/` 和 `crates/computer-use/`。GUI 的 `DesktopTab` 仅有数据模型骨架（`tab.rs`），无帧渲染和交互能力。

wxdragon 0.9 已验证具备 `Bitmap::from_rgba()` + `DeviceContext::draw_bitmap()` + `AutoBufferedPaintDC`，帧渲染链路可行。

## Goals / Non-Goals

**Goals:**
- 端到端验证 RDP 虚拟桌面会话创建 → agent 注入 → UIA 元素树获取 → 截图 → 输入注入 → GUI 实时显示 + 交互的完整链路
- wxdragon GUI 桌面标签页能实时渲染 screencast 帧流，并支持人工鼠标/键盘直接交互
- AI 自动化（`computer.*` CLI）和人工交互共用同一条 SendInput 输入注入链路
- Named Pipe 跨会话 IPC 验证 daemon（session 0）↔ agent（RDP session）通信可行

**Non-Goals:**
- 完整桌面管理器状态机（creating → active ↔ degraded → terminated）
- heartbeat + 3 次失败 degraded 检测
- 3 步 rollback 阶梯（rollbackUser → rollbackRDP → rollbackAgent）
- 完整 computer-use 命令集（hotkey/scroll/drag/set-value/paste/perform-secondary-action）
- 安全防护（blocked-apps 黑名单、密码字段 redaction、窗口焦点检查）
- 会话持久化与恢复（sessions.json）
- 操作历史（history/*.jsonl + screenshots/）
- 跨平台支持（Linux Xvnc / macOS VM）
- CEF 浏览器嵌入

## Decisions

### D1: RDP 启动方案 — wfreerdp 命令行

**选择**：wfreerdp（FreeRDP Windows 版）命令行启动
**替代方案**：
- `mstsc.exe` — 微软自带但自动化控制困难（需 .rdp 文件 + UI 交互）
- 纯 WTS API 创建会话 — 复杂且无现成 Rust 绑定验证

**理由**：Go 参照实现已验证 wfreerdp 命令行参数完全可控，无需 UI 交互。~3MB 二进制，可首次运行时下载到 `$ORCA_HOME/bin/`。

### D2: Agent 注入 — CreateProcessAsUserW

**选择**：`WTSQueryUserToken` + `CreateEnvironmentBlock` + `CreateProcessAsUserW` 在 daemon 中调用
**理由**：Go 版已验证此路径。daemon 以 Admin 运行时可获取 SE_TCB_NAME 权限（通过 `AdjustTokenPrivileges`）。PoC 阶段可接受手动提权，生产化后再处理 SYSTEM 服务。

### D3: COM STA 线程 — 专用 std::thread + mpsc::channel

**选择**：专用 `std::thread`（非 tokio task）+ `CoInitializeEx(COINIT_APARTMENTTHREADED)` + `mpsc::channel` 分发闭包
**理由**：IUIAutomation 要求 STA。tokio task 不保证 OS 线程亲和性。Go 版用 `runtime.LockOSThread` + goroutine 序列化，Rust 用 `std::thread` + channel 更自然。线程退出时调用 `CoUninitialize`（修复 Go 版遗漏的 bug）。

### D4: GUI 帧渲染 — Bitmap::from_rgba + AutoBufferedPaintDC

**选择**：agent 周期截图（100ms/帧）→ JPEG → Named Pipe → daemon → `image` crate 解码 → RGBA → `Bitmap::from_rgba()` → `AutoBufferedPaintDC::draw_bitmap()`
**替代方案**：
- WebSocket + Canvas — PRD 原方案，但 wxdragon 无 WebSocket 客户端，需额外桥接
- 直接 VNC 客户端 — 过于复杂，偏离 PoC 目标

**理由**：wxdragon 已有 `Bitmap::from_rgba` + `draw_bitmap`，链路最短。AutoBufferedPaintDC 自带双缓冲，避免闪烁。帧率 10 FPS 足够人工监控。

### D5: GUI 交互 — 鼠标/键盘事件 → Named Pipe → agent SendInput

**选择**：wxdragon Panel 的鼠标/键盘事件回调 → 坐标转换 → JSON 请求 → Named Pipe → agent → SendInput
**理由**：人工交互和 AI 自动化共用同一条链路。wxdragon 事件回调直接获取坐标，无需额外桥接。

### D6: Named Pipe 跨会话 — SDDL DACL

**选择**：pipe 创建时设置 SDDL `D:P(A;;GA;;;SY)(A;;GA;;;BA)`（SYSTEM + Admin only）
**理由**：Go 版已验证此 SDDL 允许 session 0 的 daemon 连接 RDP session 的 agent pipe。安全性足够（仅 Admin 可访问）。

### D7: windows crate feature 扩展

**选择**：扩展 `windows` crate features 到覆盖 WTS、UIA、GDI、NamedPipe、Security 所需的 Win32 命名空间
**理由**：`windows` crate v0.58 的类型化 COM 绑定替代 Go 的 `go-ole` IDispatch 晚期绑定，更安全。feature flag 精确控制编译范围。

## Risks / Trade-offs

| 风险 | 缓解 |
|------|------|
| `windows` crate v0.58 可能缺少部分 UIA/WTS 绑定 | 先写 PoC 验证 `CoCreateInstance::<CUIAutomation>` + `ElementFromHandle` 编译通过；缺失时用 raw syscall 补 |
| COM STA 线程 + tokio async 桥接复杂 | agent 侧纯同步（COM 线程 + pipe 同步读写），daemon 侧用 `tokio::task::spawn_blocking` 桥接 |
| CreateProcessAsUserW 需要 SE_TCB_NAME 权限 | PoC 阶段手动 `AdjustTokenPrivileges`；生产化后以 SYSTEM 服务运行 |
| wfreerdp 二进制分发 | 首次运行时从 GitHub Release 下载到 `$ORCA_HOME/bin/`，类似 cef-rs 的 build.rs 模式 |
| 帧渲染性能（10 FPS JPEG 解码 + Bitmap 创建） | `image` crate JPEG 解码 ~1ms/帧；Bitmap::from_rgba 零拷贝传递；10 FPS 在 100ms 间隔内完成 |
| 跨会话 Named Pipe 连接延迟 | daemon 侧 `CreateFileW` 轮询拨号（Go 版已验证，100ms 间隔 × 30 次 = 3s 超时） |

```

## openspec/changes/rdp-desktop-poc/tasks.md

- Source: openspec/changes/rdp-desktop-poc/tasks.md
- Lines: 1-85
- SHA256: 80433ce5ae49d0424c21af0ae51a7f3f37ba416d9bc0d66dad4c4b716e2f0d37

[TRUNCATED]

```md
## 1. Crate 脚手架

- [ ] 1.1 创建 `crates/desktop/Cargo.toml`，声明 `windows`（WTS/GDI/NamedPipe/Security features）、`tokio`、`serde`、`image` 依赖
- [ ] 1.2 创建 `crates/computer-use/Cargo.toml`，声明 `windows`（UIA/GDI/Input features）、`image`、`serde` 依赖
- [ ] 1.3 在 workspace `Cargo.toml` 添加 `desktop`、`computer-use` 成员
- [ ] 1.4 配置 `#[cfg(windows)]` 条件编译门控，`#[cfg(not(windows))]` 返回 `ErrPlatformNotSupported`

## 2. Desktop 会话管理

- [ ] 2.1 定义 `DesktopSession` 结构体：`{ id, project, username, password, wts_session_id, agent_process, status }`
- [ ] 2.2 实现 `DesktopManager::create(project)` — 生成 ID + 创建本地用户账户（`NetUserAdd` USER_INFO_1 + `NetLocalGroupAddMembers` Remote Desktop Users 组）
- [ ] 2.3 实现 wfreerdp 启动 — 构造命令行参数 `wfreerdp /v:localhost /u:<user> /p:<pass> /cert:ignore`，`Command::spawn`
- [ ] 2.4 实现 WTS 会话发现 — `WTSEnumerateSessionsW` 轮询 diff 新会话，匹配用户名获取 WTS session ID
- [ ] 2.5 实现 agent 注入 — `WTSQueryUserToken` + `CreateEnvironmentBlock` + `CreateProcessAsUserW` 在 RDP session 内启动 agent 二进制
- [ ] 2.6 实现 `DesktopManager::kill(id)` — `WTSLogoffSession` + 终止 agent + `NetUserDel` 清理用户
- [ ] 2.7 实现 `DesktopManager::list()` — 返回活跃会话列表

## 3. Named Pipe IPC

- [ ] 3.1 实现 agent 端 pipe server — `CreateNamedPipeW` + SDDL DACL `D:P(A;;GA;;;SY)(A;;GA;;;BA)` + `ConnectNamedPipe`
- [ ] 3.2 实现 daemon 端 pipe client — `CreateFileW` 轮询连接（100ms 间隔 × 30 次）+ 请求多路复用
- [ ] 3.3 实现 JSON line 协议 — `PipeRequest{id, method, params}` / `PipeResponse{id, result, error}`
- [ ] 3.4 实现 daemon 端 tokio 异步桥接 — `tokio::task::spawn_blocking` 封装同步 pipe I/O

## 4. COM 线程

- [ ] 4.1 实现 `COMThread` — 专用 `std::thread` + `CoInitializeEx(COINIT_APARTMENTTHREADED)` + `mpsc::channel` 分发
- [ ] 4.2 实现 `submit(closure) -> Result` — 闭包在 COM 线程执行，结果通过 oneshot channel 返回
- [ ] 4.3 实现 `Drop` 时 `CoUninitialize` — 修复 Go 版遗漏的 COM 清理 bug

## 5. UIA 无障碍引擎

- [ ] 5.1 实现 `CoCreateInstance(&CUIAutomation) -> IUIAutomation` — 验证 `windows` crate 绑定可用
- [ ] 5.2 实现 `list_windows()` — `EnumDesktopWindows` + `ElementFromHandle` + 属性提取（Name/ControlType/ProcessId/ClassName）
- [ ] 5.3 实现 `get_app_state(app)` — `FindAll(TreeScope_Children)` + 元素树递归序列化（1200 节点 + 64 深度限制）
- [ ] 5.4 实现 SAFEARRAY 解包 — RuntimeId `SAFEARRAY<i32>` + BoundingRect `SAFEARRAY<f64>` → Rust Vec
- [ ] 5.5 实现 `click_element(index)` — InvokePattern.Invoke → fallback 坐标点击（BoundingRect 中心 + SendInput）
- [ ] 5.6 实现 `type_text(text)` — 逐 rune `SendInput(KEYBDINPUT KEYEVENTF_UNICODE)`
- [ ] 5.7 实现 `press_key(key)` — vk map + down/up `SendInput`

## 6. 截图

- [ ] 6.1 实现 GDI BitBlt 截图 — `GetDC(NULL)` → `CreateCompatibleDC` → `BitBlt` → `GetDIBits` → BGRA→RGBA 转换
- [ ] 6.2 实现 JPEG 编码 — `image` crate，quality 60
- [ ] 6.3 实现 RAII GDI 句柄管理 — Drop wrapper 调用 `DeleteObject`/`DeleteDC`/`ReleaseDC`
- [ ] 6.4 实现降采样 — 超过 1280px 边长时 nearest-neighbor 降采样

## 7. 输入注入

- [ ] 7.1 实现 `click(x, y)` — `SetCursorPos` + `SendInput(MOUSEINPUT leftdown/up)`，35ms 间隔
- [ ] 7.2 实现 `type_text(text)` — 逐 rune `SendInput(KEYBDINPUT KEYEVENTF_UNICODE)`
- [ ] 7.3 实现 `press_key(key)` — virtual key map + down/up `SendInput`

## 8. Screencast 帧泵

- [ ] 8.1 实现 `ScreencastManager` — per-session 截图泵（100ms/帧），通过 Named Pipe 请求 agent 截图
- [ ] 8.2 实现 `tokio::sync::broadcast` 扇出 — N 订阅者（GUI 标签 + CLI screenshot），最后订阅者离开时停止泵

## 9. GUI 桌面标签页

- [ ] 9.1 实现 `desktop_tab.rs` — DesktopTab 渲染器：持有 broadcast receiver，定时器驱动帧刷新
- [ ] 9.2 实现帧渲染 — JPEG bytes → `image` crate 解码 → RGBA → `Bitmap::from_rgba()` → `AutoBufferedPaintDC::draw_bitmap()`
- [ ] 9.3 实现鼠标事件转发 — Panel 鼠标事件回调 → 坐标转换 → Named Pipe JSON 请求 → agent `SendInput`
- [ ] 9.4 实现键盘事件转发 — Panel 键盘事件回调 → Named Pipe JSON 请求 → agent `SendInput`
- [ ] 9.5 集成到 `orca_gui_app.rs` — 菜单项"New Desktop Tab" + wxNotebook 添加桌面标签页

## 10. RPC Handler

- [ ] 10.1 实现 `desktop_handler.rs` — `desktop.create`/`desktop.list`/`desktop.kill` handler，注册到 `HandlerRegistry`
- [ ] 10.2 实现 `computer_handler.rs` — `computer.list-apps`/`computer.get-app-state`/`computer.click`/`computer.type-text`/`computer.press-key`/`computer.screenshot` handler，转发到 agent via Named Pipe
- [ ] 10.3 扩展 `DaemonState` — 新增 `desktop_sessions` 字段 + `DesktopManager` 实例

## 11. CLI 命令

- [ ] 11.1 添加 `desktop` 子命令组 — `create`/`list`/`kill`，调用 RPC
- [ ] 11.2 添加 `computer` 子命令组 — `list-apps`/`get-app-state`/`click`/`type-text`/`press-key`/`screenshot`，调用 RPC

## 12. 端到端验证

- [ ] 12.1 E2E-1: `orca desktop create` → RDP 会话 active → agent pipe 连接成功

```

Full source: openspec/changes/rdp-desktop-poc/tasks.md

## openspec/changes/rdp-desktop-poc/specs/desktop-ipc/spec.md

- Source: openspec/changes/rdp-desktop-poc/specs/desktop-ipc/spec.md
- Lines: 1-22
- SHA256: e98bef911627e1fd5f875b08fe00a5aabc1b8e567484a451d9e37fed798c7b89

```md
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

```

## openspec/changes/rdp-desktop-poc/specs/desktop-tab/spec.md

- Source: openspec/changes/rdp-desktop-poc/specs/desktop-tab/spec.md
- Lines: 1-29
- SHA256: ed658c967c67307e4cb310e8dd91a19bdfca3b42b023236a95e01bdb915f619d

```md
## ADDED Requirements

### Requirement: 桌面标签页实时帧渲染
系统 SHALL 在 wxdragon GUI 的 wxNotebook 中内嵌桌面标签页，通过 screencast 帧流实时渲染 RDP 桌面画面。

#### Scenario: 打开桌面标签看到实时画面
- **WHEN** 用户在 GUI 中打开桌面标签页（关联 desktop ID）
- **THEN** 标签页内实时显示 RDP 桌面画面（10 FPS，JPEG 解码 → Bitmap::from_rgba → draw_bitmap）

### Requirement: 桌面标签页鼠标交互
系统 SHALL 支持在桌面标签页上直接进行鼠标点击操作，事件转发到 agent 执行 SendInput。

#### Scenario: 鼠标点击画面响应
- **WHEN** 用户在桌面标签页上点击某个位置
- **THEN** RDP 桌面内对应位置收到鼠标点击事件，画面实时更新

### Requirement: 桌面标签页键盘交互
系统 SHALL 支持在桌面标签页上直接进行键盘输入操作，事件转发到 agent 执行 SendInput。

#### Scenario: 键盘输入画面响应
- **WHEN** 用户在桌面标签页上按下键盘按键
- **THEN** RDP 桌面内收到对应键盘事件，画面实时更新

### Requirement: AI 自动化与人工交互共用输入链路
AI 自动化（`computer.*` CLI）和人工交互 SHALL 共用同一条 SendInput 输入注入链路。

#### Scenario: AI 点击后 GUI 标签同步显示
- **WHEN** AI 执行 `orca computer click --element-index N`
- **THEN** GUI 桌面标签页实时显示点击效果（与人工点击效果一致）

```

## openspec/changes/rdp-desktop-poc/specs/rdp-session/spec.md

- Source: openspec/changes/rdp-desktop-poc/specs/rdp-session/spec.md
- Lines: 1-33
- SHA256: f9489672c738bbc72524f18b232f89712d3e9cdebf6d24ae58ed6c47d445c62f

```md
## ADDED Requirements

### Requirement: 创建 RDP 虚拟桌面会话
系统 SHALL 支持通过 `orca desktop create --project <name>` 创建 RDP 虚拟桌面会话，包括：创建本地 Windows 用户账户、将该账户加入 Remote Desktop Users 组、启动 wfreerdp 连接 localhost:3389。

#### Scenario: 成功创建 RDP 会话
- **WHEN** 用户执行 `orca desktop create --project test`
- **THEN** 系统创建本地用户账户 `orca-test-<id>`，启动 wfreerdp 进程，返回 desktop ID

#### Scenario: wfreerdp 连接成功
- **WHEN** wfreerdp 进程启动后
- **THEN** 通过 WTS 枚举发现新的 RDP 会话，会话状态为 Active

### Requirement: 在 RDP 会话内注入 agent 子进程
系统 SHALL 支持在 RDP 会话内启动 agent 子进程，通过 `WTSQueryUserToken` + `CreateProcessAsUserW` 实现。

#### Scenario: agent 进程启动成功
- **WHEN** RDP 会话已 active
- **THEN** agent 子进程在该会话内运行，通过 Named Pipe 与 daemon 建立连接

### Requirement: 终止 RDP 会话
系统 SHALL 支持通过 `orca desktop kill --desktop <id>` 终止会话，包括 WTSLogoffSession + NetUserDel 清理。

#### Scenario: 成功终止会话
- **WHEN** 用户执行 `orca desktop kill --desktop d1`
- **THEN** RDP 会话终止，agent 进程退出，用户账户删除

### Requirement: 列举桌面会话
系统 SHALL 支持通过 `orca desktop list` 返回所有活跃桌面会话。

#### Scenario: 返回会话列表
- **WHEN** 用户执行 `orca desktop list`
- **THEN** 返回包含 desktop ID、project、status 的列表

```

## openspec/changes/rdp-desktop-poc/specs/uia-engine/spec.md

- Source: openspec/changes/rdp-desktop-poc/specs/uia-engine/spec.md
- Lines: 1-43
- SHA256: cb1c486858d3d33b531682dee5c040109d2fc2527da482860e206a0ec37bb271

```md
## ADDED Requirements

### Requirement: 获取 UIA 无障碍元素树
系统 SHALL 支持通过 `orca computer get-app-state --desktop <id> --app <app>` 获取指定应用的 UIA 无障碍元素树，包含元素索引、controlType、name、value、frame、actions。

#### Scenario: 获取计算器元素树
- **WHEN** RDP 桌面内运行 calc.exe，执行 `orca computer get-app-state --desktop d1 --app calc`
- **THEN** 返回 JSON 包含元素树（含按钮、显示框等）和截图 base64

### Requirement: 截图捕获
系统 SHALL 支持通过 GDI BitBlt 捕获桌面截图，编码为 JPEG。

#### Scenario: 截图返回
- **WHEN** 执行 `orca computer screenshot --desktop d1`
- **THEN** 返回 JPEG 格式截图（base64 编码）

### Requirement: 鼠标点击
系统 SHALL 支持通过 `orca computer click --desktop <id> --app <app> --element-index <n>` 执行语义点击（InvokePattern 或坐标点击）。

#### Scenario: 点击计算器按钮
- **WHEN** 执行 `orca computer click --desktop d1 --app calc --element-index 5`
- **THEN** 计算器对应按钮被点击，返回更新后的 app-state

### Requirement: 键盘文本输入
系统 SHALL 支持通过 `orca computer type-text --desktop <id> --app <app> --text <text>` 输入文本。

#### Scenario: 输入文本
- **WHEN** 执行 `orca computer type-text --desktop d1 --app notepad --text hello`
- **THEN** 目标应用接收到文本输入

### Requirement: 按键操作
系统 SHALL 支持通过 `orca computer press-key --desktop <id> --app <app> --key <key>` 执行按键操作。

#### Scenario: 按 Enter 键
- **WHEN** 执行 `orca computer press-key --desktop d1 --app calc --key Enter`
- **THEN** 目标应用接收到 Enter 按键

### Requirement: 列举桌面应用
系统 SHALL 支持通过 `orca computer list-apps --desktop <id>` 返回桌面内运行的应用列表。

#### Scenario: 返回应用列表
- **WHEN** 执行 `orca computer list-apps --desktop d1`
- **THEN** 返回包含进程名、PID、窗口标题的应用列表

```
