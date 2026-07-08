## Why

浏览器是 go-orca 的第二支柱。Rust 版使用 chromiumoxide（CDP 客户端）替代 Go 版的 chromedp，实现 Chrome 自动化：snapshot（无障碍快照）、goto、click、type、eval、screenshot。原版 orca 的完整 browser 命令集（40+ 子命令）需要对齐，保证 AI 可以完成浏览器自动化测试全流程。

## What Changes

- 新增 `crates/browser/`：chromiumoxide CDP 客户端封装、浏览器生命周期管理、每个 project 独立 user-data-dir
- 新增 `browser.*` RPC handler：`launch` / `list` / `kill` / `goto` / `snapshot` / `click` / `type` / `eval` / `screenshot` / `is` / `get` / `check` / `fill` / `select` / `hover` / `wait` / `keypress` / `scroll` / `back` / `forward` / `reload` / `tab show/current/switch/close` 等
- `--headless` 标志控制 Chrome 是否显示窗口
- snapshot 返回 CDP accessibility tree（对齐原版 orca element ref 机制）
- 反检测：Chrome 指纹（`--disable-blink-features=AutomationControlled`）

## Capabilities

### New Capabilities

- `browser-lifecycle`: Chrome 进程的启动、列举、终止。每个 browser 实例绑定一个 project，使用独立 user-data-dir。`--headless` 控制窗口可见性。
- `browser-cdp-automation`: CDP 协议自动化。snapshot（无障碍快照 + element ref）、goto、click（element ref / 坐标）、type、eval、screenshot、fill、select、hover、wait、keypress、scroll、back/forward/reload。
- `browser-tab-management`: 多标签页管理。`tab show`（列举）、`tab current`、`tab switch`、`tab close`、`tab profile`。
- `browser-assertion`: 断言命令。`is visible/enabled/checked`、`get name/value/text/rect`、`check` 等条件验证。

### Modified Capabilities

- `rpc-handler-registry`（来自 C1）: 新增 `browser.*` 方法注册

## Impact

- **新增代码**:
  - `crates/browser/src/` — `lib.rs`、`manager.rs`(生命周期)、`cdp.rs`(chromiumoxide 封装)、`snapshot.rs`(无障碍快照)、`commands.rs`(命令实现)
  - `crates/daemon/src/handlers/browser.rs` — `browser.*` RPC handler
- **新增依赖**:
  - `chromiumoxide` — CDP 浏览器自动化
  - `futures` — async 流处理（CDP 事件流）
- **依赖 change**: `rust-daemon-core` (C1) — RPC 框架 + handler 注册
