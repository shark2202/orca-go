---
comet_change: rdp-desktop-poc
role: technical-design
canonical_spec: openspec
---

# RDP 虚拟桌面自动化控制 — 可行性验证设计

## 1. 架构总览

```
┌─ orca daemon (session 0, tokio async) ─────────────────────┐
│  ├── UnixListener (RPC server)                              │
│  ├── DesktopManager                                        │
│  │    ├── sessions: HashMap<ID, DesktopSession>             │
│  │    ├── create() → NetUserAdd + wfreerdp spawn            │
│  │    ├── inject_agent() → CreateProcessAsUserW             │
│  │    └── kill() → WTSLogoffSession + NetUserDel            │
│  ├── PipeBridge (per session, spawn_blocking)               │
│  │    ├── 命令: send_request(method, params) → response     │
│  │    └── 帧: on_frame callback → broadcast::sender         │
│  ├── ScreencastManager (per session)                        │
│  │    └── tx: broadcast::Sender<Vec<u8>>                    │
│  └── RPC Handlers                                           │
│       ├── desktop.* → DesktopManager                       │
│       └── computer.* → PipeBridge.send_request()            │
└─────────────────────────────────────────────────────────────┘

┌─ orca-agent.exe (RDP session, 同步) ───────────────────────┐
│  ├── PipeServer (单 pipe, SDDL DACL)                        │
│  ├── COMThread (std::thread, STA, IUIAutomation)            │
│  ├── ScreencastPump (std::thread, 100ms 截图推送)           │
│  ├── InputEngine (SendInput)                                │
│  └── ScreenshotEngine (GDI BitBlt → JPEG)                   │
└─────────────────────────────────────────────────────────────┘

┌─ GUI DesktopTab (wxdragon, 主线程) ────────────────────────┐
│  ├── Panel (鼠标/键盘事件)                                  │
│  ├── broadcast::Receiver<Vec<u8>> (帧流)                    │
│  ├── Timer (100ms) → on_paint → JPEG 解码 → Bitmap → draw  │
│  └── 坐标等比缩放映射 → PipeBridge → agent SendInput        │
└─────────────────────────────────────────────────────────────┘
```

## 2. 进程模型

### 2.1 Agent 独立二进制

`orca-agent.exe` 是独立二进制，在 RDP session 内由 daemon 通过 `CreateProcessAsUserW` 启动。

命令行：`orca-agent.exe --pipe-name orca-agent-<session-id> --desktop-width 1920 --desktop-height 1080`

### 2.2 Agent 注入流程

```
1. NetUserAdd(username, password) → USER_INFO_1
2. NetLocalGroupAddMembers("Remote Desktop Users", username)
3. Command::spawn("wfreerdp /v:localhost /u:<user> /p:<pass> /cert:ignore")
4. WTSEnumerateSessionsW 轮询 → 匹配 username → WTS session ID
5. WTSQueryUserToken(wts_session_id) → user_token
6. AdjustTokenPrivileges(SE_TCB_NAME) → 提权
7. CreateEnvironmentBlock(user_token) → env_block
8. CreateProcessAsUserW(user_token, "orca-agent.exe", ...) → agent PID
9. PipeBridge 连接 orca-agent-<session-id> pipe
```

### 2.3 会话终止

```
1. 发送 pipe 命令 "shutdown" → agent 优雅退出
2. WTSLogoffSession(wts_session_id) → RDP 会话终止
3. NetUserDel(username) → 用户账户清理
```

## 3. Pipe 协议

### 3.1 协议格式

单 Named Pipe 实例 `\.\pipe\orca-agent-<session-id>`，JSON line 协议（`\n` 分隔）。

**Daemon → Agent（命令请求）：**

| method | params | 说明 |
|--------|--------|------|
| `list-apps` | `{}` | 列举桌面内应用 |
| `get-app-state` | `{"app":"calc"}` | 获取 UIA 元素树 + 截图 |
| `click` | `{"x":500,"y":300}` | 坐标点击 |
| `click-element` | `{"element-index":5}` | 语义点击（UIA element） |
| `type-text` | `{"text":"hello"}` | 文本输入 |
| `press-key` | `{"key":"Enter"}` | 按键 |
| `screenshot` | `{}` | 单次截图 |
| `screencast.start` | `{"fps":10}` | 启动帧推送 |
| `screencast.stop` | `{}` | 停止帧推送 |

**Agent → Daemon：**

| 类型 | 格式 | 说明 |
|------|------|------|
| 命令响应 | `{"id":N,"result":{...},"error":null}` | 对应请求 id |
| 帧推送 | `{"method":"screencast.frame","jpeg":"<base64>"}` | 无 id，fire-and-forget |

### 3.2 线程安全

pipe 写入需 `Mutex<pipe_handle>` 保护——主线程写命令响应，ScreencastPump 写帧推送。

### 3.3 Pipe 安全

SDDL `D:P(A;;GA;;;SY)(A;;GA;;;BA)` — SYSTEM + Admin only。Go 版已验证跨会话可访问。

## 4. Agent 内部架构

### 4.1 COMThread

```rust
pub struct COMThread {
    tx: mpsc::Sender<Box<dyn FnOnce() + Send>>,
    handle: Option<std::thread::JoinHandle<()>>,
}
```

- 专用 `std::thread` + `CoInitializeEx(COINIT_APARTMENTTHREADED)`
- `submit(closure) -> Result<R>` — 闭包在 COM 线程执行，oneshot channel 返回结果
- `Drop` 时 `CoUninitialize()` — 修复 Go 版遗漏的 bug

### 4.2 ScreencastPump

- 收到 `screencast.start` 后启动独立 `std::thread`
- 循环：`sleep 100ms` → `ScreenshotEngine.capture()` → JPEG → `Mutex<pipe>.lock().write(frame_json)`
- 收到 `screencast.stop` 后退出

### 4.3 命令分发

主线程 pipe 事件循环串行处理命令：

```
read_line → parse JSON → match method
  "list-apps"       → COMThread.submit(list_windows)
  "get-app-state"   → COMThread.submit(get_app_state)
  "click"           → InputEngine.click(x, y)
  "click-element"   → COMThread.submit(click_element)
  "type-text"       → InputEngine.type_text(text)
  "press-key"       → InputEngine.press_key(key)
  "screenshot"      → ScreenshotEngine.capture()
  "screencast.start" → ScreencastPump.start()
  "screencast.stop"  → ScreencastPump.stop()
→ write JSON response
```

## 5. UIA 无障碍引擎

### 5.1 元素树获取

```
IUIAutomation::GetRootElement()
  → ElementFromHandle(hwnd) 获取目标窗口
  → FindAll(TreeScope_Children, condition) 递归遍历
  → 每个元素提取:
      - ControlType (UIA_ControlTypePropertyId)
      - Name (UIA_NamePropertyId)
      - ClassName (UIA_ClassNamePropertyId)
      - ProcessId (UIA_ProcessIdPropertyId)
      - BoundingRect (UIA_BoundingRectanglePropertyId) → SAFEARRAY<f64>
      - RuntimeId (UIA_RuntimeIdPropertyId) → SAFEARRAY<i32>
      - IsPassword (UIA_IsPasswordPropertyId)
  → 限制: 1200 节点 + 64 深度
  → 序列化为 Vec<ElementRecord>
```

### 5.2 语义点击

```
1. 从缓存取 element by index
2. 尝试 InvokePattern::Invoke()
3. 失败 → 尝试 ScrollItemPattern::ScrollIntoView() → Invoke
4. 失败 → fallback 坐标点击: BoundingRect 中心 → InputEngine.click(x, y)
```

### 5.3 SAFEARRAY 解包

`windows` crate 的 SAFEARRAY 绑定需验证。预期路径：
- `SAFEARRAY::rgsabound[0].cElements` 获取元素数
- `SafeArrayAccessData` → 指针 → `slice::from_raw_parts` → `Vec::from`
- `SafeArrayUnaccessData`

## 6. 截图引擎

### 6.1 GDI BitBlt 截图

```
1. GetDC(NULL) → hdc_screen (RAII: ReleaseDC on Drop)
2. CreateCompatibleDC(hdc_screen) → hdc_mem (RAII: DeleteDC on Drop)
3. CreateCompatibleBitmap(hdc_screen, w, h) → hbm (RAII: DeleteObject on Drop)
4. SelectObject(hdc_mem, hbm) → old_hbm (RAII: restore on Drop)
5. BitBlt(hdc_mem, 0, 0, w, h, hdc_screen, 0, 0, SRCCOPY)
6. GetDIBits(hdc_mem, hbm, 0, h, &mut pixels, &bmi, DIB_RGB_COLORS)
7. BGRA → RGBA 像素转换
8. 降采样: 超过 1280px 边长时 nearest-neighbor
9. image::jpeg::encode(pixels, w, h, quality=60) → JPEG bytes
```

### 6.2 RAII 句柄管理

所有 GDI 句柄用 Drop wrapper 自动释放：
- `DcGuard` — ReleaseDC 或 DeleteDC
- `BitmapGuard` — DeleteObject
- `SelectObjectGuard` — SelectObject 恢复原值

## 7. 输入注入

### 7.1 鼠标点击

```
SetCursorPos(x, y)
SendInput(MOUSEINPUT { dwFlags = MOUSEEVENTF_LEFTDOWN, ... })
sleep 35ms
SendInput(MOUSEINPUT { dwFlags = MOUSEEVENTF_LEFTUP, ... })
```

### 7.2 文本输入

逐 rune 发送：`SendInput(KEYBDINPUT { wScan = ch, dwFlags = KEYEVENTF_UNICODE })`

### 7.3 按键操作

vk map（"Enter" → VK_RETURN, "Tab" → VK_TAB, ...）→ down + up `SendInput`

## 8. GUI 桌面标签页

### 8.1 帧渲染

```rust
fn on_paint(panel: &Panel, rx: &mut broadcast::Receiver<Vec<u8>>) {
    // 非阻塞取最新帧，丢弃旧帧
    let mut latest = None;
    while let Ok(frame) = rx.try_recv() { latest = Some(frame); }
    let jpeg = latest?;

    // JPEG → RGBA → Bitmap → draw
    let img = image::load_from_memory_with_format(&jpeg, Jpeg)?;
    let rgba = img.to_rgba8();
    let bitmap = Bitmap::from_rgba(rgba.as_raw(), rgba.width(), rgba.height())?;
    let dc = AutoBufferedPaintDC::new(panel);
    dc.draw_bitmap(&bitmap, 0, 0, false);
}
```

### 8.2 坐标缩放映射

```rust
fn map_click(gui_x: i32, gui_y: i32, gui_size: (i32,i32), desktop_size: (i32,i32)) -> (i32,i32) {
    let scale_x = desktop_size.0 as f64 / gui_size.0 as f64;
    let scale_y = desktop_size.1 as f64 / gui_size.1 as f64;
    ((gui_x as f64 * scale_x) as i32, (gui_y as f64 * scale_y) as i32)
}
```

### 8.3 事件转发

- `on_left_down(x, y)` → `map_click(x, y, ...)` → `PipeBridge.send_request("click", {x, y})`
- `on_char(ch)` → `PipeBridge.send_request("type-text", {text: ch})`
- `on_key_down(vk)` → `PipeBridge.send_request("press-key", {key: vk_name})`

## 9. Daemon 侧集成

### 9.1 DaemonState 扩展

```rust
pub struct DaemonState {
    // ... 现有字段 ...
    pub desktop_manager: RwLock<DesktopManager>,
}
```

### 9.2 PipeBridge

```rust
pub struct PipeBridge {
    // spawn_blocking 内运行的同步 pipe client
    request_tx: mpsc::Sender<(String, Value, oneshot::Sender<Result<Value>>)>,
    screencast_tx: broadcast::Sender<Vec<u8>>,
}
```

- `send_request(method, params) → Result<Value>` — 通过 channel 发送到 spawn_blocking 任务
- spawn_blocking 任务：写 JSON line → 读响应行 → 解析 → oneshot 返回
- 帧推送：spawn_blocking 任务检测 `method === "screencast.frame"` → broadcast 发送

### 9.3 RPC Handler

`desktop_handler.rs`：`desktop.create` / `desktop.list` / `desktop.kill`
`computer_handler.rs`：`computer.list-apps` / `computer.get-app-state` / `computer.click` / `computer.type-text` / `computer.press-key` / `computer.screenshot`

## 10. windows crate Feature 需求

### computer-use crate

```toml
[target.'cfg(windows)'.dependencies]
windows = { version = "0.58", features = [
    "Win32_UI_Accessibility",
    "Win32_Graphics_Gdi",
    "Win32_UI_Input_KeyboardAndMouse",
    "Win32_System_Com",
    "Win32_System_Ole",
    "Win32_UI_WindowsAndMessaging",
    "Win32_Foundation",
] }
```

### desktop crate

```toml
[target.'cfg(windows)'.dependencies]
windows = { version = "0.58", features = [
    "Win32_System_RemoteDesktop",
    "Win32_System_Threading",
    "Win32_Security",
    "Win32_Networking_WinSock",
    "Win32_Foundation",
] }
```

## 11. 测试策略

| 类型 | 范围 | 方法 |
|------|------|------|
| 单元 | COMThread channel | mock channel，验证闭包执行 |
| 单元 | SAFEARRAY 解包 | 构造已知 SAFEARRAY，验证 Vec 输出 |
| 单元 | 坐标缩放 | 已知输入/输出对 |
| 单元 | RAII Drop | 验证句柄释放调用 |
| 单元 | JSON line 协议 | 序列化/反序列化往返 |
| 集成 | Named Pipe 连接 | agent pipe server + daemon pipe client |
| 集成 | 命令请求/响应 | pipe 连接后发 JSON，验证响应 |
| E2E | 完整链路 | desktop create → agent pipe → get-app-state → click → desktop kill |
| 手动 | GUI 帧渲染 + 交互 | RDP 桌面 calc.exe，GUI 看到画面 + 点击响应 |

## 12. 风险与缓解

| 风险 | 缓解 |
|------|------|
| `windows` crate v0.58 缺 UIA/WTS 绑定 | 第一个 task 做编译验证；缺失时 raw syscall 补 |
| COM STA + tokio async 桥接 | agent 侧纯同步；daemon 侧 spawn_blocking |
| CreateProcessAsUserW 需 SE_TCB_NAME | PoC 手动 AdjustTokenPrivileges |
| 帧推送阻塞命令 | 帧大小 ≤50KB（quality 60 + 降采样） |
| pipe 并发写入 | Mutex<pipe_handle> |
| wfreerdp 分发 | 首次运行下载到 $ORCA_HOME/bin/ |
| 帧渲染性能 | image crate ~1ms/帧；Bitmap::from_rgba 零拷贝 |
