## Context

Go 版 `internal/desktop/` 已完成 89%（62/70 任务），提供完整参考实现。Rust 版使用 `windows` crate 的 typed COM vtable 绑定替代 Go 的 `go-ole` IDispatch late binding——每个 `oleutil.CallMethod(obj, "MethodName", args)` 变为 `obj.MethodName(args)?`，类型安全且无需 VARIANT 拆箱。关键约束：IUIAutomation 要求 STA 线程（COINIT_APARTMENTTHREADED），需要专用 COM 线程 + channel 分发。

## Goals / Non-Goals

**Goals:**
- Windows RDP 会话管理（create/start/stop/kill + 用户账户 + wfreerdp 启动 + agent 注入）
- IUIAutomation COM 引擎（元素树遍历 + Pattern 调用 + 元素缓存）
- GDI BitBlt 截图 → JPEG base64
- SendInput 输入注入（click/type/scroll/drag/hotkey）
- Named pipe IPC（daemon ↔ agent）
- Blocked apps + 密码字段 redaction
- `computer.*` + `desktop.*` RPC handler
- `computer is/get` 断言命令

**Non-Goals:**
- Linux AT-SPI / macOS AX API（🔜 Phase 2+）
- VNC 协议客户端（RDP 会话内直接用 Win32 截图/输入）
- 连续视频流（MVP 用周期截图）
- 剪贴板跨桌面同步
- CreateDesktop 回退方案

## Decisions

### D1: COM 绑定 — windows crate typed vtable

**选择:** 使用 `windows` crate 的 typed COM 接口（`IUIAutomation`、`IUIAutomationElement`、`IUIAutomationInvokePattern` 等）。

**理由:** 替代 Go 的 `go-ole` IDispatch late binding。typed vtable 调用类型安全，无需 VARIANT 拆箱。`ComObject<IUIAutomationElement>` 的 `Clone`/`Drop` 自动管理 AddRef/Release，替代手动 refcount。

### D2: COM 线程模型 — 专用 STA 线程 + channel

**选择:** 启动专用 `std::thread` + `CoInitializeEx(COINIT_APARTMENTTHREADED)`，通过 channel 序列化所有 UIA 调用。

**理由:** IUIAutomation 要求 STA。Rust 线程已是 OS 线程（无需 Go 的 `runtime.LockOSThread`）。async pipe server（tokio）与 sync COM 调用通过 channel 桥接。

### D3: RDP 会话管理 — wfreerdp + 本地用户账户

**选择:** 用 `wfreerdp.exe` 子进程 + 预创建本地用户账户（`NetUserAdd`）。

**理由:** 与 Go 版一致。wfreerdp 命令行驱动，适合程序化控制。每会话独立用户确保完全隔离。daemon 需 SYSTEM 权限（SE_TCB_NAME）用于 `WTSQueryUserToken` + `CreateProcessAsUserW`。

### D4: Agent 注入 — WTS API

**选择:** `WTSEnumerateSessionsW` 发现新会话 → `WTSQueryUserToken` 获取令牌 → `CreateProcessAsUserW` 在会话内启动 agent。

**理由:** 与 Go 版一致。agent 监听 named pipe `\\.\pipe\orca-desktop-<id>`，接收 JSON 指令。

### D5: 截图 — GDI BitBlt

**选择:** `GetDC(NULL)` → `CreateCompatibleDC` → `BitBlt(SRCCOPY)` → `GetDIBits` → BGRA → JPEG。

**理由:** per-session 虚拟屏幕，`GetDC(NULL)` 返回该会话桌面画面。RAII Drop wrapper 管理 GDI 句柄，消除 "reselect before delete" 风险。

### D6: 输入注入 — SendInput

**选择:** `SendInput` + `SetCursorPos` + `mouse_event`（MOUSEEVENTF_WHEEL）。

**理由:** per-session 输入队列，`SendInput` 只注入到本会话（RDP 隔离的关键）。`INPUT_0` tagged union 替代 Go 的 padding hack。

### D7: 安全防护 — blocked apps + redaction

**选择:** BlockedAppsFilter（HashSet<String>，大小写不敏感）+ `UIA_IsPasswordPropertyId` 检测 + 值返回 `[redacted]`。

**理由:** 移植 Go 版 `safety.go` 逻辑。阻止自动化密码管理器（1Password/Bitwarden/Dashlane/LastPass/NordPass/ProtonPass）。

## Risks / Trade-offs

### [风险] COM late→early binding 翻译量大（~30 调用点 + 30 pattern 探测）
→ 缓解: typed 绑定更安全，windows crate 有官方 IUIAutomation 示例；预算 8-12 天

### [风险] daemon 需 SYSTEM 权限
→ 缓解: 文档标注；`desktop check` 诊断命令检测权限；Phase 1 文档说明首次设置

### [风险] RDP 需 Windows Server 或 RDPWrap
→ 缓解: 文档明确要求；RDPWrap 标注非官方风险

### [权衡] 周期截图 vs 连续视频流
→ MVP 用周期截图（简单、低带宽）；Phase 2 可升级 RDP 虚拟通道
