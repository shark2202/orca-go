## Context

go-orca 是单 Go 二进制,集成 daemon(RPC unix socket + HTTP + WebSocket)+ 嵌入式 Web UI + 可选 CEF 窗口。当前有两种 tab 类型:terminal(xterm.js)和 browser(CDP screencast Canvas)。需要新增第三种 tab:desktop。

原版 orca 通过外部 runtime 子进程(PowerShell/Python/Swift)实现 GUI 自动化,每条命令读 JSON operation → 执行 → 输出 JSON 响应。go-orca 改为 Go 原生实现,在 daemon 进程内直接调用 Win32 API,避免子进程开销和外部依赖。

Windows RDP 会话是核心隔离原语:同一台物理机上,用不同用户账户 RDP 连 `localhost`,每个连接创建独立的 winsta0 + DWM + Shell + 输入队列,全部跑在同一 OS 内核上,无需虚拟机。

## Goals / Non-Goals

**Goals:**
- Go 原生实现 Windows GUI 自动化(UI Automation 元素树 + Win32 截图 + 输入注入),零 CGO
- Windows RDP 会话作为虚拟桌面隔离原语,100% 原生等效(DWM/Shell/输入全隔离)
- CLI + Web UI 双通道控制:`computer` 命令集 + WebSocket 实时帧流
- 命令接口与原版 orca `orca computer` 对齐,降低学习成本
- 复用 go-orca 现有架构:镜像 `browser.Manager` 模式,复用 Web UI Canvas + WS 模式

**Non-Goals:**
- Linux Xvfb / macOS VM 支持(Phase 2+)
- CreateDesktop 回退方案(Phase 2 备选)
- VNC 协议客户端(不需要,RDP 会话内直接用 Win32 截图/输入)
- 连续视频流(MVP 用周期截图,JPEG quality 旋钮控制)
- 剪贴板跨桌面同步、多显示器、音频

## Decisions

### D1: RDP 会话管理 — wfreerdp 子进程 + 本地用户账户

**选择:** 用 `wfreerdp`(FreeRDP 的 Windows 构建)作为 RDP 客户端子进程,配合预创建的本地用户账户。

**理由:**
- `mstsc`(Windows 自带 RDP 客户端)有 GUI 限制,难以自动化控制;`wfreerdp` 是命令行工具,适合程序化驱动
- 每个会话用独立的本地用户账户,确保完全隔离的 session
- `wfreerdp` 支持 `/rfx` 远程 FX 编码、`/codec` 参数,便于截取帧流

**备选:**
- `mstsc` + 自动化:GUI 驱动困难,放弃
- Windows RDP API(WTS API):需要 CGO 或更底层 COM,违背零 CGO 目标
- 直接用 Go RDP 客户端库:成熟度不足,放弃

**流程:**
```
1. 预创建用户: net user orca_desk_N <password> /add
2. 启动会话: wfreerdp /v:localhost /u:orca_desk_N /p:<password> /cert-ignore /dynamic-resolution
3. 会话内自动启动 go-orca agent(通过 RunOnce 或计划任务)
4. agent 监听 IPC(named pipe),接收 computer-use 命令
```

### D2: Go 原生 UI Automation — go-ole COM

**选择:** 用 `github.com/go-ole/go-ole` 调用 `IUIAutomation` COM 接口。

**理由:**
- `go-ole` 是纯 Go 的 COM 绑定,零 CGO
- `IUIAutomation` 是 Windows 官方无障碍 API,功能等同 PowerShell `UIAutomationClient` 程序集
- 元素树遍历、属性查询、Pattern 调用全部通过 COM 接口完成

**实现映射(对照 runtime.ps1):**
| runtime.ps1 函数 | Go 实现路径 |
|---|---|
| `AutomationElement.FromHandle` | `IUIAutomation.ElementFromHandle` |
| `FindAll(TreeScope, Condition)` | `IUIAutomationElement.FindAll` |
| `GetCurrentPattern(Pattern)` | `IUIAutomationElement.GetCurrentPattern` |
| `Current.BoundingRectangle` | `IUIAutomationElement.CurrentBoundingRectangle` |
| `Current.ControlType` | `IUIAutomationElement.CurrentControlType` |

### D3: 截图 — CopyFromScreen per session

**选择:** 在 RDP 会话内,用 `Graphics.CopyFromScreen` 截取该会话的虚拟屏幕。

**理由:**
- 每个 RDP 会话有独立的虚拟屏幕,`CopyFromScreen` 返回的是该会话的桌面画面
- 与 runtime.ps1 的 `Get-OrcaScreenshot` 实现一致
- 截图 → PNG → base64,通过 IPC 传回 daemon

**备选:**
- `BitBlt` + `GetDC(NULL)`:底层 API,功能等同但代码更复杂
- `PrintWindow`:仅逐窗口,不适合整桌面截图

### D4: 输入注入 — SendInput per session

**选择:** 在 RDP 会话内,用 `SendInput`/`SetCursorPos`/`mouse_event` 注入输入。

**理由:**
- 每个 RDP 会话有独立的输入队列,`SendInput` 注入到该会话的输入流
- 与 runtime.ps1 的 `Send-OrcaMouseClick`/`Send-OrcaKey` 实现一致
- 真实输入管线,100% 原生等效

**关键区别 vs CreateDesktop:** CreateDesktop 后台桌面的 `SendInput` 会注入到活动桌面,但 RDP 会话的 `SendInput` 只注入到本会话 —— 这正是选择 RDP 的原因。

### D5: 进程/窗口发现 — per-session 枚举

**选择:** 用 `EnumDesktopWindows` + `CreateToolhelp32Snapshot` 按会话过滤进程。

**理由:**
- 默认 `Get-Process` 返回所有会话的进程,RDP 会话内需要只返回本会话的
- `EnumDesktopWindows` 按 desktop 句柄枚举窗口,天然隔离
- `CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS)` 可按 `SessionId` 过滤

### D6: IPC 通道 — Windows Named Pipe

**选择:** daemon 与会话内 agent 之间用 Windows named pipe(`\\.\pipe\orca-desktop-<id>`)通信,JSON 协议。

**理由:**
- Named pipe 是 Windows 原生 IPC,跨会话可用
- JSON 协议与 runtime.ps1 的 operation 格式一致,便于移植逻辑
- 一请求一响应模型,简单可靠

**备选:**
- TCP socket:需要端口管理,不如 named pipe 干净
- 共享内存:复杂度高,无必要

### D7: WebSocket screencast — 周期截图推流

**选择:** daemon 周期性(100ms/帧)向会话内 agent 请求截图,JPEG 编码后推送到 WebSocket。

**理由:**
- 与现有 browser screencast 模式一致(见 `server.go` `StartScreencast`)
- JPEG quality 旋钮(默认 60)控制带宽
- 100ms/帧 = 10fps,足够 GUI 自动化观察

**数据流:**
```
Web UI Canvas ← WebSocket ← daemon ← named pipe ← agent(CopyFromScreen)
Web UI 点击/键盘 → WebSocket → daemon → named pipe → agent(SendInput)
```

### D8: Web UI desktop tab — 复用 Canvas 模式

**选择:** 在 app.js 新增 tab 类型 `'desktop'`,复用 browser tab 的 `drawFrame` Canvas 渲染逻辑,改发 `desktop.screencast.*` action。

**理由:**
- Canvas 渲染 + 点击/键盘 WS handler 已存在(browser tab),只需 action 前缀从 `screencast.*` 改为 `desktop.screencast.*`
- 最小改动,最大复用

### D9: 零 CGO 保证

**选择:** 全部通过 `go-ole`(COM)+ `golang.org/x/sys/windows`(Win32 syscall)实现。

**理由:**
- `go-ole` 是纯 Go COM 绑定,无 CGO
- `golang.org/x/sys/windows` 提供 syscall 封装,无 CGO
- `go build` 原生编译,跨平台(Windows 专用代码用 `//go:build windows`)

### D10: 安全防护 — 复用 runtime.ps1 安全逻辑

**选择:** 移植 runtime.ps1 的安全防护:blocked apps 列表、敏感元素检测、密码字段 redaction。

**实现:**
- `BlockedAppFragments`:1password/bitwarden/dashlane/lastpass/nordpass/protonpass
- `Test-OrcaSensitiveElement`:检测 password/passcode/secret/OTP 字段,值返回 `[redacted]`
- `Assert-OrcaKeyboardFocus`:键盘输入前检查窗口焦点,提供 `--restore-window` 重试

## Risks / Trade-offs

### [风险] RDP 需要Windows Server 或 RDPWrap
→ 缓解:文档明确要求;RDPWrap 作为非官方方案标注风险;Phase 2 提供 CreateDesktop 回退

### [风险] RDP 会话内 agent 启动复杂
→ 缓解:用 RunOnce 注册表 + 计划任务确保 agent 随会话启动;提供 `desktop check` 诊断命令

### [风险] UI Automation COM 调用跨会话边界
→ 缓解:agent 跑在会话内,COM 调用是进程内行为,不跨会话;daemon 通过 IPC 指挥 agent

### [风险] 截图带宽(100ms/帧 × PNG base64)
→ 缓解:JPEG quality 旋钮;可选 `--no-screenshot` 纯树模式;截图像素上限 900KB(对齐 runtime.ps1)

### [风险] wfreerdp 外部依赖
→ 缓解:可嵌入二进制或要求用户安装;文档说明;`desktop check` 检测依赖

### [权衡] 周期截图 vs 连续视频流
→ MVP 用周期截图(简单、低带宽);Phase 2 可升级为 RDP 虚拟通道连续流

### [风险] 本地用户账户管理需要管理员权限
→ 缓解:`desktop create` 检测权限,提示以管理员运行;文档说明首次设置步骤
