## 1. Crate 脚手架

- [ ] 1.1 创建 `crates/desktop/Cargo.toml`，声明 `windows`、`tokio`、`serde` 依赖
- [ ] 1.2 创建 `crates/computer-use/Cargo.toml`，声明 `windows`、`image`、`serde` 依赖
- [ ] 1.3 在 workspace `Cargo.toml` 添加 `desktop`、`computer-use` 成员
- [ ] 1.4 配置 `#[cfg(windows)]` 条件编译门控

## 2. Desktop 会话管理

- [ ] 2.1 定义 `DesktopSession { id, project, user, password, wts_session_id, agent_process, status }`
- [ ] 2.2 实现 `DesktopManager::create(project) -> DesktopSession` — 生成 ID + 创建用户账户
- [ ] 2.3 实现用户账户管理 — `NetUserAdd`(USER_INFO_1) + `NetLocalGroupAddMembers`(Users 组)
- [ ] 2.4 实现 `DesktopManager::start(id)` — 启动 wfreerdp + 轮询 WTS + 注入 agent
- [ ] 2.5 实现 WTS 会话发现 — `WTSEnumerateSessionsW` + diff 新会话
- [ ] 2.6 实现 agent 注入 — `WTSQueryUserToken` + `CreateEnvironmentBlock` + `CreateProcessAsUserW`
- [ ] 2.7 实现 `DesktopManager::stop(id)` — `WTSLogoffSession` + `NetUserDel` + 清理
- [ ] 2.8 实现 `DesktopManager::list() -> Vec<DesktopInfo>`
- [ ] 2.9 实现会话状态机 — creating → active ↔ degraded → terminated

## 3. Named Pipe IPC

- [ ] 3.1 实现 agent 端 pipe server — `CreateNamedPipeW` + `ConnectNamedPipe`
- [ ] 3.2 实现 daemon 端 pipe client — `CreateFileW` 轮询连接 + 请求多路复用
- [ ] 3.3 实现 JSON line 协议 — `PipeRequest{id, method, params}` / `PipeResponse{id, result, error}`
- [ ] 3.4 实现 pipe 安全 — SDDL `D:P(A;;GA;;;SY)(A;;GA;;;BA)` (SYSTEM + Admin only)
- [ ] 3.5 实现心跳 — daemon 每 15s ping agent，3 次失败标记 degraded

## 4. COM 线程

- [ ] 4.1 实现 `COMThread` — 专用 std::thread + `CoInitializeEx(COINIT_APARTMENTTHREADED)`
- [ ] 4.2 实现 channel 分发 — `submit(FnOnce) -> Result`，闭包在 COM 线程执行
- [ ] 4.3 实现 `CoUninitialize` 在线程退出时调用（修复 Go 版遗漏的 bug）

## 5. UI Automation 引擎

- [ ] 5.1 实现 `CoCreateInstance(&CUIAutomation) -> IUIAutomation`
- [ ] 5.2 实现 `list_windows()` — `EnumDesktopWindows` + `ElementFromHandle` + 属性提取
- [ ] 5.3 实现 `get_app_state(app)` — `FindAll(TreeScope_Children)` + 元素树序列化
- [ ] 5.4 实现元素属性提取 — ControlType/Name/ClassName/ProcessId/BoundingRect/RuntimeId/IsPassword
- [ ] 5.5 实现 SAFEARRAY 解包 — RuntimeId (SAFEARRAY<i32>) + BoundingRect (SAFEARRAY<f64>)
- [ ] 5.6 实现元素缓存 — `HashMap<String, ComObject<IUIAutomationElement>>` 按 RuntimeId
- [ ] 5.7 实现 `click_element(index)` — InvokePattern.Invoke → fallback ScrollItemPattern → fallback 坐标点击
- [ ] 5.8 实现 `set_value(index, value)` — ValuePattern.SetValue
- [ ] 5.9 实现 `perform_secondary_action(index, action)` — TogglePattern.Toggle / InvokePattern.Invoke
- [ ] 5.10 实现 `assert_focus(app)` — HasKeyboardFocus 属性检查

## 6. 截图

- [ ] 6.1 实现 GDI BitBlt 截图 — GetDC → CreateCompatibleDC → BitBlt → GetDIBits
- [ ] 6.2 实现 BGRA → RGBA 像素转换
- [ ] 6.3 实现降采样 — 超过 1920x1080 时 nearest-neighbor 降采样
- [ ] 6.4 实现 JPEG 编码 — quality 60，`image` crate
- [ ] 6.5 实现 RAII GDI 句柄管理 — Drop wrapper 调用 DeleteObject/DeleteDC

## 7. 输入注入

- [ ] 7.1 实现 `click(x, y)` — SetCursorPos + SendInput(MOUSEINPUT leftdown/up)
- [ ] 7.2 实现 `type_text(text)` — 逐 rune SendInput(KEYBDINPUT KEYEVENTF_UNICODE)
- [ ] 7.3 实现 `press_key(key)` — vk down/up
- [ ] 7.4 实现 `hotkey(mod+key)` — 依次 down → 反序 up
- [ ] 7.5 实现 `scroll(x, y, direction)` — SetCursorPos + MOUSEEVENTF_WHEEL
- [ ] 7.6 实现 `drag(from, to)` — 12 步插值 + 16ms sleep

## 8. 安全防护

- [ ] 8.1 实现 `BlockedAppsFilter` — HashSet<String>，JSON 加载
- [ ] 8.2 实现 blocked app 检测 — click/type 前检查窗口列表
- [ ] 8.3 实现密码字段 redaction — `UIA_IsPasswordPropertyId` → 值替换 `[redacted]`
- [ ] 8.4 实现窗口焦点检查 — 输入前校验，`--restore-window` 重试

## 9. Screencast 帧流

- [ ] 9.1 实现 `ScreencastManager` — per-session 帧泵（100ms/帧）
- [ ] 9.2 实现 `tokio::sync::broadcast` 扇出 — N 订阅者，最后订阅者离开时停止泵
- [ ] 9.3 实现 WebSocket 帧推送 — JPEG base64 → WS 消息
- [ ] 9.4 实现 WebSocket 输入接收 — 点击/键盘 → 转发 agent SendInput

## 10. RPC Handler

- [ ] 10.1 实现 `desktop.*` handler — create/list/start/stop/screenshot/exec/kill
- [ ] 10.2 实现 `computer.*` handler — 转发到 agent via named pipe（10s 超时）
- [ ] 10.3 实现 `computer is` — element 属性断言（visible/enabled/focused/checked）
- [ ] 10.4 实现 `computer get` — element 属性查询（name/value/text/rect）
- [ ] 10.5 在 daemon handler registry 注册 `desktop.*` + `computer.*`

## 11. 集成测试

- [ ] 11.1 测试 desktop create → start → stop 完整生命周期
- [ ] 11.2 测试 agent pipe 连接 + heartbeat
- [ ] 11.3 测试 get-app-state 返回元素树 + 截图
- [ ] 11.4 测试 click → 验证 UI 变化
- [ ] 11.5 测试 blocked app 拒绝
- [ ] 11.6 测试密码字段 redaction
