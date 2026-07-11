---
change: rdp-desktop-poc
design-doc: docs/superpowers/specs/2026-07-11-rdp-desktop-poc-design.md
base-ref: 28420986d1edda896cbce09c8884bdf2d607b8ee
---

# RDP 虚拟桌面自动化控制 — 实施计划

> 参照设计文档 `docs/superpowers/specs/2026-07-11-rdp-desktop-poc-design.md`

## 执行顺序

按依赖关系排序，风险前置验证优先：

```
Phase 1: 基础设施验证 (Task 1)
    ↓
Phase 2: Computer-Use 核心 (Task 4 → 5 → 6 → 7)
    ↓
Phase 3: Pipe IPC (Task 3)
    ↓
Phase 4: Agent 入口 (Task 3 + 4 + 5 + 6 + 7 → agent main)
    ↓
Phase 5: Desktop 会话管理 (Task 2)
    ↓
Phase 6: Screencast 帧泵 (Task 8)
    ↓
Phase 7: Daemon 集成 (Task 10 + 11)
    ↓
Phase 8: GUI 桌面标签 (Task 9)
    ↓
Phase 9: E2E 验证 (Task 12)
```

## Phase 1: Crate 脚手架与编译验证

### Task 1.1-1.2: 创建 Cargo.toml

**文件**：
- `crates/desktop/Cargo.toml` — `windows` features: `Win32_System_RemoteDesktop`, `Win32_System_Threading`, `Win32_Security`, `Win32_Networking_WinSock`, `Win32_Foundation`; `tokio`(full), `serde`/`serde_json`, `image`, `uuid`, `thiserror`; `[[bin]] name = "orca-agent" path = "src/main.rs"`
- `crates/computer-use/Cargo.toml` — `windows` features: `Win32_UI_Accessibility`, `Win32_Graphics_Gdi`, `Win32_UI_Input_KeyboardAndMouse`, `Win32_System_Com`, `Win32_System_Ole`, `Win32_UI_WindowsAndMessaging`, `Win32_Foundation`; `image`, `serde`/`serde_json`, `thiserror`

### Task 1.3: workspace Cargo.toml

添加 `"crates/desktop"`, `"crates/computer-use"` 到 `members`

### Task 1.4: 条件编译门控

两个 crate 的 `src/lib.rs` 骨架：
```rust
#[cfg(windows)]
pub mod session;  // desktop
pub mod com_thread;  // computer-use
// ...

#[cfg(not(windows))]
compile_error!("This crate only supports Windows");
```

**⚠ 风险验证**：`cargo build -p desktop -p computer-use` 必须通过——验证 `windows` crate v0.58 的 UIA/WTS 绑定存在。若绑定缺失，需改用 raw syscall（降级路径）。

**验证**：`cargo build -p desktop -p computer-use` 编译成功

## Phase 2: Computer-Use 核心

### Task 4: COM 线程

**文件**：`crates/computer-use/src/com_thread.rs`

1. `COMThread` 结构体：`tx: mpsc::Sender<COMTask>`, `handle: Option<JoinHandle<()>>`
2. `new()` — `std::thread::spawn` 创建 STA 线程，`CoInitializeEx(None, COINIT_APARTMENTTHREADED)`
3. `submit<F, R>(&self, f: F) -> Result<R>` — oneshot channel 返回结果
4. `Drop` — 发送终止信号 + `join` + `CoUninitialize()`

**验证**：单元测试 — 提交闭包验证返回值

### Task 5: UIA 引擎

**文件**：`crates/computer-use/src/uia.rs`, `crates/computer-use/src/element.rs`

1. `CoCreateInstance::<CUIAutomation>() -> IUIAutomation`（在 COMThread 内）
2. `list_windows()` — `EnumDesktopWindows` + `ElementFromHandle` + 属性提取
3. `get_app_state(app)` — `FindAll(TreeScope_Children)` + 递归序列化（1200 节点 + 64 深度）
4. SAFEARRAY 解包 — `SafeArrayAccessData` → `slice::from_raw_parts` → `Vec`
5. `click_element(index)` — InvokePattern → ScrollItemPattern → 坐标点击 fallback
6. `type_text(text)` — 逐 rune `SendInput(KEYBDINPUT KEYEVENTF_UNICODE)`
7. `press_key(key)` — vk map + down/up `SendInput`

**⚠ 风险**：`windows` crate SAFEARRAY 绑定可能不完整，需手写 `SafeArrayAccessData` FFI

**验证**：集成测试 — 在当前桌面调用 `list_windows()` 返回非空

### Task 6: 截图

**文件**：`crates/computer-use/src/screenshot.rs`

1. GDI BitBlt 截图流程：`GetDC` → `CreateCompatibleDC` → `CreateCompatibleBitmap` → `SelectObject` → `BitBlt` → `GetDIBits` → BGRA→RGBA
2. JPEG 编码：`image` crate `JpegEncoder::new(quality=60).encode()`
3. RAII 句柄：`DcGuard`/`BitmapGuard`/`SelectObjectGuard`
4. 降采样：超过 1280px 时 `image::imageops::resize` nearest-neighbor

**验证**：集成测试 — `capture()` 返回有效 JPEG bytes

### Task 7: 输入注入

**文件**：`crates/computer-use/src/input.rs`

1. `click(x, y)` — `SetCursorPos` + `SendInput(MOUSEINPUT)` + 35ms 间隔
2. `type_text(text)` — 逐 rune `SendInput(KEYBDINPUT KEYEVENTF_UNICODE)`
3. `press_key(key)` — vk map + down/up `SendInput`

**验证**：单元测试 — vk map 覆盖率；手动测试 — click/type_text 在当前桌面生效

## Phase 3: Pipe IPC

### Task 3: Named Pipe

**文件**：`crates/desktop/src/pipe.rs`（agent 端 server）, `crates/desktop/src/pipe_bridge.rs`（daemon 端 client + tokio 桥接）, `crates/desktop/src/protocol.rs`（JSON line 协议）

1. Agent 端：`CreateNamedPipeW` + SDDL `D:P(A;;GA;;;SY)(A;;GA;;;BA)` + `ConnectNamedPipe`
2. Daemon 端：`CreateFileW` 轮询连接（100ms × 30）+ 请求多路复用（递增 id）
3. JSON line 协议：`PipeRequest{id, method, params}` / `PipeResponse{id, result, error}` / `ScreencastFrame{method:"screencast.frame", jpeg}`
4. Daemon 端 tokio 桥接：`PipeBridge` — `spawn_blocking` 同步 pipe I/O，`broadcast::Sender` 帧扇出

**验证**：集成测试 — agent pipe server + daemon pipe client 连接，发送 screenshot 验证响应

## Phase 4: Agent 入口

### Agent main.rs

**文件**：`crates/desktop/src/main.rs`

1. 命令行参数：`--pipe-name <name> --desktop-width <w> --desktop-height <h>`
2. 初始化 `COMThread`
3. 启动 pipe server（`CreateNamedPipeW` + `ConnectNamedPipe`）
4. 事件循环：`read_line → parse JSON → match method → 分发 → write response`
5. `Mutex<pipe_handle>` 保护并发写入（主线程 + ScreencastPump）

**验证**：手动启动 `orca-agent.exe --pipe-name test` → 另一终端 pipe client 发 screenshot 命令

## Phase 5: Desktop 会话管理

### Task 2: DesktopManager

**文件**：`crates/desktop/src/session.rs`, `crates/desktop/src/manager.rs`, `crates/desktop/src/wts.rs`, `crates/desktop/src/user.rs`

1. `DesktopSession` 结构体
2. `DesktopManager::create(project)` — 生成 ID + `NetUserAdd` + `NetLocalGroupAddMembers`
3. wfreerdp 启动 — `Command::spawn`
4. WTS 会话发现 — `WTSEnumerateSessionsW` 轮询 diff
5. Agent 注入 — `WTSQueryUserToken` + `CreateEnvironmentBlock` + `CreateProcessAsUserW`
6. `DesktopManager::kill(id)` — `WTSLogoffSession` + `NetUserDel`
7. `DesktopManager::list()`

**⚠ 风险**：`CreateProcessAsUserW` 需 SE_TCB_NAME，需手动 `AdjustTokenPrivileges`

**验证**：手动测试 — `DesktopManager::create("test")` → RDP 会话 active → agent pipe 连接

## Phase 6: Screencast 帧泵

### Task 8: ScreencastManager

**文件**：`crates/desktop/src/screencast.rs`

1. `ScreencastManager` — per-session 截图泵（agent 侧 100ms/帧）
2. `tokio::sync::broadcast` 扇出 — `PipeBridge.screencast_tx: broadcast::Sender<Vec<u8>>`
3. 帧推送检测：`method === "screencast.frame"` → `broadcast::send`

**验证**：集成测试 — 启动 screencast → broadcast receiver 收到帧

## Phase 7: Daemon 集成

### Task 10: RPC Handler

**文件**：`crates/daemon/src/desktop_handler.rs`, `crates/daemon/src/computer_handler.rs`

1. `DesktopHandler` — `desktop.create`/`desktop.list`/`desktop.kill`
2. `ComputerHandler` — 所有方法需 `session_id` 参数，通过 `PipeBridge.send_request()` 转发
3. `DaemonState` 扩展 — 新增 `desktop_manager: RwLock<DesktopManager>`

### Task 11: CLI 命令

**文件**：修改 `crates/daemon/src/cli.rs` + `main.rs`

1. `DesktopCmd`：`Create { project, json }` / `List { json }` / `Kill { session_id, json }`
2. `ComputerCmd`：`ListApps` / `GetAppState` / `Click` / `TypeText` / `PressKey` / `Screenshot`
3. 替换 placeholder 分支

**验证**：`go-orca desktop --help` / `go-orca computer --help` 输出正确

## Phase 8: GUI 桌面标签

### Task 9: DesktopTab

**文件**：`crates/gui/src/desktop_tab.rs`, 修改 `orca_gui_app.rs`

1. `DesktopTabRenderer` — 持有 `broadcast::Receiver<Vec<u8>>`, Panel 引用, desktop_size
2. Timer（100ms）驱动 `on_paint` 帧刷新
3. 帧渲染：`try_recv` 取最新帧 → `image::load_from_memory` → `Bitmap::from_rgba` → `dc.draw_bitmap`
4. 鼠标转发：`on_left_down` → `map_click` 缩放 → `PipeBridge.send_request("click", ...)`
5. 键盘转发：`on_char` → `PipeBridge.send_request("type-text", ...)`
6. 菜单集成：`ID_NEW_DESKTOP` → 弹窗输入 project → `desktop.create` RPC → 创建标签

**验证**：手动 — GUI 菜单 "New Desktop Tab" → 看到远程桌面画面 → 鼠标点击响应

## Phase 9: E2E 验证

### Task 12: 端到端验证

1. E2E-1: `orca desktop create` → RDP 会话 active → agent pipe 连接
2. E2E-2: `orca computer list-apps` → 返回桌面内进程
3. E2E-3: `orca computer get-app-state --app calc` → UIA 元素树 + 截图
4. E2E-4: `orca computer click --element-index N` → 计算器按钮被点击
5. E2E-5: GUI 桌面标签 → 实时画面 → 鼠标/键盘交互
6. E2E-6: `orca desktop kill` → 会话终止 + 用户清理
