## Why

go-orca 当前支持终端多标签和浏览器多标签,但缺少桌面 GUI 自动化能力。用户需要在隔离的虚拟桌面中运行原生 GUI 应用并自动化测试,确保被测应用与宿主桌面完全隔离(窗口/输入不泄漏),同时保持 100% 原生桌面等效性。Windows RDP 会话是唯一同时满足"隔离 + 原生等效 + 并行"的方案:每个会话有独立的 winsta0、DWM、Shell 和输入队列。

## What Changes

- 新增 `desktop` CLI 命令组:create / list / kill,管理 Windows RDP 虚拟桌面会话生命周期
- 新增 `computer` CLI 命令组:参考原版 orca `orca computer` 命令集,包含 list-apps、list-windows、get-app-state、click、type-text、press-key、hotkey、scroll、drag、set-value、perform-secondary-action、paste-text、screenshot
- Go 原生实现 UI Automation 元素树遍历(`go-ole` COM)、Win32 截图(`CopyFromScreen`)、输入注入(`SendInput`/`SetCursorPos`/`mouse_event`),不依赖外部 runtime 文件
- 新增 WebSocket `desktop.screencast.*` action:实时帧流 + 点击/键盘注入,供 Web UI 桌面 tab 使用
- Web UI 新增第三种 tab 类型 `desktop`:Canvas 渲染帧流 + 点击/键盘交互,复用 browser tab 的 `drawFrame` 模式
- 新增 `internal/desktop/` 包:manager.go(生命周期)、runtime_windows.go(UI Automation + Win32)、vnc无关(直接用 Go 截图/输入)

## Capabilities

### New Capabilities

- `virtual-desktop-lifecycle`: RDP 会话的创建、列表、销毁管理。每个桌面实例绑定一个 project,会话内运行被测应用,会话间完全隔离。
- `desktop-computer-use`: Go 原生 GUI 自动化操作。应用/窗口发现、UI Automation 元素树、截图、坐标/元素点击、文本输入、按键、快捷键、滚动、拖拽、设值、辅助动作、粘贴。参考原版 orca `orca computer` 命令集。
- `desktop-screencast`: WebSocket 实时帧流 + Web UI 桌面 tab。周期性截图推流到 Canvas,接受点击/键盘 WebSocket 消息转发到输入注入。

### Modified Capabilities

(无 — 全部为新能力,不修改现有 terminal/browser spec)

## Impact

- **新增代码**:
  - `internal/desktop/manager.go` — 桌面实例管理(镜像 `browser.Manager` 模式)
  - `internal/desktop/launch_windows.go` — RDP 会话启动(`mstsc`/`wfreerdp` 子进程 + 用户账户管理)
  - `internal/desktop/computer_use_windows.go` — UI Automation COM + Win32 API Go 实现
  - `main.go` — 新增 `desktop` + `computer` 命令组
  - `internal/server/server.go` — 新增 RPC handler + WebSocket action
  - `internal/server/web/app.js` — 新增 desktop tab 类型
  - `internal/server/web/index.html` — desktop tab UI 元素
- **新增依赖**:
  - `github.com/go-ole/go-ole` — COM 调用(纯 Go,零 CGO)
  - `golang.org/x/sys/windows` — Win32 API syscall
- **构建约束**: Windows 专用代码用 `//go:build windows`,非 Windows 平台编译跳过(Phase 2 补 Linux/macOS)
- **运行时要求**: Windows Server(多并发 RDP)或 Windows 10/11 Pro + RDPWrap(非官方)
- **零 CGO 保证**: 全部通过 `go-ole` + `syscall` 实现,`go build` 无 CGO 依赖
