## 1. Crate 脚手架

- [ ] 1.1 创建 `crates/terminal/Cargo.toml`，声明 `portable-pty`、`vte`、`serde` 依赖
- [ ] 1.2 创建 `crates/terminal/src/lib.rs`，导出公共 API 模块
- [ ] 1.3 在 workspace `Cargo.toml` 添加 `terminal` 成员

## 2. 字符网格模型

- [ ] 2.1 定义 `Cell { ch: char, fg: Color, bg: Color, attrs: AttrFlags }` 结构
- [ ] 2.2 定义 `Color` 枚举（Indexed(u8)、TrueColor(u8,u8,u8)、Default）
- [ ] 2.3 定义 `AttrFlags` bitflags（Bold、Italic、Underline、Reverse、Blink）
- [ ] 2.4 实现 `Grid { cells: Vec<Cell>, rows, cols, scroll_top, scroll_bottom }`
- [ ] 2.5 实现 `Grid::resize(rows, cols)` — 保留可见区域，截断超出部分
- [ ] 2.6 实现 `Grid::scroll_up(n)` / `scroll_down(n)` — 滚动区域内滚动
- [ ] 2.7 实现 `Grid::clear_line(mode)` / `Grid::clear_screen(mode)` — ED/EL 序列支持

## 3. vte 解析器集成

- [ ] 3.1 实现 `vte::Perform` trait 的 `ParserHandler`，持有 `Grid` + 光标状态
- [ ] 3.2 实现 `print(ch)` — 在光标位置写入字符，光标右移
- [ ] 3.3 实现 `execute(byte)` — 处理控制字符（BEL/BS/HT/LF/CR/DEL）
- [ ] 3.4 实现 `csi_dispatch(params, intermediates, ignore, byte)` — SGR/光标移动/滚动区域/erase
- [ ] 3.5 实现 SGR 序列解析 — `SetForeground`/`SetBackground`/`Reset`/`Bold`/`Italic`/`Underline`/`Reverse`
- [ ] 3.6 实现光标控制 — CUU/CUD/CUF/CUB/CNL/CPL/CHA/CHA/VPA/CUP
- [ ] 3.7 实现 DECSTBM（滚动区域设置）— `\e[<top>;<bottom>r`
- [ ] 3.8 实现 ED（擦除显示）和 EL（擦除行）— `\e[<n>J` / `\e[<n>K`
- [ ] 3.9 检测 SGR mouse mode 序列 — `\e[?1000h` / `\e[?1002h` / `\e[?1006h`

## 4. PTY 管理

- [ ] 4.1 定义 `PtySession` 结构 — 持有 `MasterPty`、session ID、project、cwd
- [ ] 4.2 实现 `PtyManager::create(cwd, command) -> PtySession` — spawn shell via portable-pty
- [ ] 4.3 实现 `PtyManager::send(session_id, text)` — 写入 PTY stdin
- [ ] 4.4 实现 `PtyManager::read(session_id) -> String` — 读取最近输出（异步 channel）
- [ ] 4.5 实现 `PtyManager::resize(session_id, rows, cols)` — `set_size` 通知 PTY
- [ ] 4.6 实现 `PtyManager::stop(session_id)` — kill 进程 + 清理
- [ ] 4.7 异步读取循环 — spawn tokio task 持续读 PTY stdout → vte 解析 → 更新 Grid

## 5. 渲染接口

- [ ] 5.1 定义 `trait TerminalRenderer` — `fn render(&mut self, grid: &Grid, cursor: &CursorPosition)`
- [ ] 5.2 定义 `CursorPosition { row: usize, col: usize, visible: bool }`

## 6. RPC Handler

- [ ] 6.1 实现 `terminal.create` handler — params: `{project, cwd, command?}` → returns `{session_id}`
- [ ] 6.2 实现 `terminal.send` handler — params: `{session, text, enter?}` → returns `{}`
- [ ] 6.3 实现 `terminal.read` handler — params: `{session, lines?}` → returns `{output, cursor}`
- [ ] 6.4 实现 `terminal.stop` handler — params: `{session}` → returns `{}`
- [ ] 6.5 实现 `terminal.list` handler — params: `{project?}` → returns `[{session_id, title, project}]`
- [ ] 6.6 在 daemon handler registry 注册 `terminal.*` 方法

## 7. SGR Mouse 转发

- [ ] 7.1 检测 mouse mode 启用/禁用序列，记录当前 mode 状态
- [ ] 7.2 定义 `MouseEvent` 结构 — button、col、row、modifier、kind(press/release/move)
- [ ] 7.3 实现 SGR mouse 序列生成 — `\e[<button;col;row;M` (press) / `;m` (release)
- [ ] 7.4 暴露 `PtyManager::send_mouse(session_id, event)` 接口供 C4 GUI 调用

## 8. 集成测试

- [ ] 8.1 测试 PTY create → send "echo hello\n" → read 包含 "hello"
- [ ] 8.2 测试 vte 解析 SGR 序列后 Grid 颜色正确
- [ ] 8.3 测试 resize 后 Grid 内容保留可见区域
- [ ] 8.4 测试 full-screen TUI（spawn vim → 发送按键 → 验证 Grid 更新）
