## Context

go-orca 需要原生 GUI——不能用 TUI（需要同时渲染终端字符网格 + CEF 浏览器 + JPEG 帧流），不能用 Electron（体积大、内存高）。wxdragon（wxWidgets Rust 绑定）提供原生控件 + DeviceContext 自绘 + 窗口句柄暴露（供 CEF SetAsChild 嵌入）。CEF 通过 tauri-apps/cef-rs 的 build.rs 自动下载二进制，生产级稳定。

## Goals / Non-Goals

**Goals:**
- wxdragon 主窗口：wxFrame + wxNotebook（标签栏）+ wxTreeCtrl（项目树）+ wxStatusBar
- 终端标签：实现 TerminalRenderer trait，DeviceContext 绘制字符网格
- 浏览器标签：CEF SetAsChild 子嵌入，标签切换 = browser 可见性切换
- 桌面标签：JPEG 帧流 → wxPanel 绘制
- 侧边栏：项目树，点击切换项目
- `orca gui` 入口：启动 daemon + 创建主窗口

**Non-Goals:**
- PTY 管理 / ANSI 解析（C2 terminal-native）
- CDP 浏览器自动化（C3 browser-chromiumoxide）
- computer-use 无障碍 API（C5）
- 配色方案编辑器（基础配置即可）
- 多窗口支持（单窗口多标签）

## Decisions

### D1: GUI 框架 — wxdragon

**选择:** 使用 wxdragon（wxWidgets Rust 绑定）。

**理由:** MIT/Apache-2.0 双授权，无 Qt 的商业授权风险。wxWidgets 原生控件（不自绘 UI），跨平台（GTK3/Cocoa/Windows）。`window::Window` 暴露原生句柄（HWND/NSView/gdk_window）供 CEF SetAsChild 嵌入。`dc::DeviceContext` 支持自绘终端字符网格。

### D2: CEF 嵌入 — SetAsChild

**选择:** 使用 tauri-apps/cef-rs，通过 `SetAsChild(hwnd)` 将 CEF 浏览器作为子控件嵌入 wxdragon 窗口。

**理由:** CEF 官方支持 `SetAsChild` 模式，浏览器作为子窗口嵌入而非独立窗口。tauri-apps/cef-rs 的 build.rs 自动下载 CEF 二进制，bundle-cef-app 工具简化打包。

### D3: 终端渲染 — DeviceContext 字符网格

**选择:** 实现 C2 定义的 `TerminalRenderer` trait，用 `dc::DeviceContext` 绘制字符网格。

**理由:** 每个 Cell `{ ch, fg, bg, attrs }` 用 DeviceContext 的 `draw_text` + `set_text_foreground` + `set_background` 绘制。等宽字体（Cascadia Code / Consolas / Menlo）。光标用矩形覆盖或下划线。

### D4: 标签栏 — wxNotebook

**选择:** 使用 wxNotebook 管理多标签。

**理由:** wxWidgets 原生标签控件，支持动态增删。三种标签类型（终端/浏览器/桌面）通过不同的 page widget 区分。

### D5: 桌面 screencast — JPEG 帧绘制

**选择:** JPEG 帧流通过 WebSocket 接收 → 解码 → `dc::DeviceContext::draw_bitmap` 绘制到 wxPanel。

**理由:** 与 browser screencast 模式一致。JPEG 解码用 `image` crate。帧率 ~10fps（100ms/帧），足够 GUI 自动化观察。

### D6: 快捷键 — CmdOrCtrl

**选择:** 所有快捷键用 `CmdOrCtrl` 前缀。运行时检测平台：Mac 用 `metaKey`，其他用 `ctrlKey`。

**理由:** 跨平台一致性。AGENTS.md 要求 `navigator.userAgent.includes('Mac')` 检测平台。

## Risks / Trade-offs

### [风险] wxdragon 成熟度（v0.9.x，24k downloads）
→ 缓解: wxWidgets 本身成熟稳定；wxdragon 活跃维护；必要时可 fallback 到直接 FFI

### [风险] CEF SetAsChild 跨平台差异
→ 缓解: Windows HWND 最稳定；macOS NSView 需验证；Linux gdk_window 需验证

### [风险] DeviceContext 终端渲染性能（大网格逐 cell 绘制）
→ 缓解: dirty region 优化（只重绘变化的 cell）；参考 herdr 的渲染优化
