## Context

go-orca Rust 版的终端必须原生渲染——不用 xterm.js + WebSocket 方案，而是 portable-pty + vte + wxdragon DeviceContext 自绘字符网格。参考 herdr（13.3k stars Rust 终端 multiplexer）验证了这条技术路线的可行性。关键约束：full-screen TUI（vim/htop/less）必须完美工作，否则终端不可用。

## Goals / Non-Goals

**Goals:**
- portable-pty 管理 PTY 生命周期（spawn、resize、read/write）
- vte 解析 ANSI/VT100 序列，更新字符网格
- `terminal.*` RPC handler 完整实现
- SGR mouse mode 转发到 PTY
- 24bit 真彩色支持

**Non-Goals:**
- GUI 窗口 / 标签栏（C4 gui-wxdragon 负责）
- DeviceContext 实际绘制实现（C4 提供，本 change 定义 trait 接口）
- 终端历史缓冲持久化（C6 session-persistence）
- SSH 连接（用 `ssh` 命令 spawn 到 PTY，不单独实现）

## Decisions

### D1: PTY 管理 — portable-pty (WezTerm)

**选择:** 使用 `portable-pty` crate。

**理由:** WezTerm 出品，生产级稳定，跨平台（Linux unix sockets、macOS PTY、Windows ConPTY）。支持 resize、异步读取、事件通知。

### D2: ANSI 解析 — vte crate

**选择:** 使用 `vte` crate 的 `Perform` trait。

**理由:** Alacritty 出品，高性能零拷贝解析器。通过实现 `Perform` trait 接收解析后的语义事件（print/execute/csi/esc_dispatch），更新字符网格。

### D3: 字符网格模型 — Cell 数组

**选择:** `struct Grid { cells: Vec<Cell>, rows: usize, cols: usize, scroll_top: usize, scroll_bottom: usize }`，每个 `Cell { ch: char, fg: Color, bg: Color, attrs: AttrFlags }`。

**理由:** 简单紧凑，cache-friendly。滚动区域（scroll_top/scroll_bottom）支持 DECSTBM。环形缓冲区在历史行管理时再加。

### D4: 渲染接口 — trait TerminalRenderer

**选择:** 定义 `trait TerminalRenderer { fn render(&mut self, grid: &Grid, cursor: &CursorPosition); }`，由 C4 gui-wxdragon 实现为 DeviceContext 绘制。

**理由:** 本 change 不依赖 GUI 框架，只定义接口。C4 提供具体实现（wxdragon DeviceContext + 字体 + 调色板）。

### D5: RPC 方法映射

**选择:** `terminal.*` 方法直接映射到 CLI 命令：
| CLI | RPC method |
|---|---|
| `orca terminal create` | `terminal.create` |
| `orca terminal send --session s1 --text "ls\n"` | `terminal.send` |
| `orca terminal read --session s1` | `terminal.read` |
| `orca terminal stop --session s1` | `terminal.stop` |
| `orca terminal list` | `terminal.list` |

### D6: SGR mouse mode

**选择:** 检测 `\e[?1000h` / `\e[?1002h` / `\e[?1006h` 序列启用 SGR mouse，鼠标事件转 `\e[<button;col;row;M/m` 序列写入 PTY stdin。

**理由:** vim/htop/less 依赖鼠标定位。SGR format（1006）是最现代且无坐标限制的格式。

## Risks / Trade-offs

### [风险] ConPTY 在旧 Windows 版本行为差异
→ 缓解: portable-pty 内部处理版本差异；文档标注 Windows 10 1809+ 要求

### [权衡] vte Perform trait vs 自写解析器
→ vte 已被 Alacritty/herdr 验证，不重复造轮子

### [风险] 字符网格 resize 时的内容丢失
→ 缓解: resize 时保留可见区域内容，超出部分截断；参考 herdr 的 resize 实现
