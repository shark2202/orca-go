---
comet_change: virtual-desktop-computer-use
role: technical-design
canonical_spec: openspec
---

# Virtual Desktop Computer Use — 技术设计文档

## 1. 架构总览

### 1.1 双进程模型

同一 Go 二进制 (`go-orca`) 通过不同子命令实现双进程架构：

| 进程 | 子命令 | 运行环境 | 权限 | 职责 |
|------|--------|---------|------|------|
| Daemon | `go-orca serve` | 宿主机 | SYSTEM | 控制面：session 生命周期、用户账户、wfreerdp 子进程、agent 注入、named pipe 客户端、RPC+WS 对外接口 |
| Agent | `go-orca desktop-agent --pipe <id>` | RDP session 内 | Session User | 数据面：COM UI Automation、CopyFromScreen、SendInput、named pipe server |

Daemon 作为控制面管理系统级资源（用户账户、RDP 进程、WTS sessions）。Agent 作为数据面在 RDP session 的交互式桌面内执行 GUI 自动化操作。两进程通过 Windows named pipe (`\\.\pipe\orca-desktop-<session-id>`) 通信，JSON 行分隔协议。

### 1.2 数据流

```
CLI/Web UI → RPC/WS → Daemon (desktop.Manager) → named pipe → Agent (RDP session)
                                                              ↓
                                                    COM UIA / CopyFromScreen / SendInput
                                                              ↓
                                                    named pipe response → Daemon → CLI/Web UI
```

WebSocket screencast 流：
```
Web UI → WS (desktop.screencast.start) → Daemon → pipe (周期 screenshot 请求, 100ms/帧)
    ← Agent (JPEG base64) ← Daemon ← WS (desktop_screencast frame) ← Web UI Canvas
```

### 1.3 关键约束

- Daemon 必须以 SYSTEM 权限运行（`SE_TCB_NAME` 特权用于 `WTSQueryUserToken`）
- Agent 继承 RDP session 的桌面 context，CopyFromScreen/SendInput/COM 在交互式桌面生效
- Zero CGO：通过 go-ole（纯 Go COM 绑定）+ golang.org/x/sys/windows 实现 Win32 API 调用
- Phase 1 仅支持 Windows；Linux/macOS 延后至 Phase 2+

## 2. 组件结构

### 2.1 Daemon 侧 (`internal/desktop/`)

```
internal/desktop/
├── manager.go          # desktop.Manager — session 生命周期管理
├── session.go          # Session 结构体 — 单个 RDP session 状态
├── rdp.go              # wfreerdp 子进程启动/监控
├── account.go          # 本地用户账户管理 (NetUserAdd/NetUserDel)
├── inject.go           # WTS API 进程注入 (WTSQueryUserToken + CreateProcessAsUser)
├── pipe_client.go      # named pipe 客户端 — 连接到 session 内 agent
├── rpc_handlers.go     # RPC method 注册 (desktop.create/list/kill...)
└── ws_screencast.go    # WebSocket screencast 转发
```

`desktop.Manager` 镜像 `internal/browser/manager.go` 的模式：
- `Manager` struct 持有 `sync.Map` 按 session ID 管理 `Session` 实例
- `dataDir` 位于 `paths.Home()/desktop`
- 由 `server.Server` 在 `New()` 中创建，注册到 RPC handler 和 WebSocket

`Session` struct 持有：
- `id` (UUID)、`project`、`user` (本地账户名)、`password`
- `rdpProcess` (*os.Process)、`agentProcess` (*os.Process)
- `pipeConn` (named pipe 连接)
- `onFrame func(string)` (screencast 回调)
- `mu sync.Mutex`、`ctx`/`cancel`

### 2.2 Agent 侧 (`internal/desktop/agent/`)

```
internal/desktop/agent/
├── agent.go            # agent 主循环 — named pipe server
├── pipe_server.go      # named pipe server 端
├── com_thread.go       # STA 专用线程 + COM 初始化
├── uia.go              # IUIAutomation 封装 (元素树/属性/模式)
├── screenshot.go       # CopyFromScreen → JPEG
├── input.go            # SendInput 封装 (鼠标/键盘)
├── process.go          # EnumDesktopWindows + CreateToolhelp32Snapshot
└── protocol.go         # named pipe JSON 协议定义 (共享)
```

### 2.3 协议定义 (`protocol.go`，Daemon + Agent 共享)

```go
type PipeRequest struct {
    ID     string          `json:"id"`     // UUID 请求 ID
    Method string          `json:"method"` // "screenshot"|"click"|"type"|"uia.tree"...
    Params json.RawMessage `json:"params"`
}

type PipeResponse struct {
    ID     string          `json:"id"`
    Error  *PipeError      `json:"error,omitempty"`
    Result json.RawMessage `json:"result,omitempty"`
}

type PipeError struct {
    Code    string `json:"code"`
    Message string `json:"message"`
}
```

Pipe 路径: `\\.\pipe\orca-desktop-<session-id>`，JSON 行分隔协议（每条消息一行 `\n`）。Daemon 为客户端，Agent 为服务端。

## 3. Agent 生命周期

### 3.1 创建流程

1. `desktop create` → Manager 创建本地用户账户
   - `NetUserAdd` 创建用户（随机 16 字符密码），加入 Users 组
   - 用户名格式: `orca-desktop-<short-uuid>`
2. Manager 启动 wfreerdp 子进程
   - 命令: `wfreerdp.exe /cert-ignore /u:<user> /p:<pass> /v:localhost /w:1920 /h:1080`
   - 工作目录: `paths.Home()/desktop/<session-id>/`
   - 日志输出到文件
3. wfreerdp 连接成功后，RDP session 活跃（等待 WTS 枚举到新 session）
4. Manager 用 WTS API 注入 agent 进程
   - `WTSEnumerateSessions` 找到新 session ID
   - `WTSQueryUserToken(sessionID)` 获取 session 用户 token
   - `CreateProcessAsUserW(token, "go-orca desktop-agent --pipe <session-id>")` 启动 agent
5. Agent 在 session 内启动
   - 创建 named pipe server (`\\.\pipe\orca-desktop-<id>`)
   - 初始化 COM 线程（STA + LockOSThread）
   - 等待 daemon 连接
6. Daemon 连接 pipe，发送 heartbeat（每 5s）

### 3.2 心跳与崩溃检测

- Daemon 每 5s 通过 pipe 发送 heartbeat 请求
- Agent 响应 heartbeat；若 15s（3 次间隔）无响应，daemon 判定 agent 死亡
- Agent 侧：若 15s 无 daemon 心跳，agent 退出（daemon 已死）
- Daemon 检测 agent 退出后：标记 session 为 degraded，尝试重新注入（最多 3 次）；3 次失败后 kill session

### 3.3 终止流程

`desktop kill <session-id>`:
1. Manager 关闭 named pipe 连接
2. 终止 agent 进程（`TerminateProcess`）
3. 终止 wfreerdp 子进程（`TerminateProcess` + 等待退出）
4. 注销 RDP session（`WTSDisconnectSession` 或 `WTSLogoffSession`）
5. 删除本地用户账户（`NetUserDel`）
6. 清理 session 数据目录
7. 从 `sync.Map` 移除 Session

### 3.4 崩溃恢复

Daemon 重启时：
1. 扫描活跃 WTS sessions
2. 对每个 session，尝试连接已有 named pipe
3. 连接成功 → 恢复 session 管理
4. 连接失败 → 重新注入 agent
5. 孤儿 wfreerdp 进程通过 PID 文件（`<dataDir>/<id>/wfreerdp.pid`）追踪清理

## 4. COM/UIA 访问模式

### 4.1 COM 线程模型（STA + 专用线程）

Agent 启动时创建一个专用 goroutine：
```go
type COMThread struct {
    calls chan func()      // 任务队列
    done  chan struct{}    // 关闭信号
}
func (t *COMThread) Run(fn func()) { ... } // 阻塞执行 fn 在 COM 线程
```

COM 线程内：
1. `runtime.LockOSThread()` — 锁定 goroutine 到固定 OS 线程
2. `ole.CoInitializeEx(0, ole.COINIT_APARTMENTTHREADED)` — 初始化 STA
3. 创建 `IUIAutomation` 实例并缓存
4. 循环读取 `calls` channel，执行任务

所有 UIA 调用通过 `COMThread.Run()` 序列化到该线程。UIA 调用本身是毫秒级，序列化开销可忽略。

### 4.2 元素树遍历（懒加载 + 路径导航）

- `list-windows`：`EnumDesktopWindows` 枚举顶层窗口，返回 `[{runtime_id, name, class, rect, pid}]`
- `get-app-state <window-id>`：`IUIAutomation.ElementFromRuntimeId` → `FindFirst` 获取直接子元素（1 层），每个元素返回 `{runtime_id, name, type, rect, patterns[]}`
- `click <element-id>`：`ElementFromRuntimeId` → `InvokePattern.Invoke()` 或 `ScrollItemPattern.ScrollIntoView()` + 点击坐标
- `type-text <element_id?>`：若有 element_id，先 `ValuePattern.SetValue`；然后 `SendInput` 注入键盘
- 路径导航（CLI 层）：`--path "窗口名>面板>按钮"` 语法 → Agent 侧逐层 `FindFirst(TreeScope_Descendants, condition)` 匹配

### 4.3 安全过滤

- Blocked apps 黑名单（`<dataDir>/blocked-apps.json`）：Agent 在 `list-windows` 时过滤，`click/type` 拒绝操作
- Sensitive element redaction：`get-app-state` 对 `PasswordBox` 类型和 `Edit` with `IsPassword=true` 的元素标记 `value: "[REDACTED]"`
- 键盘焦点断言：`type-text` 前验证目标元素 `HasKeyboardFocus`，否则返回 `PipeError{Code: "no_focus"}`

## 5. 截屏与输入注入

### 5.1 截屏 (`screenshot.go`)

```go
func Screenshot() ([]byte, error) {
    // 获取交互式桌面的 DC
    hdc := GetDC(0)
    defer ReleaseDC(0, hdc)
    // CopyFromScreen 到内存 DC + BITMAPINFO
    // 编码为 JPEG (quality 60, max 1920x1080)
    return jpegBytes, nil
}
```

参数镜像 `internal/browser/manager.go` 的 `StartScreencast`：JPEG quality 60，max 1920×1080。

### 5.2 输入注入 (`input.go`)

- `Click(x, y)`：`SetCursorPos` + `SendInput` (mouse_down + mouse_up)
- `TypeText(text)`：`SendInput` 逐字符 `KeyDown` + `KeyUp`（处理 Unicode）
- `PressKey(keyCode)`：`SendInput` `KeyDown` + `KeyUp`
- `Hotkey(keys[])`：批量 `KeyDown` → 反序 `KeyUp`
- `Scroll(x, y, dx, dy)`：`SetCursorPos` + `SendInput` (mouse_wheel)
- `Drag(x1, y1, x2, y2)`：`SetCursorPos`(x1,y1) → `mouse_down` → 逐步移动到 (x2,y2) → `mouse_up`

所有输入前调用 `SetForegroundWindow` 确保目标窗口在前台。

## 6. RPC / WebSocket / CLI 接口

### 6.1 RPC Handlers

注册模式镜像 `internal/server/server.go` 的 `rpcSrv.Handle`：

**desktop.* 命令组**:
| Method | Params | Result |
|--------|--------|--------|
| `desktop.create` | `{project, password?}` | `{session_id}` |
| `desktop.list` | `{project?}` | `[{session_id, project, user, status, created_at}]` |
| `desktop.kill` | `{session_id}` | `{ok}` |
| `desktop.screenshot` | `{session_id}` | `{data: base64_jpeg}` |

**computer.* 命令组**:
| Method | Params | Result |
|--------|--------|--------|
| `computer.list-apps` | `{session_id}` | `[{pid, name, ...}]` |
| `computer.list-windows` | `{session_id}` | `[{runtime_id, name, class, rect, pid}]` |
| `computer.get-app-state` | `{session_id, window_id}` | `[{runtime_id, name, type, rect, patterns}]` |
| `computer.click` | `{session_id, element_id\|{x,y}}` | `{ok}` |
| `computer.type-text` | `{session_id, element_id?, text}` | `{ok}` |
| `computer.press-key` | `{session_id, key_code}` | `{ok}` |
| `computer.hotkey` | `{session_id, keys[]}` | `{ok}` |
| `computer.scroll` | `{session_id, x, y, dx, dy}` | `{ok}` |
| `computer.drag` | `{session_id, x1,y1,x2,y2}` | `{ok}` |
| `computer.set-value` | `{session_id, element_id, value}` | `{ok}` |
| `computer.screenshot` | `{session_id}` | `{data: base64_jpeg}` |

### 6.2 WebSocket Screencast

复用 `server.go` 的 `handleWS` 模式。新增 actions：
- `desktop.screencast.start` → `{session_id}`：Daemon 启动周期性 screenshot 请求（100ms/帧），通过 pipe 向 agent 请求截屏，结果转发给 WS 客户端
- `desktop.screencast.stop` → `{session_id}`：停止周期请求
- `desktop.screencast.click` → `{session_id, x, y}`：转发点击到 agent，下一帧反映变化
- `desktop.screencast.type` → `{session_id, text}`：转发键盘输入
- `desktop.screencast.key` → `{session_id, key_code}`：转发按键

帧格式：`{type: "desktop_screencast", session: "<id>", data: "<base64>"}`

### 6.3 CLI 命令

镜像 `main.go` 的 `browserCmd()` 模式：
```go
root.AddCommand(..., desktopCmd(), computerCmd())
desktopCmd()  → AddCommand(createCmd, listCmd, killCmd)
computerCmd() → AddCommand(listAppsCmd, listWindowsCmd, getAppStateCmd, clickCmd, ...)
```

每个子命令用 `rpc.Call(method, params)` → `rpcErr(resp, err)`。

`desktopCmd` 新增隐藏子命令 `desktop-agent`（`Hidden: true`），供 WTS 注入调用：`go-orca desktop-agent --pipe <session-id>`。

## 7. 错误处理

| 场景 | 处理 |
|------|------|
| Named pipe 断开 | Manager 标记 session degraded，尝试重新注入 agent；3 次失败后 kill session |
| wfreerdp 崩溃 | Manager 检测进程退出，清理账户 + pipe，标记 session terminated |
| COM 调用失败 | Agent 返回 `PipeError{Code, Message}`，Daemon 透传给 CLI/RPC |
| Agent 启动超时 (10s) | Manager 取消注入，kill RDP session，返回错误 |
| WTSQueryUserToken 失败 | 检查 SYSTEM 权限，返回明确错误提示 |
| NetUserAdd 失败 | 检查权限/用户名冲突，返回错误，不创建 session |

所有错误用 `fmt.Errorf("%w", err)` 包装，保持错误链。RPC 层错误通过 `rpcErr` 转为 JSON 输出。

## 8. 安全

对应 OpenSpec `design.md` D10：

- **Blocked apps 黑名单**：`<dataDir>/blocked-apps.json` 配置文件，Agent 在 `list-windows` 时按进程名/窗口类名过滤，`click/type` 操作拒绝
- **Sensitive element redaction**：`get-app-state` 对 `PasswordBox` 和 `Edit with IsPassword=true` 的元素，value 字段返回 `[REDACTED]`
- **键盘焦点断言**：`type-text` 前验证目标元素 `HasKeyboardFocus` 属性，无焦点则返回 `PipeError{Code: "no_focus"}`
- **Named pipe 安全描述符**：创建 pipe 时设置 DACL，仅 SYSTEM + session user 可访问

## 9. 测试策略

### 9.1 测试金字塔

| 层级 | 占比 | 命令 | 运行环境 | 内容 |
|------|------|------|---------|------|
| 单元测试 | ~70% | `go test` | 全平台 | SessionManager 状态机、pipe 协议序列化、UIA 元素树处理（mock）、JPEG 编码、CLI 参数解析 |
| 集成测试 | ~20% | `go test -tags=integration` | Windows 本地 | COM UIA 对真实 Notepad/Calculator、CopyFromScreen、SendInput、WTS API、NetUserAdd/Del |
| E2E | ~10% | `go test -tags=e2e` | Windows + RDP + admin | create→agent→screenshot→click→type→verify→kill 全流程 |

### 9.2 验收标准

**virtual-desktop-lifecycle**:
- `create` 返回 session ID 且 WTS 枚举到活跃 RDP session
- `list` 显示该 session
- `kill` 后 session 终止 + 账户删除 + agent 清理
- Daemon 重启后清理孤儿 session/进程

**desktop-computer-use**:
- `list-apps`/`list-windows`/`get-app-state` 返回正确数据
- `click`/`type` 在目标应用（Notepad）生效
- `screenshot` 返回合法 JPEG（可解码，非空）

**desktop-screencast**:
- WS `screencast.start` 后 ~10fps 帧流
- 帧为合法 JPEG
- `screencast.click` 后下一帧反映点击位置变化
- `screencast.stop` 后停流

### 9.3 架构分层原则

为支持纯 Go 单元测试，Win32 API 调用必须通过接口抽象：
```go
type Win32API interface {
    Screenshot() ([]byte, error)
    Click(x, y int) error
    TypeText(text string) error
    // ...
}
```
业务逻辑依赖 `Win32API` 接口，测试时注入 mock；真实实现（`win32Real`）在 `//go:build windows` 下编译。

## 10. 依赖

| 依赖 | 用途 | CGO |
|------|------|-----|
| `github.com/go-ole/go-ole` | COM 绑定 (IUIAutomation) | 否 |
| `golang.org/x/sys/windows` | Win32 API (WTS, SendInput, CopyFromScreen, NetUser*) | 否 |
| `wfreerdp.exe` | RDP 客户端（子进程，非 Go 依赖） | N/A |

wfreerdp.exe 预编译二进制随 release 分发（FreeRDP = Apache 2.0 许可），用户零安装。Release 包增加 ~10MB。

## 11. 非目标 (Phase 1)

- Linux/macOS 桌面支持（Phase 2+）
- VNC 协议支持
- CreateDesktop 方案（备选，DWM 限制多）
- 多显示器支持
- 音频转发
- 剪贴板同步
