## 1. Crate 脚手架

- [ ] 1.1 创建 `crates/gui/Cargo.toml`，声明 `wxdragon`、`cef`、`image` 依赖 + `build.rs`
- [ ] 1.2 创建 `crates/cef-bridge/Cargo.toml`，声明 `cef` 依赖
- [ ] 1.3 在 workspace `Cargo.toml` 添加 `gui`、`cef-bridge` 成员
- [ ] 1.4 配置 `build.rs` — CEF 嵌入参数、资源路径

## 2. 主窗口

- [ ] 2.1 实现 `MainWindow` — wxFrame + wxNotebook + wxTreeCtrl + wxStatusBar 布局
- [ ] 2.2 实现菜单栏 — File/Edit/View/Help，CmdOrCtrl 快捷键
- [ ] 2.3 实现窗口关闭处理 — 可选保持 daemon 运行 / 退出 daemon
- [ ] 2.4 实现 `orca gui` 入口 — 启动 daemon（如未运行）+ 创建主窗口 + 事件循环

## 3. 标签栏

- [ ] 3.1 实现 `TabBar` — wxNotebook 封装，支持动态增删标签
- [ ] 3.2 定义 `TabType` 枚举 — `Terminal` / `Browser` / `Desktop`
- [ ] 3.3 实现标签图标 — 终端 >_ / 浏览器 🌐 / 桌面 🖥
- [ ] 3.4 实现标签切换回调 — 切到 browser 标签时显示对应 CEF 实例，切到 terminal 时聚焦 PTY

## 4. 终端标签渲染

- [ ] 4.1 实现 `TerminalTab` — wxPanel + TerminalRenderer trait 实现
- [ ] 4.2 实现 `TerminalRenderer::render` — 遍历 Grid cells → DeviceContext draw_text
- [ ] 4.3 实现等宽字体加载 — Cascadia Code / Consolas / Menlo（平台选择）
- [ ] 4.4 实现颜色映射 — Color 枚举 → wxColour 转换（Indexed → 调色板、TrueColor → RGB）
- [ ] 4.5 实现光标绘制 — 矩形覆盖或下划线，支持闪烁
- [ ] 4.6 实现键盘输入 → PTY stdin 转发
- [ ] 4.7 实现 SGR mouse 事件 → PtyManager::send_mouse 转发
- [ ] 4.8 实现 dirty region 优化 — 只重绘变化的 cell

## 5. CEF 浏览器标签

- [ ] 5.1 实现 `cef-bridge::embed::create_browser(parent_hwnd, url)` — SetAsChild 嵌入
- [ ] 5.2 实现 `BrowserTab` — 持有 CEF browser 实例 + wxPanel 容器
- [ ] 5.3 实现标签切换 — 隐藏非活跃 browser / 显示活跃 browser
- [ ] 5.4 实现 CEF 生命周期 — 创建 / 销毁 browser 实例
- [ ] 5.5 验证 Windows HWND 嵌入（Phase 1 平台）

## 6. 桌面 Screencast 标签

- [ ] 6.1 实现 `DesktopTab` — wxPanel + JPEG 帧解码 + 绘制
- [ ] 6.2 实现 WebSocket 帧接收 → image::load_from_bytes 解码 → DeviceContext draw_bitmap
- [ ] 6.3 实现点击/键盘事件 → WebSocket 转发到 daemon（坐标转换考虑 scale）

## 7. 侧边栏项目树

- [ ] 7.1 实现 `Sidebar` — wxTreeCtrl 项目树
- [ ] 7.2 实现项目列表刷新 — `project list` RPC → 更新树
- [ ] 7.3 实现项目点击切换 — 切换活跃项目的标签集
- [ ] 7.4 实现右键菜单 — 新建项目 / 删除项目 / 打开终端 / 打开浏览器

## 8. 配置与图标

- [ ] 8.1 实现 `ConfigDialog` — 基础配置（字体大小、配色方案、默认 shell）
- [ ] 8.2 实现内置图标 — 终端/浏览器/桌面标签图标
- [ ] 8.3 实现配置持久化 — `$ORCA_HOME/gui_config.json`

## 9. 集成测试

- [ ] 9.1 测试主窗口创建 + 标签栏 + 侧边栏布局
- [ ] 9.2 测试终端标签 — create → send "echo hello" → 验证渲染输出包含 "hello"
- [ ] 9.3 测试 CEF 嵌入 — 创建 browser 标签 → 验证页面加载
- [ ] 9.4 测试标签切换 — 终端 ↔ 浏览器 ↔ 桌面切换不崩溃
