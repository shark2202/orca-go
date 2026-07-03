---
change: virtual-desktop-computer-use
design-doc: docs/superpowers/specs/2026-07-03-virtual-desktop-computer-use-design.md
base-ref: 485ded43f4c3ab01124a8aefdb388a8463e47720
---

# Virtual Desktop Computer Use — 实施计划

本计划以 Design Doc（权威 HOW）为唯一技术依据。tasks.md 仅作任务边界参考，二者冲突时一律以 Design Doc 为准。

## 调和说明（tasks.md → Design Doc）

| tasks.md 旧说法 | Design Doc 定论 | 处理 |
|------|------|------|
| CreateDesktop API（OpenDesktop/SwitchDesktop/SetThreadDesktop） | 放弃 CreateDesktop，仅用 RDP | 不实现任何 CreateDesktop 相关 Win32 调用 |
| PNG 编码 + 900KB/1280px 下采样 | JPEG quality 60，max 1920×1080 | 截屏统一 JPEG q60 |
| mstsc 子进程 | wfreerdp.exe | RDP 启动走 wfreerdp |
| 单进程模型 | 双进程（Daemon 控制面 + Agent 数据面） | 新增 `internal/desktop/agent/` 全套组件 + named pipe 协议 |
| browser tab compression | 非目标 | 删除该任务 |
| paste / perform-secondary-action | Design Doc RPC 表未列 | 仅保留 `paste-text`、`perform-secondary-action` 为 CLI/RPC 命令（与 tasks.md 一致），但 Phase 1 不实现 paste 的剪贴板保存/恢复复杂逻辑 |

## 通用约定

- **构建标签**：所有调用 Win32/COM 的实现文件加 `//go:build windows`；对应 `_other.go`（`//go:build !windows`）返回 `ErrPlatformNotSupported`，保证全平台 `go build` 通过。
- **接口抽象**：Win32/COM 依赖一律抽象为 Go interface（见 T3），业务逻辑依赖 interface，单元测试注入 mock。
- **错误链**：`fmt.Errorf("%w", err)` 包装，RPC 层经 `rpcErr` 转 JSON。
- **目录**：Daemon 侧 `internal/desktop/`；Agent 侧 `internal/desktop/agent/`；共享协议 `internal/desktop/protocol.go`。
- **行数约束**：遵守 AGENTS.md —— 不写 `max-lines` disable；超长文件拆分。
- **测试**：纯 Go 逻辑全平台单元测试；Win32 适配层 `//go:build windows` + `-tags=integration`；全流程 `-tags=e2e`，无 CI 手动跑。

---

## 阶段 1：项目基础设施

### T1 — go.mod 依赖与目录骨架

**描述**：添加 Design Doc §10 列出的依赖，建立 `internal/desktop/` 与 `internal/desktop/agent/` 目录，并放占位文件让 `go build ./...` 全平台通过。

**涉及文件**：
- `go.mod`、`go.sum`（新增 `github.com/go-ole/go-ole`；`golang.org/x/sys` 已是 indirect 需提为 direct）
- `internal/desktop/doc.go`（包注释，说明 Phase 1 仅 Windows）
- `internal/desktop/agent/doc.go`

**依赖任务**：无

**验收标准**：
- `go mod tidy` 通过，`go build ./...` 在 Windows 与非 Windows 均成功。
- `go-ole` 出现在 `go.mod` require 块。
- 两个 `doc.go` 仅含 `// Package desktop ...` 注释。

---

### T2 — 共享 named pipe 协议定义

**描述**：实现 Design Doc §2.3 的 `PipeRequest`/`PipeResponse`/`PipeError`，以及所有 method 的 params/result 结构体。这是 Daemon 与 Agent 共享的契约，必须最先稳定。

**涉及文件**：
- `internal/desktop/protocol.go`（全平台，纯类型 + 序列化 helper）

**依赖任务**：T1

**验收标准**：
- 定义 `PipeRequest`、`PipeResponse`、`PipeError`（字段与 Design Doc 完全一致）。
- 定义全部 method 的 params/result 结构：`ScreenshotParams`、`ClickParams`、`TypeTextParams`、`PressKeyParams`、`HotkeyParams`、`ScrollParams`、`DragParams`、`SetValueParams`、`ListWindowsResult`、`WindowInfo`、`GetAppStateResult`、`ElementInfo`、`HeartbeatParams/Result`。
- 提供 `Encode(req PipeRequest) ([]byte, error)` / `Decode(line []byte) (PipeRequest, error)` 行分隔序列化 helper（追加 `\n`）。
- `ListWindowsResult.ElementInfo` 含 `RuntimeID string`、`Name`、`Class`、`Type`、`Rect [4]int`、`PID int`、`Patterns []string`、`Value string`（敏感时为 `"[REDACTED]"`）。

---

### T3 — Win32 适配层接口抽象

**描述**：按 Design Doc §9.3，定义跨平台 interface，让业务逻辑可注入 mock。分 Agent 侧与 Daemon 侧两组接口。

**涉及文件**：
- `internal/desktop/win32.go`（全平台，interface 定义 + `ErrPlatformNotSupported`）
- `internal/desktop/win32_other.go`（`//go:build !windows`，返回 stub 的工厂函数）
- `internal/desktop/agent/win32_agent.go`（全平台，Agent 侧 interface：`UIAEngine`、`ScreenCapturer`、`InputInjector`、`ProcessLister`）

**依赖任务**：T2

**验收标准**：
- `desktop` 包定义：
  - `type WTSSessionAPI interface { EnumerateSessions() ([]WTSSession, error); QueryUserToken(sessionID uint32) (syscall.Token, error); LogoffSession(sessionID uint32) error }`
  - `type AccountAPI interface { CreateUser(username, password string) error; DeleteUser(username string) error; AddToUsersGroup(username string) error }`
  - `type ProcessInjector interface { InjectAsUser(token syscall.Token, exePath, cmdline string) (*os.Process, error) }`
  - `type RDPLauncher interface { Launch(user, password string, w, h int, workDir string) (*os.Process, error) }`
  - `var ErrPlatformNotSupported = errors.New("virtual desktop requires Windows")`
- `agent` 包定义：
  - `type UIAEngine interface { ListWindows() ([]desktop.WindowInfo, error); GetAppState(runtimeID string) ([]desktop.ElementInfo, error); ClickElement(runtimeID string) error; SetValue(runtimeID, value string) error; ElementFromPath(path string) (string, error) }`
  - `type ScreenCapturer interface { Screenshot() ([]byte, error) }`
  - `type InputInjector interface { Click(x, y int) error; TypeText(text string) error; PressKey(code int) error; Hotkey(keys []int) error; Scroll(x, y, dx, dy int) error; Drag(x1, y1, x2, y2 int) error }`
  - `type ProcessLister interface { ListApps() ([]AppInfo, error) }`
- `win32_other.go` 提供 `NewWTSSessionAPI()` 等工厂均返回 `ErrPlatformNotSupported`。

---

## 阶段 2：Agent 侧核心（跨平台逻辑）

### T4 — COM 线程抽象

**描述**：实现 Design Doc §4.1 的 `COMThread`。跨平台部分定义 `COMThread` struct 与 `Run(fn)` 接口；实际 `CoInitializeEx` 在 T7（windows）实现，本任务只做线程调度骨架。

**涉及文件**：
- `internal/desktop/agent/com_thread.go`（全平台：`COMThread` struct + `calls` channel + `Run`/`Stop`）
- `internal/desktop/agent/com_thread_other.go`（`//go:build !windows`：`newCOMThread` 返回 stub，`Run` 直接同步执行 fn 便于测试）

**依赖任务**：T3

**验收标准**：
- `COMThread.Run(fn func()) error` 将 fn 投递到专用 goroutine 的 channel 并阻塞等待结果。
- `COMThread.Stop()` 关闭 channel，释放 goroutine。
- 非 Windows 构建下 `newCOMThread()` 返回一个直接同步执行 fn 的实现（不调用 COM），使单元测试可在任意平台跑。

---

### T5 — Agent named pipe server

**描述**：实现 Design Doc §2.3 的 named pipe server 端。Agent 监听 `\\.\pipe\orca-desktop-<id>`，行分隔 JSON，分发请求到 handler 表。

**涉及文件**：
- `internal/desktop/agent/pipe_server.go`（全平台协议层 + handler 注册；windows 下创建真 pipe，非 windows 用 net.Pipe 抽象便于测试）
- `internal/desktop/agent/pipe_server_windows.go`（`//go:build windows`：`createNamedPipe(path)` 用 `windows.CreateNamedPipe` + DACL，仅 SYSTEM+session user 可访问）

**依赖任务**：T2

**验收标准**：
- `type PipeServer struct`，`Listen(pipePath string) error`、`Accept() (Conn, error)`、`Serve(ctx)`。
- `Register(method string, h Handler)` 注册 handler；`dispatch(req PipeRequest) PipeResponse` 路由。
- 心跳 handler（`method: "heartbeat"`）固定返回 `{"ok":true}`。
- 非 Windows 下 `Listen` 使用 `net.Pipe`（路径忽略），保证协议层单测全平台跑。
- windows 下 pipe DACL 设置：SYSTEM 与当前 session user 具备 `GENERIC_READ|WRITE`。

---

### T6 — Agent 主循环与请求分发

**描述**：实现 Design Doc §3.1 step 5–6 的 agent 启动流程：解析 `--pipe <id>`、创建 pipe server、初始化 COM 线程、注册所有 method handler、启动心跳 watchdog、进入 Serve 循环。

**涉及文件**：
- `internal/desktop/agent/agent.go`（全平台：`Agent` struct、`New(pipeID string, deps Deps) *Agent`、`Run(ctx) error`）
- `internal/desktop/agent/handlers.go`（全平台：各 method handler，依赖注入的 `UIAEngine`/`ScreenCapturer`/`InputInjector`/`ProcessLister` 接口）

**依赖任务**：T4, T5, T3

**验收标准**：
- `Deps` struct 持有四个 interface + `COMThread` + `BlockedAppsFilter`（黑名单逻辑放本文件，纯 Go）。
- 注册全部 method：`screenshot`、`click`、`type-text`、`press-key`、`hotkey`、`scroll`、`drag`、`set-value`、`list-windows`、`get-app-state`、`list-apps`、`heartbeat`。
- 心跳 watchdog：15s 无 daemon 心跳则 `Run` 返回（agent 退出）。
- `type-text` handler 先校验 `HasKeyboardFocus`，无焦点返回 `PipeError{Code:"no_focus"}`（焦点校验抽象为 `UIAEngine.AssertFocus(runtimeID)`）。
- `list-windows`/`click`/`type-text` 经 `BlockedAppsFilter` 过滤，命中返回 `PipeError{Code:"app_blocked"}`。
- 全平台单元测试用 mock interface 跑通 dispatch 与 watchdog。

---

## 阶段 3：Agent 侧 Win32 实现

### T7 — COM UIA 封装

**描述**：实现 Design Doc §4.2 的 UIA 元素树遍历与模式调用，通过 go-ole 调 `IUIAutomation`。

**涉及文件**：
- `internal/desktop/agent/uia_windows.go`（`//go:build windows`：`uiaReal` 实现 `UIAEngine`）
- `internal/desktop/agent/com_thread_windows.go`（`//go:build windows`：`newCOMThread` 真实实现，`LockOSThread` + `CoInitializeEx(STA)` + 缓存 `IUIAutomation`）

**依赖任务**：T4, T3

**验收标准**：
- COM 线程内：`runtime.LockOSThread()` → `ole.CoInitializeEx(0, ole.COINIT_APARTMENTTHREADED)` → 创建 `IUIAutomation`（CLSID_CUIAutomation + IID_IUIAutomation）。
- `ListWindows()`：`EnumDesktopWindows` 枚举顶层窗口 → `ElementFromHandle` → 取 Name/ClassName/ProcessId/BoundingRectangle。
- `GetAppState(runtimeID)`：`ElementFromRuntimeId` → `FindFirst(TreeScope_Children)` 取直接子元素（1 层），每元素返回 runtime_id/name/type/rect/patterns。
- `ClickElement`：优先 `InvokePattern.Invoke()`；不支持则 `ScrollItemPattern.ScrollIntoView()` + 取 rect 中心坐标回调 `InputInjector.Click`。
- `SetValue`：`ValuePattern.SetValue`，只读返回错误。
- 安全过滤：`PasswordBox` 类型或 `Edit`+`IsPassword=true` → value=`"[REDACTED]"`。
- `AssertFocus(runtimeID)`：读 `HasKeyboardFocus` 属性。

---

### T8 — 截屏（CopyFromScreen → JPEG）

**描述**：实现 Design Doc §5.1，参数镜像 `browser/manager.go` 的 StartScreencast。

**涉及文件**：
- `internal/desktop/agent/screenshot_windows.go`（`//go:build windows`：`screenshotReal` 实现 `ScreenCapturer`）

**依赖任务**：T3

**验收标准**：
- `GetDC(0)` → `CreateCompatibleDC` → `CreateCompatibleBitmap` → `BitBlt` → `GetDIBits` 拿到像素。
- 编码为 JPEG **quality 60**（`image/jpeg` + `&jpeg.Options{Quality:60}`）。
- 超过 1920×1080 时按比例缩放（用 `golang.org/x/image/draw` 或纯 Go 缩放，避免新依赖则手写 nearest）。
- 非 Windows 由 T3 的 `win32_other.go` 提供 stub。

---

### T9 — 输入注入（SendInput）

**描述**：实现 Design Doc §5.2 全部输入方法。

**涉及文件**：
- `internal/desktop/agent/input_windows.go`（`//go:build windows`：`inputReal` 实现 `InputInjector`）

**依赖任务**：T3

**验收标准**：
- `Click(x,y)`：`SetForegroundWindow` → `SetCursorPos` → `SendInput`（`MOUSEEVENTF_LEFTDOWN` + 35ms + `LEFTUP`）。
- `TypeText`：逐字符 `SendInput` `KEYBDINPUT`（Unicode 用 `KEYEVENTF_UNICODE`）。
- `PressKey(code)`：`KeyDown` + `KeyUp`。
- `Hotkey(keys)`：正序 `KeyDown` → 反序 `KeyUp`。
- `Scroll(x,y,dx,dy)`：`SetCursorPos` + `MOUSEEVENTF_WHEEL`（delta=120*dy）。
- `Drag(x1,y1,x2,y2)`：12 步插值移动。
- 所有输入前 `SetForegroundWindow` 目标窗口（由 UIA 上层传入 hwnd 或坐标命中窗口）。

---

### T10 — 进程与窗口枚举

**描述**：实现 `list-apps` 的底层：`CreateToolhelp32Snapshot` + `EnumDesktopWindows` 聚合出进程列表。

**涉及文件**：
- `internal/desktop/agent/process_windows.go`（`//go:build windows`：`processReal` 实现 `ProcessLister`）

**依赖任务**：T3

**验收标准**：
- `ListApps()` 返回 `[]AppInfo{PID, Name, MainWindowTitle, MainHwnd}`。
- 用 `CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS)` 遍历进程，`EnumDesktopWindows` 关联顶层窗口。
- 与 T7 的 `ListWindows` 共享窗口枚举 helper（提取到 `internal/desktop/agent/winutil_windows.go`，避免重复）。

---

## 阶段 4：Daemon 侧核心

### T11 — Session 状态机

**描述**：实现 Design Doc §2.1 的 `Session` struct 与状态机（creating→active→degraded→terminated），纯 Go 逻辑。

**涉及文件**：
- `internal/desktop/session.go`（全平台：`Session` struct + 状态转移 + 字段访问）

**依赖任务**：T2

**验收标准**：
- 字段：`ID`、`Project`、`User`、`Password`、`Status`、`CreatedAt`、`rdpProcess`、`agentProcess`、`pipeConn`、`onFrame`、`mu`、`ctx`/`cancel`。
- 状态枚举：`StatusCreating`/`StatusActive`/`StatusDegraded`/`StatusTerminated`。
- `Snapshot() SessionSnapshot` 返回可序列化快照（不含 password）。
- 状态转移方法：`markActive()`、`markDegraded()`、`markTerminated()`，非法转移返回错误。

---

### T12 — desktop.Manager（控制面）

**描述**：实现 Design Doc §2.1 的 `Manager`，镜像 `browser/manager.go` 模式：`sync.Map` 按 session ID 管理，`dataDir = paths.Home()/desktop`。

**涉及文件**：
- `internal/desktop/manager.go`（全平台：`Manager` struct + `Create`/`List`/`Kill`/`Get` + 依赖注入的 Win32 工厂）
- `internal/desktop/manager_other.go`（`//go:build !windows`：`Create` 直接返回 `ErrPlatformNotSupported`）

**依赖任务**：T11, T3

**验收标准**：
- `NewManager(deps Deps) *Manager`，`Deps` 持有 `WTSSessionAPI`/`AccountAPI`/`ProcessInjector`/`RDPLauncher`/`PipeClientFactory`。
- `Create(project, password string) (string, error)`：生成 UUID → 创建用户 → 启动 wfreerdp → 等待 WTS session → 注入 agent → 等 pipe 连接（10s 超时）→ `markActive`。任一步失败回滚已创建资源。
- `List(project string) []SessionSnapshot`、`Kill(id string) error`（Design Doc §3.3 七步）、`Get(id string) (*Session, error)`。
- 崩溃恢复（§3.4）：`Recover()` 扫描 WTS + PID 文件，非 Windows 空实现。
- 心跳 goroutine：每 5s 发 heartbeat，15s 无响应 `markDegraded` 并重试注入（最多 3 次）。

---

### T13 — Daemon named pipe 客户端

**描述**：实现 Design Doc §2.3 的客户端侧：连接 agent 的 pipe，行分隔 JSON 请求/响应，带请求超时。

**涉及文件**：
- `internal/desktop/pipe_client.go`（全平台协议层：`PipeClient` struct + `Call(method, params) (PipeResponse, error)` + 请求/响应匹配 + 超时）
- `internal/desktop/pipe_client_windows.go`（`//go:build windows`：`dialPipe(path)` 用 `windows.CreateFile` 连接）

**依赖任务**：T2

**验收标准**：
- `PipeClient.Call(ctx, req PipeRequest) (PipeResponse, error)`：生成请求 ID、写行、读行、解析、匹配 ID。
- 读写分离 goroutine，支持并发请求（ID 匹配）。
- `Dial(pipePath string, timeout) (*PipeClient, error)`：windows 下 `CreateFile` + 超时轮询（pipe 可能尚未创建）。
- 非 windows 用 `net.Pipe` 测试。
- 全平台单测：mock conn，验证 ID 匹配与超时。

---

## 阶段 5：Daemon 侧 Win32 实现

### T14 — wfreerdp 子进程启动

**描述**：实现 Design Doc §3.1 step 2 的 wfreerdp 启动。

**涉及文件**：
- `internal/desktop/rdp_windows.go`（`//go:build windows`：`rdpReal` 实现 `RDPLauncher`）
- `internal/desktop/rdp_other.go`（stub）

**依赖任务**：T3

**验收标准**：
- 命令：`wfreerdp.exe /cert-ignore /u:<user> /p:<pass> /v:localhost /w:1920 /h:1080`。
- 工作目录：`<dataDir>/<session-id>/`，stdout/stderr 重定向到 `wfreerdp.log`。
- 写 `<dataDir>/<id>/wfreerdp.pid` 供崩溃恢复（§3.4）。
- `Launch` 返回 `*os.Process`，由 Session 持有并监控退出。

---

### T15 — 本地用户账户管理

**描述**：实现 Design Doc §3.1 step 1 的 `NetUserAdd`/`NetUserDel`。

**涉及文件**：
- `internal/desktop/account_windows.go`（`//go:build windows`：`accountReal` 实现 `AccountAPI`，用 `netapi32.dll` NetUserAdd/NetUserDel/NetLocalGroupAddMembers）
- `internal/desktop/account_other.go`（stub）

**依赖任务**：T3

**验收标准**：
- 用户名 `orca-desktop-<short-uuid>`，随机 16 字符密码（crypto/rand）。
- `CreateUser`：`NetUserAdd` 创建 → `NetLocalGroupAddMembers` 加入 `Users` 组。
- `DeleteUser`：`NetUserDel`（忽略 `NERR_UserNotFound`）。
- 错误码翻译为可读消息（权限/冲突）。

---

### T16 — WTS 进程注入

**描述**：实现 Design Doc §3.1 step 4 的 `WTSQueryUserToken` + `CreateProcessAsUserW`。

**涉及文件**：
- `internal/desktop/inject_windows.go`（`//go:build windows`：`injectReal` 实现 `ProcessInjector` + `wtsReal` 实现 `WTSSessionAPI`）
- `internal/desktop/inject_other.go`（stub）

**依赖任务**：T3

**验收标准**：
- `EnumerateSessions()`：`WTSEnumerateSessionsW` 返回 `[]WTSSession{ID, State}`。
- `QueryUserToken(sessionID)`：`WTSQueryUserToken` → `syscall.Token`。失败时检查 `SE_TCB_NAME` 特权并返回明确提示。
- `InjectAsUser(token, exe, cmdline)`：`CreateProcessAsUserW`（`CREATE_UNICODE_ENVIRONMENT` + `CREATE_NO_WINDOW`），exe = 自身二进制路径，cmdline = `desktop-agent --pipe <id>`。
- `LogoffSession`：`WTSLogoffSession`。

---

## 阶段 6：RPC Handlers

### T17 — desktop.* + computer.* RPC 注册

**描述**：实现 Design Doc §6.1 的全部 RPC handler，镜像 `server.go` 的 `rpcSrv.Handle` 模式。

**涉及文件**：
- `internal/desktop/rpc_handlers.go`（全平台：`RegisterRPC(rpcSrv *rpc.Server, mgr *Manager)`，param struct + handler 闭包）

**依赖任务**：T12, T13

**验收标准**：
- 注册 `desktop.create`/`desktop.list`/`desktop.kill`/`desktop.screenshot`。
- 注册 `computer.list-apps`/`list-windows`/`get-app-state`/`click`/`type-text`/`press-key`/`hotkey`/`scroll`/`drag`/`set-value`/`screenshot`。
- 每个 handler：reparam → 调 `mgr.Get(id).PipeClient.Call(method, params)` → 透传结果。
- `desktop.screenshot`/`computer.screenshot`：base64 编码 JPEG 返回 `{data}`。
- param struct 与 Design Doc §6.1 表一致。
- 保留 `paste-text`/`perform-secondary-action` 两个 method 占位（Phase 1 返回 `PipeError{Code:"not_implemented"}`），与 CLI 命令列表对齐。

---

## 阶段 7：WebSocket Screencast

### T18 — desktop.screencast.* 转发

**描述**：实现 Design Doc §6.2，复用 `server.go` 的 `handleWS` 模式新增 5 个 action。

**涉及文件**：
- `internal/desktop/ws_screencast.go`（全平台：`ScreencastManager` per-session 帧泵 + WS action handler）

**依赖任务**：T12, T13, T17

**验收标准**：
- `desktop.screencast.start {session_id}`：启动 goroutine，每 100ms 经 `PipeClient.Call("screenshot")` 取帧 → 推 `onFrame` 回调 → WS 发 `{type:"desktop_screencast", session, data:base64}`。
- `desktop.screencast.stop`：取消 goroutine context。
- `desktop.screencast.click/type/key`：转发对应 pipe method。
- WS 断开时清理该 client 的所有 screencast goroutine。
- 帧泵并发安全：同一 session 单一帧泵，多 client 共享。

---

## 阶段 8：CLI 命令

### T19 — desktop / computer / desktop-agent 子命令

**描述**：实现 Design Doc §6.3 的 CLI，镜像 `main.go` 的 `browserCmd()` 模式。

**涉及文件**：
- `main.go`（新增 `desktopCmd()`、`computerCmd()`、隐藏 `desktopAgentCmd()`，注册到 root）
- `main_desktop.go`（可选拆分：若 main.go 接近行数上限则把 desktop/computer 命令移此，遵守 AGENTS.md 不用 max-lines disable）

**依赖任务**：T17

**验收标准**：
- `desktopCmd`：`create --project --password?`、`list --project?`、`kill <id>`，调 `rpc.Call("desktop.*")`。
- `computerCmd`：`list-apps`/`list-windows`/`get-app-state`/`click`/`type-text`/`press-key`/`hotkey`/`scroll`/`drag`/`set-value`/`screenshot`/`paste-text`/`perform-secondary-action`，全部带 `--session <id>`。
- 标志：`--element-id`、`--x/--y`、`--text`、`--key`、`--keys`、`--direction`、`--from-x/--from-y/--to-x/--to-y`、`--json`、`--no-screenshot`、`--path`（路径导航语法 `窗口名>面板>按钮`）。
- `desktopAgentCmd`：`Hidden:true`，`--pipe <id>` 标志，调 `agent.New(pipeID, realDeps).Run(ctx)`。非 Windows 退出码 1 + `ErrPlatformNotSupported`。
- `go build ./...` 全平台通过（desktop-agent 真实 deps 仅 windows 构造）。

---

## 阶段 9：Server 集成

### T20 — Server 接入 desktop.Manager

**描述**：将 `desktop.Manager` 接入 `server.Server`，注册 RPC + WS action。

**涉及文件**：
- `internal/server/server.go`（`Server` struct 加 `deskMgr *desktop.Manager`；`New()` 构造；`registerHandlers()` 调 `desktop.RegisterRPC` + `desktop.RegisterWS`）

**依赖任务**：T17, T18

**验收标准**：
- `New()` 在 Windows 下用真实 Win32 工厂构造 `desktop.Manager`，非 Windows 用 stub（仍可构造，调用时返回 `ErrPlatformNotSupported`）。
- `handleWS` 增加 `desktop.screencast.*` action 分发。
- daemon 启动时调 `deskMgr.Recover()`（非 Windows 空操作）。
- 现有 terminal/browser/project 功能不受影响（回归）。

---

## 阶段 10：Web UI

### T21 — Web UI Desktop Tab

**描述**：Design Doc §6.2 暗示 Web UI 消费 screencast；镜像 browser tab 的 Canvas 渲染。

**涉及文件**：
- `internal/server/web/app.js`（新增 `createDesktopTab(sessionId)` + `drawDesktopFrame(base64)` + Canvas 事件 → WS `desktop.screencast.click/type/key`）
- `internal/server/web/index.html`（tab bar 增加 Desktop 入口 + session 选择下拉，从 `desktop.list` 填充）

**依赖任务**：T18, T20

**验收标准**：
- 浏览器选 Desktop tab → 调 `desktop.list` 填下拉 → 选 session → 发 `desktop.screencast.start` → Canvas 渲染 JPEG 帧。
- Canvas 鼠标点击/键盘事件转发 `desktop.screencast.click/type/key`。
- 切换 tab 或关闭连接触发 `desktop.screencast.stop`。
- 复用 browser tab 的 `drawFrame` 解码逻辑（JPEG 一致）。

---

## 阶段 11：测试

### T22 — 全平台单元测试

**描述**：Design Doc §9.1 ~70% 单元测试，全平台 `go test`。

**涉及文件**：
- `internal/desktop/protocol_test.go`（序列化/反序列化、行分隔、ID 匹配）
- `internal/desktop/manager_test.go`（Manager 状态机 + Create 回滚 + Kill 七步 + 心跳 watchdog，全用 mock 工厂）
- `internal/desktop/pipe_client_test.go`（net.Pipe mock，超时/并发/ID 错配）
- `internal/desktop/agent/agent_test.go`（dispatch 路由、blocked apps 过滤、no_focus 错误、心跳 watchdog，mock 全部 interface）
- `internal/desktop/agent/pipe_server_test.go`（net.Pipe mock，handler 注册、heartbeat）
- `internal/desktop/agent/com_thread_test.go`（非 windows stub 同步执行验证）
- `internal/desktop/rpc_handlers_test.go`（reparam + 透传，mock Manager）
- `main_desktop_test.go`（CLI 参数解析，cobra Execute dry-run，不连真实 RPC）

**依赖任务**：T6, T12, T13, T17, T19

**验收标准**：
- `go test ./internal/desktop/... ./internal/desktop/agent/...` 全平台通过（非 Windows 也跑）。
- 覆盖：协议序列化、Create 失败回滚（用户已建则删）、Kill 顺序、心跳超时降级、blocked apps、no_focus、ID 匹配、CLI 标志。
- 不依赖任何 Win32 调用。

---

### T23 — Windows 集成测试

**描述**：Design Doc §9.1 ~20%，`//go:build windows` + `-tags=integration`，本地 Windows 手动跑。

**涉及文件**：
- `internal/desktop/agent/screenshot_windows_integration_test.go`
- `internal/desktop/agent/input_windows_integration_test.go`
- `internal/desktop/agent/uia_windows_integration_test.go`（Notepad/Calculator）
- `internal/desktop/account_windows_integration_test.go`（NetUserAdd/Del 真实调用，测试账户清理）
- `internal/desktop/inject_windows_integration_test.go`（WTS 枚举 + QueryUserToken，需 SYSTEM）

**依赖任务**：T7, T8, T9, T10, T15, T16

**验收标准**：
- `go test -tags=integration ./internal/desktop/...`（Windows，管理员/SYSTEM）。
- screenshot：返回合法 JPEG（`jpeg.Decode` 成功，非空）。
- input：打开 Notepad，TypeText 后读窗口标题验证。
- uia：对 calc.exe `GetAppState` 返回非空元素列表，含 InvokePattern 按钮。
- account：创建 `orca-desktop-test-*` 用户后删除，`NetUserEnum` 验证不存在。
- 文件头注释说明需 Windows + 管理员 + 手动跑。

---

### T24 — E2E 全流程测试

**描述**：Design Doc §9.1 ~10%，`-tags=e2e`，Windows + RDP + admin。

**涉及文件**：
- `internal/desktop/e2e_lifecycle_test.go`（`//go:build windows && e2e`：create→list→screenshot→click→type→kill 全流程）
- `internal/desktop/e2e_computer_use_test.go`（list-apps/list-windows/get-app-state/click/type 在 Notepad 上验证）
- `internal/desktop/e2e_screencast_test.go`（WS screencast ~10fps 帧流 + click 后帧变化 + stop 停流）

**依赖任务**：T20, T21

**验收标准**：
- `go test -tags=e2e ./internal/desktop/...`（Windows + admin + RDP 服务可用）。
- virtual-desktop-lifecycle：create 返回 ID 且 WTS 枚举到活跃 session；list 显示；kill 后 session 终止 + 账户删除 + agent 清理。
- desktop-computer-use：list-apps/list-windows/get-app-state 返回正确数据；click/type 在 Notepad 生效；screenshot 合法 JPEG。
- desktop-screencast：start 后 ~10fps；帧为合法 JPEG；click 后下一帧变化；stop 停流。
- daemon 重启后清理孤儿 session/进程。
- 文件头注释说明前置条件（Windows admin + RDP + wfreerdp.exe 在 PATH）。

---

## 执行顺序与依赖图

```
T1 → T2 → T3 ─┬─→ T4 → T6 ──┐
              ├─→ T5 ────────┤
              ├─→ T7,T8,T9,T10 (agent win32, 需 T3+T4)
              ├─→ T11 → T12 → T13 (daemon core)
              ├─→ T14,T15,T16 (daemon win32, 需 T3)
              └─→ T17 → T18 → T20 → T21
                              ↑
                             T19 (CLI, 需 T17)

T22 ← T6,T12,T13,T17,T19
T23 ← T7-T10,T15,T16
T24 ← T20,T21
```

**建议提交批次**（每批可独立 PR）：
1. 批次 A（基础设施）：T1, T2, T3
2. 批次 B（Agent 核心）：T4, T5, T6
3. 批次 C（Agent Win32）：T7, T8, T9, T10
4. 批次 D（Daemon 核心）：T11, T12, T13
5. 批次 E（Daemon Win32）：T14, T15, T16
6. 批次 F（对外接口）：T17, T18, T19
7. 批次 G（集成）：T20, T21
8. 批次 H（测试）：T22, T23, T24

---

## 测试策略汇总

| 测试类型 | 构建标签 | 运行环境 | 命令 | 覆盖任务 |
|------|------|------|------|------|
| 单元 | 无 | 全平台 | `go test ./internal/desktop/... ./internal/desktop/agent/...` | T22 |
| 集成 | `windows` + `integration` | Windows 本地 | `go test -tags=integration ./internal/desktop/...` | T23 |
| E2E | `windows` + `e2e` | Windows + RDP + admin | `go test -tags=e2e ./internal/desktop/...` | T24 |

**全平台编译验证**：每个任务完成后必须 `go build ./...` 在非 Windows 也通过（CI 可跑 Linux 验证编译）。

---

## 风险与备注

- **go-ole STA 线程**：go-ole 在 goroutine 中调 COM 需 `LockOSThread` + STA 初始化，T7 必须严格按 Design Doc §4.1 实现，否则 UIA 调用崩溃。
- **SYSTEM 权限**：T16 的 `WTSQueryUserToken` 需 `SE_TCB_NAME`，daemon 必须以服务方式运行 SYSTEM；本地调试需 `psexec -s`。
- **wfreerdp.exe 分发**：Design Doc §10 说预编译二进制随 release 分发，本计划不包含打包脚本（属 release 工程），T14 假设 PATH 可用。
- **行数上限**：`main.go` 当前 455 行，加 desktop/computer 命令易超限，T19 默认拆到 `main_desktop.go`，遵守 AGENTS.md。
- **非 Windows 回退**：所有 Win32 文件配 `_other.go` stub，确保 Linux/macOS 下 `go build ./...` 与单元测试通过，daemon 启动不崩（调用时返回 `ErrPlatformNotSupported`）。
