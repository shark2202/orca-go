## Why

go-orca 需要一个原生 GUI 窗口，人在一个窗口中监控终端、浏览器、虚拟桌面三种标签。Rust 版选择 wxdragon（wxWidgets Rust 绑定，MIT/Apache-2.0）作为 GUI 框架，CEF 通过 SetAsChild 子嵌入。终端用 DeviceContext 自绘字符网格，浏览器用 CEF 嵌入，桌面用 Canvas 渲染 screencast JPEG 帧。

## What Changes

- 新增 `crates/gui/`：wxdragon 主窗口、标签栏（wxNotebook）、侧边栏项目树（wxTreeCtrl）、终端标签（DeviceContext 渲染）、浏览器标签（CEF 子嵌入）、桌面标签（JPEG 帧渲染）
- 新增 `crates/cef-bridge/`：tauri-apps/cef-rs 封装，SetAsChild 窗口嵌入
- 实现 `TerminalRenderer` trait（C2 定义）—— wxdragon DeviceContext 绘制字符网格
- GUI 模式入口：`orca gui` 启动 daemon + 创建主窗口
- 平台快捷键：`CmdOrCtrl` 前缀，Mac 用 `metaKey`，其他用 `ctrlKey`

## Capabilities

### New Capabilities

- `native-gui-window`: wxdragon 主窗口（wxFrame + wxNotebook + wxTreeCtrl + wxStatusBar）。标签栏支持终端/浏览器/桌面三种类型。侧边栏显示项目树。
- `terminal-tab-rendering`: 实现 `TerminalRenderer` trait，用 wxdragon DeviceContext 绘制字符网格（字体、颜色、光标、滚动）。
- `cef-embedded-browser`: CEF 通过 `SetAsChild` 作为子控件嵌入 wxdragon 窗口。每个 browser 实例对应一个标签页，切换标签 = 切换可见 browser。
- `desktop-screencast-tab`: Canvas 渲染虚拟桌面 JPEG 帧流。WebSocket 接收帧 → 绘制到 wxPanel。
- `gui-lifecycle`: `orca gui` 启动 daemon + 创建窗口；关闭窗口 = 退出 daemon（可选保持 daemon 运行）。

### Modified Capabilities

- `terminal-rendering`（来自 C2）: 本 change 提供 `TerminalRenderer` 的具体实现

## Impact

- **新增代码**:
  - `crates/gui/src/` — `lib.rs`、`window.rs`(主窗口)、`sidebar.rs`(项目树)、`terminal_tab.rs`(DeviceContext 终端)、`browser_tab.rs`(CEF 嵌入)、`desktop_tab.rs`(screencast)、`tab_bar.rs`(标签栏)、`config_dialog.rs`、`icons.rs`、`build.rs`(CEF 嵌入配置)
  - `crates/cef-bridge/src/` — `lib.rs`、`embed.rs`(SetAsChild 窗口嵌入)
- **新增依赖**:
  - `wxdragon` — wxWidgets Rust 绑定 (MIT/Apache-2.0)
  - `cef` (tauri-apps/cef-rs) — CEF Rust 绑定
- **运行时**: wxWidgets (LGPL + 静态链接例外)、CEF (build.rs 自动下载)
- **依赖 change**: `rust-daemon-core` (C1)、`terminal-native` (C2, 提供 TerminalRenderer trait)、`browser-chromiumoxide` (C3, browser 实例管理)
