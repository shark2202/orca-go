## 1. Crate 脚手架

- [ ] 1.1 创建 `crates/desktop/Cargo.toml`，声明 `windows`（WTS/GDI/NamedPipe/Security features）、`tokio`、`serde`、`image` 依赖
- [ ] 1.2 创建 `crates/computer-use/Cargo.toml`，声明 `windows`（UIA/GDI/Input features）、`image`、`serde` 依赖
- [ ] 1.3 在 workspace `Cargo.toml` 添加 `desktop`、`computer-use` 成员
- [ ] 1.4 配置 `#[cfg(windows)]` 条件编译门控，`#[cfg(not(windows))]` 返回 `ErrPlatformNotSupported`

## 2. Desktop 会话管理

- [ ] 2.1 定义 `DesktopSession` 结构体：`{ id, project, username, password, wts_session_id, agent_process, status }`
- [ ] 2.2 实现 `DesktopManager::create(project)` — 生成 ID + 创建本地用户账户（`NetUserAdd` USER_INFO_1 + `NetLocalGroupAddMembers` Remote Desktop Users 组）
- [ ] 2.3 实现 wfreerdp 启动 — 构造命令行参数 `wfreerdp /v:localhost /u:<user> /p:<pass> /cert:ignore`，`Command::spawn`
- [ ] 2.4 实现 WTS 会话发现 — `WTSEnumerateSessionsW` 轮询 diff 新会话，匹配用户名获取 WTS session ID
- [ ] 2.5 实现 agent 注入 — `WTSQueryUserToken` + `CreateEnvironmentBlock` + `CreateProcessAsUserW` 在 RDP session 内启动 agent 二进制
- [ ] 2.6 实现 `DesktopManager::kill(id)` — `WTSLogoffSession` + 终止 agent + `NetUserDel` 清理用户
- [ ] 2.7 实现 `DesktopManager::list()` — 返回活跃会话列表

## 3. Named Pipe IPC

- [ ] 3.1 实现 agent 端 pipe server — `CreateNamedPipeW` + SDDL DACL `D:P(A;;GA;;;SY)(A;;GA;;;BA)` + `ConnectNamedPipe`
- [ ] 3.2 实现 daemon 端 pipe client — `CreateFileW` 轮询连接（100ms 间隔 × 30 次）+ 请求多路复用
- [ ] 3.3 实现 JSON line 协议 — `PipeRequest{id, method, params}` / `PipeResponse{id, result, error}`
- [ ] 3.4 实现 daemon 端 tokio 异步桥接 — `tokio::task::spawn_blocking` 封装同步 pipe I/O

## 4. COM 线程

- [ ] 4.1 实现 `COMThread` — 专用 `std::thread` + `CoInitializeEx(COINIT_APARTMENTTHREADED)` + `mpsc::channel` 分发
- [ ] 4.2 实现 `submit(closure) -> Result` — 闭包在 COM 线程执行，结果通过 oneshot channel 返回
- [ ] 4.3 实现 `Drop` 时 `CoUninitialize` — 修复 Go 版遗漏的 COM 清理 bug

## 5. UIA 无障碍引擎

- [ ] 5.1 实现 `CoCreateInstance(&CUIAutomation) -> IUIAutomation` — 验证 `windows` crate 绑定可用
- [ ] 5.2 实现 `list_windows()` — `EnumDesktopWindows` + `ElementFromHandle` + 属性提取（Name/ControlType/ProcessId/ClassName）
- [ ] 5.3 实现 `get_app_state(app)` — `FindAll(TreeScope_Children)` + 元素树递归序列化（1200 节点 + 64 深度限制）
- [ ] 5.4 实现 SAFEARRAY 解包 — RuntimeId `SAFEARRAY<i32>` + BoundingRect `SAFEARRAY<f64>` → Rust Vec
- [ ] 5.5 实现 `click_element(index)` — InvokePattern.Invoke → fallback 坐标点击（BoundingRect 中心 + SendInput）
- [ ] 5.6 实现 `type_text(text)` — 逐 rune `SendInput(KEYBDINPUT KEYEVENTF_UNICODE)`
- [ ] 5.7 实现 `press_key(key)` — vk map + down/up `SendInput`

## 6. 截图

- [ ] 6.1 实现 GDI BitBlt 截图 — `GetDC(NULL)` → `CreateCompatibleDC` → `BitBlt` → `GetDIBits` → BGRA→RGBA 转换
- [ ] 6.2 实现 JPEG 编码 — `image` crate，quality 60
- [ ] 6.3 实现 RAII GDI 句柄管理 — Drop wrapper 调用 `DeleteObject`/`DeleteDC`/`ReleaseDC`
- [ ] 6.4 实现降采样 — 超过 1280px 边长时 nearest-neighbor 降采样

## 7. 输入注入

- [ ] 7.1 实现 `click(x, y)` — `SetCursorPos` + `SendInput(MOUSEINPUT leftdown/up)`，35ms 间隔
- [ ] 7.2 实现 `type_text(text)` — 逐 rune `SendInput(KEYBDINPUT KEYEVENTF_UNICODE)`
- [ ] 7.3 实现 `press_key(key)` — virtual key map + down/up `SendInput`

## 8. Screencast 帧泵

- [ ] 8.1 实现 `ScreencastManager` — per-session 截图泵（100ms/帧），通过 Named Pipe 请求 agent 截图
- [ ] 8.2 实现 `tokio::sync::broadcast` 扇出 — N 订阅者（GUI 标签 + CLI screenshot），最后订阅者离开时停止泵

## 9. GUI 桌面标签页

- [ ] 9.1 实现 `desktop_tab.rs` — DesktopTab 渲染器：持有 broadcast receiver，定时器驱动帧刷新
- [ ] 9.2 实现帧渲染 — JPEG bytes → `image` crate 解码 → RGBA → `Bitmap::from_rgba()` → `AutoBufferedPaintDC::draw_bitmap()`
- [ ] 9.3 实现鼠标事件转发 — Panel 鼠标事件回调 → 坐标转换 → Named Pipe JSON 请求 → agent `SendInput`
- [ ] 9.4 实现键盘事件转发 — Panel 键盘事件回调 → Named Pipe JSON 请求 → agent `SendInput`
- [ ] 9.5 集成到 `orca_gui_app.rs` — 菜单项"New Desktop Tab" + wxNotebook 添加桌面标签页

## 10. RPC Handler

- [ ] 10.1 实现 `desktop_handler.rs` — `desktop.create`/`desktop.list`/`desktop.kill` handler，注册到 `HandlerRegistry`
- [ ] 10.2 实现 `computer_handler.rs` — `computer.list-apps`/`computer.get-app-state`/`computer.click`/`computer.type-text`/`computer.press-key`/`computer.screenshot` handler，转发到 agent via Named Pipe
- [ ] 10.3 扩展 `DaemonState` — 新增 `desktop_sessions` 字段 + `DesktopManager` 实例

## 11. CLI 命令

- [ ] 11.1 添加 `desktop` 子命令组 — `create`/`list`/`kill`，调用 RPC
- [ ] 11.2 添加 `computer` 子命令组 — `list-apps`/`get-app-state`/`click`/`type-text`/`press-key`/`screenshot`，调用 RPC

## 12. 端到端验证

- [ ] 12.1 E2E-1: `orca desktop create` → RDP 会话 active → agent pipe 连接成功
- [ ] 12.2 E2E-2: `orca computer list-apps` → 返回 RDP 桌面内进程列表
- [ ] 12.3 E2E-3: `orca computer get-app-state --app calc` → 返回 UIA 元素树 + 截图
- [ ] 12.4 E2E-4: `orca computer click --element-index N` → 计算器按钮被点击
- [ ] 12.5 E2E-5: GUI 桌面标签打开 → 看到实时画面 → 鼠标点击画面响应 → 键盘输入画面响应
- [ ] 12.6 E2E-6: `orca desktop kill` → 会话终止 + 用户清理
