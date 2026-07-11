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
