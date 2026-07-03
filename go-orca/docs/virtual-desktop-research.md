# 虚拟桌面嵌入 go-orca — 深度调研 (v3)

> 场景: go-orca 多标签虚拟桌面,每标签 = 一个独立桌面,在其中跑**原生 GUI 自动化测试**。
> 画面通过 screencast 流到 Canvas,输入通过坐标点击/键盘注入。
>
> **核心约束:**
> 1. **原生桌面等效性** — 被测应用必须看到真实 OS 桌面环境,渲染/输入/焦点/窗口管理行为与真实桌面一致,否则自动化测试结果无效
> 2. **画面隔离** — 被测应用窗口不能出现在宿主桌面
> 3. **输入隔离** — 多个桌面并行测试时互相不抢鼠标/焦点

## 0. "原生桌面等效性"是什么

"原生 GUI 自动化测试"意味着被测应用的行为必须与在真实桌面上运行时完全一致。
如果虚拟桌面在这个维度有差异,测试结果就是不可靠的。具体来说:

| 维度 | 必须一致 | 不一致的后果 |
|------|---------|------------|
| **渲染** | 字体、颜色、布局、DPI 缩放、抗锯齿 | 截图比较失败,OCR 错位,元素定位偏移 |
| **输入** | 鼠标点击/移动/拖拽、键盘、焦点切换 | 自动化脚本点击失效,输入框不响应 |
| **窗口管理** | 最小化/最大化/还原、z-order、焦点跟随、置顶 | 窗口重叠导致点击到错误元素 |
| **无障碍** | UI Automation / AT-SPI / Accessibility API | `snapshot` 命令返回错误元素树 |
| **系统对话框** | 文件选择器、打印对话框、颜色选择器 | 被测应用卡在模态对话框,自动化无法继续 |

**反例:** 在 Windows 上用 `CreateDesktop` 创建的后台桌面,DWM 合成可能不工作 → 现代 UWP/WinUI 应用渲染异常 → 截图与预期不符 → 测试误报。

## 1. 各平台"原生桌面"方案评估

### 核心结论

| 平台 | 方案 | 原生等效性 | 输入隔离 | 并行 | 推荐度 |
|------|------|-----------|---------|------|--------|
| **Linux** | Xvnc (Xvfb + VNC) | ✅ 真 X server | ✅ RFB 每连接独立 | ✅ 几十个 | ⭐⭐⭐⭐⭐ |
| **Windows** | RDP 虚拟会话 | ✅ 真桌面会话,含 DWM/Shell | ✅ 每会话独立 | ✅ 几个(N 个用户) | ⭐⭐⭐⭐ |
| **Windows** | CreateDesktop + VNC | ⚠️ 无 DWM 合成,无 Shell | ✅ VNC 每桌面独立 | ✅ 几个到十几个 | ⭐⭐⭐ |
| **macOS** | macOS 虚拟机 | ✅ 真 macOS 桌面 | ✅ 每 VM 独立 | ⚠️ 2-3 个 | ⭐⭐⭐ |

---

### 1.1 Linux: Xvnc — 与真桌面一致

**Xvnc = Xvfb(无头 X server) + 内建 VNC server。它是一个真正的 X server。**

```
被测应用 ──X11 协议──▶ Xvnc :99 (X server)
                         ├── 渲染到 framebuffer → VNC → go-orca Canvas
                         └── 接收 RFB 输入 → 分发给 X 客户端
```

从被测应用的角度,Xvnc 与真实 X server(`:0`)没有区别:
- 同样的 X11 协议,同样的扩展(RENDER, SHAPE, XInput2...)
- 同样的字体渲染(fontconfig/Xft)
- 同样的窗口管理器(fluxbox/openbox 照常运行)
- 同样的自动化工具(xdotool, AT-SPI 照常工作)
- 唯一的差别:没有 GPU 加速(软件渲染)。渲染结果一致,只是慢。

**这是 Linux 上做无头 GUI 测试的工业标准**(GitLab CI, GitHub Actions, Selenium Grid 都在用 Xvfb)。

```go
// Linux: 启动就是原生的,没有额外工作
func (m *Manager) launchDesktop(project string) (*Desktop, error) {
    display, vncPort := allocDisplay()   // 扫 /tmp/.X*-lock, :99, :100, ...
    exec.Command("Xvnc",
        fmt.Sprintf(":%d", display),
        "-geometry", "1920x1080",
        "-depth", "24",
        "-rfbport", strconv.Itoa(vncPort),
    ).Start()
    // 可选: 轻量 WM,让窗口有焦点/堆叠
    wm := exec.Command("fluxbox")
    wm.Env = append(os.Environ(), "DISPLAY=:"+strconv.Itoa(display))
    wm.Start()
    // 连接 VNC → framebuffer + 输入
    return connectVNC(vncPort), nil
}
```

---

### 1.2 Windows: 两层方案,原生等效性不同

Windows 有两个可用的隔离原语,原生等效性差异显著:

#### 方案 A: RDP 虚拟会话(真桌面,完整原生)

```
被测应用 ──Win32 API──▶ RDP Session 2 (完整 winsta0)
                         ├── DWM 合成 ✅
                         ├── explorer.exe Shell ✅
                         ├── 文件对话框 ✅
                         ├── UI Automation ✅
                         └── 独立输入队列 ✅
```

RDP 会话是**完整的 Windows 桌面会话**。从被测应用的角度,与物理登录的桌面没有任何区别。这是 Windows 上唯一 100% 原生等效的隔离方案。

**代价:**
- 需要 Windows Server(支持多并发 RDP 会话)或 Windows 10/11 Pro + RDPWrap(非官方补丁,不推荐生产)
- 每个会话需要独立的用户账户
- 每个会话 ~200MB 内存(base)

**自动化路径(直接复用现有 runtime.ps1,零修改):**

现有 `native/computer-use-windows/runtime.ps1` 是 Windows GUI 自动化的全部核心(UIA 元素树 + 截图 + 鼠标/键盘/拖拽/粘贴)。它的截图(`CopyFromScreen`)和输入(`SetCursorPos`/`mouse_event`/`SetForegroundWindow`)都绑定到**活动桌面**。

关键:每个 RDP 会话有自己的"活动桌面"+ 自己的虚拟屏幕 + 自己的输入队列。在会话内启动 runtime.ps1,它以为自己在操作唯一的桌面,实际上会话隔离保证了并行安全:

```
go-orca daemon (Console 会话)
  ├── RDP Session 2 → runtime.ps1 实例 → 抓本会话屏幕 + 注入本会话输入
  ├── RDP Session 3 → runtime.ps1 实例 → 抓本会话屏幕 + 注入本会话输入
  └── RDP Session 4 → runtime.ps1 实例 → 抓本会话屏幕 + 注入本会话输入
```

无需 VNC:runtime.ps1 自带截图(`CopyFromScreen`)和输入(`mouse_event`/`SendKeys`),通过 IPC(JSON over named pipe / unix socket)与 daemon 通信即可。

#### 方案 B: CreateDesktop + VNC(接近原生,有已知缺失)

```
被测应用 ──Win32 API──▶ Desktop "orca_desk_01" (winsta0 内)
                         ├── GDI 渲染 ✅
                         ├── DWM 合成 ❌ (DWM 是 per-session,后台桌面不合成)
                         ├── explorer.exe Shell ❌ (Shell 只跑在 Default desktop)
                         ├── 文件对话框 ⚠️ (可能出现在 Default desktop)
                         ├── UI Automation ✅ (UIA 是 per-process)
                         └── 独立输入队列 ✅ (VNC server 跑在目标桌面)
```

**缺失项及影响:**

| 缺失 | 影响 |
|------|------|
| 无 DWM 合成 | UWP/WinUI 应用渲染异常(没有窗口阴影、动画、Acrylic 模糊);Win32/GDI 应用不受影响 |
| 无 Shell | 无任务栏、系统托盘;依赖 Shell 扩展的应用(右键菜单、文件关联)不可用 |
| 文件对话框逃逸 | `GetOpenFileName` 等通用对话框可能出现在 Default desktop,自动化无法操作 |

**实际使用:** 对于大多数 GUI 自动化测试(点击按钮、填写表单、验证文本),CreateDesktop 行为与真桌面一致。对于测试 UWP 应用、Shell 集成、或涉及系统对话框的场景,需要 RDP 会话。

**与现有 runtime.ps1 的兼容性(致命问题):**

runtime.ps1 的截图(`CopyFromScreen`)和输入(`SetCursorPos`/`mouse_event`)都绑定到活动桌面。在后台 CreateDesktop 上:
- `CopyFromScreen` 抓的是活动桌面(Default),不是后台桌面
- `mouse_event` 注入到活动桌面的输入队列,后台桌面收不到
- `SetForegroundWindow` 对后台桌面的窗口无效

**结论:CreateDesktop 方案无法直接复用 runtime.ps1。** 要么串行(`SwitchDesktop` 切换,同一时间只操作一个),要么改写截图/输入层(用 VNC 或 PrintWindow + PostMessage)。相比之下,RDP 会话方案可以零修改复用 runtime.ps1。

**两种方案的启动路径在 go-orca 中接口一致:**

```go
//go:build windows

// 方案 A: RDP 会话(完整原生)
func (m *Manager) launchDesktopRDP(project string) (*Desktop, error) {
    // 1. 创建本地用户账户(或复用)
    // 2. 启动 RDP 会话: mstsc /v:localhost /u:orca_test_N
    // 3. 在 RDP 会话内启动 VNC server(通过计划任务或 RunOnce)
    // 4. 连接 VNC
}

// 方案 B: CreateDesktop(轻量原生)
func (m *Manager) launchDesktopDesktop(project string) (*Desktop, error) {
    desktopName := fmt.Sprintf("orca_desk_%s", project)
    hDesk := CreateDesktop(desktopName, 0, 0, 0, GENERIC_ALL, nil)
    // 启动 tvnserver 在目标桌面
    si := &StartupInfo{lpDesktop: desktopName}
    CreateProcess(nil, "tvnserver -rfbport="+port, nil, nil, false, 0, nil, nil, si, nil)
    // 启动被测应用
    CreateProcess(nil, appPath, nil, nil, false, 0, nil, nil, si, nil)
    return connectVNC(port), nil
}
```

---

### 1.3 macOS: 虚拟桌面不存在,只能用虚拟机

macOS 的窗口系统架构从根本上不支持"桌面级隔离":

```
┌── WindowServer (单一进程,全局) ──────────────────────┐
│ 所有应用的窗口渲染都由 WindowServer 管理              │
│ 所有输入事件由 WindowServer 分发                      │
│ CGVirtualDisplay 创建的是"虚拟显示器"(扩展显示区域)    │
│ 不是"虚拟桌面"(独立的桌面会话)                        │
│                                                     │
│ 主屏  │  虚拟屏1  │  虚拟屏2                         │
│       │  (测试1)  │  (测试2)                         │
│                                                     │
│ 鼠标是唯一的,在三个屏幕间移动                         │
│ 测试1 和测试2 会抢鼠标,无法同时跑                     │
│ 所有窗口仍在同一 WindowServer,宿主完全可见            │
└─────────────────────────────────────────────────────┘
```

**macOS 上唯一能获得"原生桌面"的方法是 macOS 虚拟机**(Virtualization.framework):

```
macOS 宿主
├── macOS VM 1 (Virtualization.framework)  ← 真 macOS 桌面,含 WindowServer
│   └── VNC server → go-orca Canvas
├── macOS VM 2
│   └── VNC server → go-orca Canvas
└── ...
```

**关键约束:**
- 每个 VM 至少 4GB 内存(Apple 要求)
- M 系列 Mac 通常能同时跑 2-3 个 VM
- VM 启动慢(~30s),不支持 GPU 加速(除非 macOS 15+ ParavirtualizedGraphics)
- macOS VM 需要 Apple Silicon + macOS 12+,且授权限制(仅允许在 Apple 硬件上虚拟化 macOS)

**注意:** 如果在 macOS 宿主上跑 Linux VM + Xvnc,那是测试 **Linux 应用**,不是测试 macOS 应用。这是两个不同的测试场景。

---

## 2. 统一架构: VNC 作为跨平台 screencast + 输入接口

三个平台最终都收敛到 VNC(RFB 协议):

```
                        go-orca 单二进制
┌───────────────────────────────────────────────────────────────┐
│ daemon                                                         │
│   ├── terminal.Manager  (creack/pty)              [已有]       │
│   ├── browser.Manager   (外部 Chrome + CDP)       [已有]       │
│   └── desktop.Manager   (VNC client)              [新增]       │
│         │                                                      │
│         │ platform-specific launch:                            │
│         │   Linux:   exec Xvnc :N                              │
│         │   Windows: CreateDesktop + tvnserver OR RDP session  │
│         │   macOS:   macOS VM (Virtualization.framework)       │
│         │                                                      │
│         │ uniform VNC interface:                               │
│         │   vnc.Conn → StartStream(onFrame JPEG)               │
│         │   vnc.Conn → PointerEvent(x,y)                       │
│         │   vnc.Conn → KeyEvent(keysym)                        │
│         │                                                      │
│ Web UI (embed.FS)                                              │
│   Canvas ← [terminal]  [browser]  [desktop]  ← 三种 tab       │
│   Canvas click/keyboard → WS → desktop.* → VNC RFB             │
└───────────────────────────────────────────────────────────────┘
```

### 数据流(对照现有浏览器 screencast)

| 环节 | 浏览器 tab(现状) | 桌面 tab(新增) |
|---|---|---|
| 启动沙箱 | `chromedp.NewExecAllocator` | 平台特定 launch(见下表) |
| 启动被测对象 | `chromedp.Navigate(url)` | 平台特定 exec(见下表) |
| 画面流 | `page.StartScreencast` → JPEG → `onFrame` | VNC FramebufferUpdate → JPEG 编码 → `onFrame` |
| 鼠标 | `input.DispatchMouseEvent` | RFB `PointerEvent(buttons,x,y)` |
| 键盘 | `input.InsertText` / `DispatchKeyEvent` | RFB `KeyEvent(keysym,down)` |
| 截图 | `chromedp.CaptureScreenshot` | VNC 单帧 full framebuffer → JPEG |
| 关闭 | `cancel()` 杀 Chrome | 杀桌面进程 + 清理 |

### 平台适配层

| 文件 | 平台 | 启动方式 |
|------|------|---------|
| `internal/desktop/manager.go` | 通用 | VNC client, StartStream, ClickAt, TypeText, PressKey, Screenshot, Exec |
| `internal/desktop/launch_linux.go` | Linux | `exec Xvnc :N -rfbport ...` |
| `internal/desktop/launch_windows.go` | Windows | `CreateDesktop` + `CreateProcess(tvnserver, lpDesktop=...)`; 或 RDP 会话 |
| `internal/desktop/launch_darwin.go` | macOS | macOS VM (Virtualization.framework) + VNC(无原生隔离原语,必须虚拟机) |

---

## 3. 原生等效性对比

| 维度 | Linux Xvnc | Win CreateDesktop | Win RDP Session | macOS VM |
|------|-----------|-------------------|-----------------|----------|
| 渲染等效 | ✅ 真 X server | ⚠️ GDI 等效;DWM 不工作 | ✅ 真桌面会话 | ✅ 真 macOS 桌面 |
| 输入等效 | ✅ RFB → X11 事件 | ✅ VNC → SendInput | ✅ VNC → SendInput | ✅ VNC 事件 |
| 窗口管理 | ✅ fluxbox/openbox | ✅ 基本 WM 功能 | ✅ DWM 完整 | ✅ 完整 |
| 无障碍 API | ✅ AT-SPI | ✅ UIA | ✅ UIA | ✅ Accessibility |
| 系统对话框 | ✅ | ⚠️ 可能逃逸到 Default | ✅ | ✅ |
| 并行能力 | ✅ 几十个 | ✅ 几个到十几个 | ✅ 几个(N 用户) | ⚠️ 2-3 个 |
| 每 tab 内存 | ~40MB | ~50MB | ~200MB | ~4GB |
| 需要虚拟机? | ❌ | ❌ | ❌ | ✅(macOS 无原生隔离原语) |
| 外部依赖 | Xvnc (apt) | tvnserver | Windows Server 或 RDPWrap | 无(Virtualization.framework 内建) |

---

## 4. 与现有代码的集成点

| 文件 | 改动 |
|---|---|
| `internal/desktop/manager.go` **(新)** | 通用 VNC client 管理,接口与 `browser.Manager` 对齐 |
| `internal/desktop/launch_linux.go` **(新)** | `//go:build linux`。Xvnc 进程管理,display 号分配 |
| `internal/desktop/launch_windows.go` **(新)** | `//go:build windows`。CreateDesktop + tvnserver;RDP 会话作为备选 |
| `internal/desktop/launch_darwin.go` **(新)** | `//go:build darwin`。macOS VM 管理(Virtualization.framework) |
| `internal/server/server.go` | 加 `deskMgr`,注册 `desktop.*` RPC handler,WS `desktop.screencast.*` 分支 |
| `main.go` | 加 `desktopCmd()`(launch/exec/screenshot 等),镜像 `browserCmd()` |
| `internal/server/web/app.js` | 第三种 tab `'desktop'`,Canvas 复用,改发 `desktop.*` action |
| `go.mod` | 加 `github.com/mitchellh/go-vnc`(RFB 库) |

---

## 5. 风险与已知限制

| 风险 | 平台 | 缓解 |
|------|------|------|
| VNC 编码延迟(~30-60ms) | 全部 | 与现有 CDP screencast 同档,可接受 |
| 无 DWM 合成(Win CreateDesktop) | Windows | 仅影响 UWP/WinUI 应用;GDI 应用不受影响 |
| 文件对话框逃逸(Win CreateDesktop) | Windows | 文档记录;自动化测试可避免或改用 RDP 会话 |
| macOS VM 内存开销(4GB/VM) | macOS | 每 VM 内可跑多个 Xvnc 桌面(如果只测 Linux 应用) |
| macOS VM 许可证 | macOS | 需 Apple Silicon + macOS 12+,仅允许在 Apple 硬件上运行 |
| 组合键/Ctrl+Alt+Del | 全部 | RFB KeyEvent 是 keysym 级;系统级组合键记录在案 |

---

## 6. MVP 范围

**Phase 1 — Linux 原生(覆盖 SSH 场景,最简)**:
- Xvnc + fluxbox,VNC→Canvas,RFB 输入,`desktop.exec`
- CLI `go-orca desktop launch/exec/screenshot/kill`

**Phase 2 — Windows CreateDesktop**:
- `CreateDesktop` + tvnserver,接口与 Linux 一致
- 文档标注 DWM/Shell 缺失

**Phase 3 — Windows RDP 会话(完整原生)**:
- RDP 会话管理,完整桌面等效性
- Phase 2 的升级路径

**Phase 4 — macOS VM**:
- Virtualization.framework 管理 macOS VM + VNC
- 每 VM 内可起多个 VNC 桌面(如果测 Linux 应用)

**不做**:音频、多显示器、Wayland、剪贴板跨桌面同步。