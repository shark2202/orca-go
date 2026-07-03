# go-orca PRD

## 核心场景

AI 通过 CLI 控制终端 + 浏览器。人通过 GUI 监控。浏览器和终端按 project 组织，每个 project 支持多终端 + 多浏览器标签页。

## 架构

```
单 Go 二进制 = daemon + CLI + 内嵌 Web UI + CEF 嵌入窗口

AI Agent → CLI (Unix socket RPC) → daemon
                                  ├── 项目管理器 (JSON 持久化)
                                  ├── 终端管理器 (creack/pty)
                                  └── 浏览器管理器 (外部Chrome + chromedp)
                                        1 project = 1 Chrome 实例 → N tabs
                                        --user-data-dir 按 project 隔离

人 → go-orca gui → CEF 嵌入 Chromium 窗口 (需 -tags cef 构建)
  或 http://localhost:7777 → 任意浏览器 (CLI-only 构建也能用)
  ├── xterm.js ← WebSocket ← PTY 数据 (双向: 输入 + 输出)
  └── Canvas ← WebSocket ← CDP screencast (双向: 显示 + 鼠标/键盘)
```

## 两种构建模式

| 模式 | 构建 | CGO | GUI | 二进制 | 用途 |
|---|---|---|---|---|---|
| **CLI-only** (默认) | `go build` | ❌ | 无 (浏览器访问 HTTP) | 13MB | AI 控制, Docker 交叉编译全平台 |
| **CEF GUI** | `go build -tags cef` | ✅ | CEF 嵌入 Chromium | 13MB + CEF | 桌面使用, 原生窗口 |

**CLI-only**: 纯 Go, 零 CGO, `go build` 直接交叉编译 Linux/Windows/macOS。`gui` 命令报错提示需 CEF 构建。所有 CLI 功能 (serve/terminal/browser/project) 完整可用。

**CEF GUI**: CGo + CEF C API, Chromium 嵌入 go-orca 进程, 加载内嵌 Web UI。需 CEF framework (~300MB) + macOS .app bundle。

## 运行模式

| 模式 | 命令 | 窗口 | 浏览器 | 用途 |
|---|---|---|---|---|
| CEF GUI | `go-orca gui` (-tags cef) | CEF 嵌入 Chromium | 可见或 headless | 桌面使用 |
| Headless daemon | `go-orca serve` | 无 | 可见或 headless | 服务器、无显示器 |
| CLI 客户端 | `go-orca terminal/browser ...` | - | - | AI 或脚本控制 |
| Web UI | 任意浏览器 → `http://localhost:7777` | 浏览器 | 可见或 headless | 人监控 (CLI-only 构建也能用) |

浏览器 headless 由 project 配置决定：
```bash
go-orca browser launch --project p1              # 可见 Chrome
go-orca browser launch --project p1 --headless   # 无窗口 Chrome
```

## GUI 布局

```
┌──────────────┬───────────────────────────────────────┐
│ ⚙ 配置        │  [▶ term1] [▶ term2] [🌐 tab1] [🌐 tab2] │  ← 标签栏
├──────────────┼───────────────────────────────────────│
│ 项目          │                                       │
│ ▼ go-orca    │  ┌─────────────────────────────────┐   │
│   ▶ term1    │  │                                 │   │
│   ▶ term2    │  │   xterm.js  或  Canvas          │   │
│   🌐 tab1    │  │   (终端或浏览器 screencast)       │   │
│   🌐 tab2    │  │                                 │   │
│ ▶ my-app     │  │                                 │   │
│ ▶ web-proj   │  └─────────────────────────────────┘   │
│ + 新建项目    │  [URL 栏 — 仅浏览器标签可见]            │
└──────────────┴───────────────────────────────────────┘
   左侧栏              主区域
```

## 左侧栏设计

### 配置入口

点击 ⚙ 图标弹出配置面板（模态框）：

**全局配置：**
- HTTP/WebSocket 端口（默认 7777）
- 终端字体、字号、配色方案
- 默认 Shell
- 浏览器 headless 默认值

**项目管理（CRUD）：**

| 操作 | UI 交互 | RPC 方法 |
|---|---|---|
| 新建 | 点击 "+ 新建项目" → 输入名称 + cwd | `project.create` |
| 查看 | 左侧栏展开项目树 | `project.list` |
| 修改 | 右键项目 → 编辑（改名、改 cwd、改 headless） | `project.update` |
| 删除 | 右键项目 → 删除（联动关闭终端 + Chrome） | `project.delete` |

### 项目树

```
▼ go-orca                    ← 项目名（展开状态）
  ▶ term1  (8 char ID)       ← 终端标签，点击 → 主区域显示 xterm.js
  ▶ term2
  🌐 tab1  https://...        ← 浏览器标签，点击 → 主区域显示 Canvas
  🌐 tab2  https://...
▶ my-app                     ← 项目名（折叠状态）
▶ web-proj
```

每个项目节点支持：
- **单击**：展开/折叠子节点
- **双击**：在主区域打开该项目的第一个终端
- **右键菜单**：编辑、删除、新建终端、启动浏览器

项目内操作：
- **新建终端**：项目右键 → "新建终端"，调用 `terminal.create --project <name>`
- **启动浏览器**：项目右键 → "启动浏览器"，调用 `browser.launch --project <name>`
- **新建标签页**：浏览器节点右键 → "新建标签页"

### 数据模型

```go
// 持久化在 $GO_ORCA_HOME/projects.json
type Project struct {
    Name      string    `json:"name"`      // 唯一标识
    Cwd       string    `json:"cwd"`       // 默认工作目录
    Headless  bool      `json:"headless"`  // Chrome 是否无窗口
    CreatedAt time.Time `json:"createdAt"`
}
```

```go
// 运行时，终端 session 关联到 project
type Session struct {
    ID        string
    Project   string    // ← 所属项目
    Cwd       string
    // ... PTY 字段
}
```

## 主区域设计

### 标签栏

顶部水平标签栏，混合终端和浏览器标签：
```
[▶ term1] [▶ term2] [🌐 tab1] [🌐 tab2] [+]
```
- 每个标签显示类型图标 + 名称
- 点击切换主区域内容
- 右键关闭
- `[+]` 按钮新建当前类型的标签

### 终端面板 (xterm.js)

```
┌─────────────────────────────────────────┐
│ user@mac:~/go-orca $ ls                 │
│ README.md  main.go  internal/           │
│ user@mac:~/go-orca $ _                  │
└─────────────────────────────────────────┘
```

**数据流：**
```
用户键盘 → xterm.js onData → WebSocket {action:"input"} → PTY.Write
PTY.Read → ring buffer → WebSocket {type:"pty"} → xterm.js write
窗口 resize → xterm.js onResize → WebSocket {action:"resize"} → pty.Setsize
```

**能力：**
- ✅ ANSI 全色彩渲染（xterm.js）
- ✅ PTY resize → vim/htop/less 可用
- ✅ 输入走 WebSocket（<1ms 延迟）
- ✅ 滚动缓冲区
- ✅ 光标闪烁
- ✅ 多标签

**可替代：** Terminal.app、iTerm、conhost、PowerShell ISE、PuTTY（SSH 用 `ssh` 命令）

### 浏览器面板 (CDP Screencast → Canvas)

```
┌─────────────────────────────────────────┐
│ [https://example.com_______________] [→] │  ← URL 栏
├─────────────────────────────────────────┤
│                                         │
│  ┌───────────────────────────────────┐  │
│  │                                   │  │
│  │   Canvas (CDP screencast JPEG)    │  │
│  │   鼠标点击 → Input.dispatchMouse  │  │
│  │   键盘输入 → Input.insertText     │  │
│  │                                   │  │
│  └───────────────────────────────────┘  │
│                                         │
└─────────────────────────────────────────┘
```

**数据流：**
```
CDP Page.startScreencast → JPEG frames → WebSocket {type:"screencast"} → Canvas.drawImage
Canvas onClick → 计算 (x,y) → 缩放到页面坐标 → RPC browser.clickAt → Input.dispatchMouseEvent
Canvas onKeyDown → WebSocket {action:"browser.type"} → Input.insertText / dispatchKeyEvent
URL 栏 Enter → RPC browser.nav → chromedp.Navigate
```

**能力：**
- ✅ 实时画面（~30-60ms 延迟，CDP screencast JPEG）
- ✅ 鼠标点击转发（坐标缩放：canvas 尺寸 → 页面尺寸）
- ✅ 键盘输入转发
- ✅ URL 导航
- ✅ 多标签
- ⚠️ 非 DOM 嵌入（不能直接选中文本、拖拽），screencast 是图像流

**取舍理由：** go-orca 核心场景是 AI 控制。CDP 原生控制 + Chrome 真实指纹 > DOM 嵌入的零延迟。30-60ms 对人监控可接受。

## CEF 嵌入窗口

```go
// gui_cef.go — CEF C API + CGo 桥接 (//go:build cef)
func openWindow(url string, port int) error {
    cef.EnsureBundle()              // 创建 .app bundle + Helpers, re-exec
    go runDaemon(port)              // daemon 在 goroutine 跑
    waitForHTTP(url, 30)
    runtime.LockOSThread()          // CEF 要求主线程
    cef.Initialize(cef.BundlePaths())  // CEF 初始化
    cef.CreateBrowser(url, 1200, 800)  // 创建嵌入浏览器加载 Web UI
    cef.RunMessageLoop()            // 阻塞, CEF 消息循环
    return nil
}
```

CEF 窗口加载内嵌 Web UI (`http://localhost:PORT`)，与浏览器访问 HTTP 效果一致，但无需外部浏览器。

**CEF 桥接架构 (`internal/cef/`)：**

| 文件 | 行数 | 职责 |
|------|------|------|
| `bridge.c` | 151 | C bridge: 4-function refcounting, `on_before_command_line_processing`, `life_span_handler`, 8 exported functions |
| `cef.go` | 106 | Go API: ExecuteProcess, Initialize, CreateBrowser, RunMessageLoop, etc. |
| `bundle_darwin.go` | 172 | macOS: .app bundle 创建, Helper apps, CEF framework 路径解析 |
| `bundle_other.go` | 29 | Linux/Windows: stubs (待实现) |

**关键技术点：**
- **4-function fake refcounting**: `add_ref`, `release`, `has_one_ref`, `has_at_least_one_ref` (cefcapi 模式)
- **`on_before_command_line_processing`**: 注入 `--in-process-gpu` + `--no-sandbox`, GPU 代码跑主进程, 绕过 macOS Helper 代码签名
- **`life_span_handler.on_before_close`**: 窗口关闭 → `cef_quit_message_loop()`, 干净退出
- **`preInit` before cobra**: CEF 子进程 (`--type=gpu-process` 等) 在 cobra 解析前拦截, 调 `cef.ExecuteProcess()`
- **`EnsureBundle`**: 运行时创建 `.app` bundle + Helper apps + CEF framework 符号链接, 然后 re-exec

**CEF framework 路径解析：**
1. `CEF_DIR` 环境变量 → `$CEF_DIR/Chromium Embedded Framework.framework/`
2. `$GO_ORCA_HOME/cef/` → bundled CEF

## CLI 接口 (与 Orca 原版完全对齐)

```bash
# ── 运行模式 ──
go-orca serve                              # 启动 daemon（headless）
go-orca serve --port 8080
go-orca gui                                # CEF 窗口 + daemon (需 -tags cef)

# ── 项目管理 (go-orca 扩展, Orca 无此概念) ──
go-orca project create --name my-app --cwd /path [--headless]
go-orca project list
go-orca project update --name my-app [--cwd /new] [--headless]
go-orca project delete --name my-app

# ── 浏览器生命周期 (go-orca 扩展, Orca 无此概念) ──
go-orca browser launch --project p1 [--headless]   # 启动 Chrome
go-orca browser list                               # 列出浏览器实例
go-orca browser kill --project p1                  # 关闭 Chrome

# ── 终端 (与 Orca 对齐) ──
go-orca terminal create --project my-app [--cwd /path] [--title <name>] [--command <text>] [--focus]
go-orca terminal list [--project my-app] [--limit <n>]
go-orca terminal show --terminal <handle>
go-orca terminal read --terminal <handle> [--cursor <n>] [--limit <n>]
go-orca terminal send --terminal <handle> --text <text> [--enter] [--interrupt]
go-orca terminal wait --terminal <handle> --for exit|tui-idle [--timeout-ms <ms>]
go-orca terminal stop --terminal <handle>          # 也可 --project <name> 停该项目的全部
go-orca terminal rename --terminal <handle> --title <name>
go-orca terminal switch --terminal <handle>
go-orca terminal focus --terminal <handle>         # switch 别名
go-orca terminal close --terminal <handle>

# ── 浏览器 tab 管理 (与 Orca 对齐, 扁平结构) ──
go-orca tab create --project p1 --url "https://..."
go-orca tab list --project p1 [--json]
go-orca tab show --project p1 --page <id>
go-orca tab current --project p1
go-orca tab switch --project p1 --index <n>|--page <id>
go-orca tab close --project p1 --index <n>|--page <id>

# ── 浏览器交互 (与 Orca 对齐, 扁平顶层命令) ──
# 元素定位: --element <ref> 来自 snapshot, 如 @e3
go-orca snapshot --project p1                # 无障碍快照, 返回元素 ref 树
go-orca goto --project p1 --url "https://..."
go-orca click --project p1 --element @e3
go-orca fill --project p1 --element @e5 --value "hello"
go-orca type --project p1 --input "hello"    # 在当前焦点输入
go-orca select --project p1 --element @e6 --value "option"
go-orca hover --project p1 --element @e3
go-orca keypress --project p1 --key Enter
go-orca scroll --project p1 --direction up|down [--amount <px>]
go-orca back --project p1
go-orca forward --project p1
go-orca reload --project p1
go-orca screenshot --project p1 [--format png|jpeg]
go-orca eval --project p1 --expression "document.title"
go-orca wait --project p1 [--timeout <ms>]
go-orca check --project p1 --element @e3
go-orca uncheck --project p1 --element @e3
go-orca focus --project p1 --element @e3
go-orca clear --project p1 --element @e5
go-orca dblclick --project p1 --element @e3
go-orca drag --project p1 --from @e3 --to @e5
go-orca upload --project p1 --element @e3 --files <path,...>
go-orca scrollintoview --project p1 --element @e3
go-orca get --project p1 --element @e3 --what text|html|value|url|title
go-orca is --project p1 --element @e3 --what visible|enabled|checked
go-orca inserttext --project p1 --text "hello"  # 无键事件
go-orca find --project p1 --locator role|text|label --value <v>
go-orca highlight --project p1 --element @e3
go-orca download --project p1 --element @e3 --path <file>

# ── 鼠标 (与 Orca 对齐) ──
go-orca mouse move --project p1 --x <n> --y <n>
go-orca mouse down --project p1
go-orca mouse up --project p1
go-orca mouse wheel --project p1 --dy <n> [--dx <n>]

# ── profile 管理 (与 Orca 对齐) ──
go-orca tab profile list --project p1
go-orca tab profile create --project p1 --name <name>
go-orca tab profile delete --project p1 --profile <id>
go-orca tab profile set --project p1 --page <id> --profile <id>
go-orca tab profile show --project p1 --page <id>
go-orca tab profile use-default --project p1 --page <id>
go-orca tab profile clone --project p1 --page <id> --profile <id>

# ── 模拟 (与 Orca 对齐) ──
go-orca set device --project p1 --name "iPhone 12"
go-orca set offline --project p1 --state on|off
go-orca set headers --project p1 --headers '{"key":"val"}'
go-orca set credentials --project p1 --user <u> --pass <p>
go-orca set media --project p1 --color-scheme dark|light

# ── 剪贴板 (与 Orca 对齐) ──
go-orca clipboard read --project p1
go-orca clipboard write --project p1 --text "hello"

# ── 对话框 (与 Orca 对齐) ──
go-orca dialog accept --project p1 [--text "response"]
go-orca dialog dismiss --project p1

# ── 存储 (与 Orca 对齐) ──
go-orca storage local get --project p1 --key <k>
go-orca storage local set --project p1 --key <k> --value <v>
go-orca storage local clear --project p1
go-orca storage session get --project p1 --key <k>
go-orca storage session set --project p1 --key <k> --value <v>
go-orca storage session clear --project p1

# ── 原始透传 (与 Orca 对齐) ──
go-orca exec --project p1 --command "..."
```

## CLI 对齐说明 (go-orca vs Orca 原版)

### 命令重命名

| go-orca 当前 | → 对齐后 | Orca 原版 | 说明 |
|---|---|---|---|
| `terminal output` | `terminal read` | `terminal read` | 名字对齐 |
| `terminal kill` | `terminal stop` | `terminal stop` | 名字对齐 |
| `--session <id>` | `--terminal <handle>` | `--terminal <handle>` | flag 对齐 |
| `--tab <id>` | `--page <id>` | `--page <id>` / `--index <n>` | flag 对齐 |
| `--data <text>` | `--text <text> --enter --interrupt` | 同左 | flag 对齐 |
| `--selector <css>` | `--element <ref>` | `--element @e3` | 定位体系对齐 |
| `browser nav` | `goto` | `goto` | 扁平化 |
| `browser click` | `click` | `click` | 扁平化 |
| `browser type` | `type` / `fill` | `type` / `fill` | 扁平化, 拆分语义 |
| `browser eval` | `eval` | `eval` | 扁平化 |
| `browser screenshot` | `screenshot` | `screenshot` | 扁平化 |
| `browser tab create` | `tab create` | `tab create` | 扁平化 |

### 结构变更

- **浏览器交互命令**: 从 `browser <verb>` 嵌套 → 扁平顶层命令, 与 Orca 一致
- **tab 管理**: 从 `browser tab <verb>` → `tab <verb>` 顶层子命令组
- **保留 `browser` 命令组**: 仅 `browser launch/list/kill` — go-orca 扩展的生命周期管理, Orca 无此概念

### 新增命令 (go-orca 缺失, 需补全)

**终端 (6 个):**
- `terminal show` — 元数据 + 预览
- `terminal wait --for exit|tui-idle` — 等待条件
- `terminal rename --title` — 重命名
- `terminal switch/focus` — 切到前台 (GUI)
- `terminal close` — 关闭 pane/tab
- `terminal split --direction` — 分屏 (pane 概念, 可能不适用)

**浏览器 tab (4 个):**
- `tab show --page <id>`
- `tab current`
- `tab switch --index|--page`
- `tab close --index|--page`

**浏览器交互 (18 个):**
- `snapshot` — 无障碍快照, 返回元素 ref 树 (**核心**, 所有 `--element` 依赖此命令)
- `fill` — 清空 + 填充元素
- `select` — 下拉选择
- `hover` — 悬停
- `keypress --key` — 按键
- `scroll --direction --amount` — 滚动
- `back` / `forward` / `reload` — 导航
- `wait --timeout` — 等待页面空闲
- `check` / `uncheck` — 复选框
- `focus` — 聚焦元素
- `clear` — 清空输入
- `dblclick` — 双击
- `drag --from --to` — 拖拽
- `upload --files` — 上传文件
- `scrollintoview` — 滚动到可见
- `get --what` — 获取元素属性
- `is --what` — 检查元素状态
- `inserttext` — 无键事件插入文本
- `find --locator --value` — 按定位器查找
- `highlight` — 高亮元素
- `download --path` — 下载文件

**鼠标 (4 个):** `mouse move/down/up/wheel`

**profile (7 个):** `tab profile list/create/delete/set/show/use-default/clone`

**模拟 (5 个):** `set device/offline/headers/credentials/media`

**剪贴板 (2 个):** `clipboard read/write`

**对话框 (2 个):** `dialog accept/dismiss`

**存储 (6 个):** `storage local/session get/set/clear`

**透传 (1 个):** `exec --command`

### 核心差异 (不可对齐)

| 概念 | Orca | go-orca | 原因 |
|---|---|---|---|---|
| 作用域 | `--worktree <selector>` | `--project <name>` | go-orca 无 worktree, project 是等价物 |
| 浏览器生命周期 | 隐式 (Orca 启动即有) | 显式 `browser launch/kill` | go-orca 每 project 独立 Chrome |
| 元素 ref 来源 | `agent-browser` snapshot | `chromedp` accessibility tree | 底层不同, 接口一致 |
| `--project` flag | 无 (用 `--worktree`) | 有 | go-orca 扩展 |

### 实现优先级

1. **P0 (核心)**: 重命名现有命令 (`output`→`read`, `kill`→`stop`, `--session`→`--terminal`, `--tab`→`--page`, 扁平化浏览器命令)
2. **P0 (核心)**: `snapshot` — 所有 `--element` ref 的前提
3. **P1 (常用)**: `goto back forward reload keypress scroll wait fill select hover`
4. **P1 (常用)**: `tab show/current/switch/close`, `terminal show/wait/close/rename`
5. **P2 (补充)**: `mouse move/down/up/wheel`, `check/uncheck/focus/clear/dblclick/drag/upload/get/is/inserttext/find/highlight/download`
6. **P3 (低频)**: `tab profile`, `set device/offline/headers/credentials/media`, `clipboard`, `dialog`, `storage`, `exec`

## RPC 协议

Newline-JSON over Unix socket：

```json
{"id":1,"method":"terminal.send","params":{"session":"s1","data":"ls\n"}}
{"id":1,"result":{},"error":null}
```

WebSocket 协议（Web UI ↔ daemon）：
```json
// 客户端 → 服务端
{"action":"subscribe","session":"s1"}
{"action":"input","session":"s1","data":"<base64>"}
{"action":"resize","session":"s1","rows":24,"cols":80}
{"action":"screencast.start","project":"p1","tab":"t1"}
{"action":"screencast.stop","project":"p1","tab":"t1"}
{"action":"browser.click","project":"p1","tab":"t1","x":100,"y":200}
{"action":"browser.type","project":"p1","tab":"t1","text":"hello"}

// 服务端 → 客户端
{"type":"pty","session":"s1","data":"<base64>"}
{"type":"screencast","project":"p1","tab":"t1","data":"<base64 JPEG>"}
```

## 项目隔离

```go
// 项目持久化
$GO_ORCA_HOME/projects.json → [{name, cwd, headless, createdAt}]

// 终端：每个 PTY 独立进程，关联 project，cwd 隔离
pty.Start(&cmd{Dir: project.Cwd})

// 浏览器：每个 project 一个 Chrome 实例，多 tab
chrome --user-data-dir=$GO_ORCA_HOME/browser/{project}/
// tab = chromedp.NewContext(browserCtx) → 同一 Chrome 窗口的新标签页
```

## $GO_ORCA_HOME 目录结构

```
$GO_ORCA_HOME/ (或 ~/.go-orca/)
├── projects.json              # 项目列表（CRUD 持久化）
├── run/
│   └── go-orca.sock           # daemon Unix socket
├── browser/
│   ├── go-orca/               # project "go-orca" 的 Chrome 数据
│   │   ├── SingletonLock
│   │   ├── Cookies
│   │   └── ...
│   └── my-app/                # project "my-app" 的 Chrome 数据
└── cef/                       # CEF framework (-tags cef 模式)
    └── Chromium Embedded Framework.framework/
```

## 终端模拟器能力

| 能力 | 支持 | 说明 |
|---|---|---|
| PTY 管理 | ✅ | creack/pty |
| ANSI 渲染 | ✅ | xterm.js 全色彩 |
| 键盘输入 | ✅ | WebSocket 直传 (<1ms) |
| PTY resize | ✅ | pty.Setsize → vim/htop/less 可用 |
| 滚动缓冲 | ✅ | xterm.js 内置 |
| 多标签 | ✅ | |
| 全屏 TUI | ✅ | vim/htop/less/top/emacs |
| 原生窗口 | ✅ | CEF 嵌入 (-tags cef) |
| SSH | ⚠️ | 用 `ssh` 命令跑在终端里 |
| 主题/配色 | 🔜 | xterm.js 支持，待加配置 |
| 复制粘贴 | 🔜 | xterm.js 支持，待绑快捷键 |

**可替代：** Terminal.app、iTerm2、conhost、PowerShell ISE、PuTTY

## 浏览器能力

| 能力 | 可见 Chrome | Headless Chrome | 说明 |
|---|---|---|---|
| Chrome 窗口 | ✅ 可见 | ✅ 无窗口 | `--headless` flag |
| 多标签 | ✅ | ✅ | 1 project = 1 Chrome = N tabs |
| 项目隔离 | ✅ | ✅ | `--user-data-dir` per project |
| 实时画面 | ✅ Canvas | ✅ Canvas | CDP Page.startScreencast |
| 鼠标点击 | ✅ 转发 | ✅ 转发 | Input.dispatchMouseEvent |
| 键盘输入 | ✅ 转发 | ✅ 转发 | Input.insertText |
| URL 导航 | ✅ | ✅ | chromedp.Navigate |
| CSS 选择器 | ✅ | ✅ | click/type by selector |
| 截图 | ✅ | ✅ | chromedp.CaptureScreenshot |
| JS 执行 | ✅ | ✅ | chromedp.Evaluate |
| 反检测 | ✅ Chrome 指纹 | ✅ Chrome 指纹 | |
| 文本选中 | ❌ | ❌ | screencast 是图像流 |

## 模块

| 模块 | 技术 | 职责 |
|---|---|---|
| daemon | net.Listen(unix) + goroutine | RPC server，管 PTY + Chrome + 项目 |
| CLI | cobra | `serve`/`gui` 启动，其余子命令发 RPC |
| 项目管理 | JSON 文件 + sync.Mutex | CRUD，持久化在 projects.json |
| 终端 | creack/pty | 每 session 独立 PTY，关联 project |
| 浏览器 | 外部 Chrome + chromedp | project 隔离，多 tab，CDP screencast |
| Web UI | embed.FS + net/http + WebSocket | xterm.js + Canvas + 项目树 |
| CEF 窗口 | CEF C API + CGo | 嵌入 Chromium 加载 Web UI (-tags cef) |

## 目录结构

```
go-orca/
├── main.go                   455  CLI 入口 + cobra 命令
├── gui.go                     21  GUI 命令入口
├── gui_default.go             10  no-op openWindow (//go:build !cef)
├── gui_cef.go                 44  CEF 嵌入窗口 (//go:build cef)
├── preinit_cef.go             19  CEF 子进程检测 (//go:build cef)
├── Dockerfile                      Docker 交叉编译 (CLI-only, 全平台)
├── Makefile                        构建目标
├── build-cef.sh                    CEF 构建脚本
├── go.mod / go.sum                依赖
├── PRD.md                          本文档
├── docs/
│   └── virtual-desktop-research.md  虚拟桌面调研
├── internal/
│   ├── browser/
│   │   └── manager.go        353  chromedp 浏览器管理
│   ├── terminal/
│   │   └── manager.go        168  creack/pty 终端管理
│   ├── project/
│   │   └── store.go          114  JSON 持久化, CRUD
│   ├── paths/
│   │   └── paths.go           17  $GO_ORCA_HOME 路径集中
│   ├── rpc/
│   │   ├── protocol.go        18  命令定义
│   │   └── transport.go      121  Unix socket RPC 传输
│   ├── server/
│   │   ├── server.go         390  HTTP + WebSocket 服务
│   │   ├── embed.go            6  嵌入静态文件
│   │   └── web/
│   │       ├── index.html    112  侧边栏 + 终端 + 浏览器布局
│   │       └── app.js        439  xterm.js + Canvas + WebSocket
│   └── cef/                        CEF C API 桥接 (//go:build cef)
│       ├── README.md               CEF 集成说明
│       ├── bridge.c          151  C bridge (cefcapi 模式)
│       ├── cef.go            106  CGo Go API
│       ├── bundle_darwin.go  172  macOS .app bundle + Helpers
│       └── bundle_other.go    29  Linux/Windows stubs
└── energy-poc/                    🗑️ 废弃实验, 可删
```

**总计:** ~1700 行 Go, 151 行 C, 551 行前端

## 不做

- ❌ Electron — 150MB+，screencast + CEF 够用
- ❌ webview/WebView2/WKWebView 做 GUI — CEF 更强（嵌入 Chromium，一致渲染）
- ❌ Wails — CEF + CGo 更直接
- ❌ SSH 客户端 — 用 `ssh` 命令
- ❌ Energy framework — 半封闭生态，无公开兼容 libenergy dylib

## 依赖

### Go 依赖 (CLI-only, 纯 Go)
- `github.com/creack/pty` — PTY
- `github.com/chromedp/chromedp` — CDP
- `github.com/chromedp/cdproto/page` — screencast
- `github.com/chromedp/cdproto/input` — 鼠标/键盘事件转发
- `github.com/spf13/cobra` — CLI
- `github.com/gorilla/websocket` — WebSocket
- `github.com/google/uuid` — session/tab ID

### CEF 依赖 (-tags cef)
- CEF C API headers (`include/capi/cef_*.h`)
- CEF framework (`Chromium Embedded Framework.framework`)
- 从 `cef-builds.spotifycdn.com` 下载

## 构建

### CLI-only (默认, 纯 Go, 全平台)

```bash
# 本机构建
go build -o go-orca .

# 交叉编译 (无需 Docker, 纯 Go)
CGO_ENABLED=0 GOOS=linux   GOARCH=amd64 go build -o go-orca-linux-amd64 .
CGO_ENABLED=0 GOOS=linux   GOARCH=arm64 go build -o go-orca-linux-arm64 .
CGO_ENABLED=0 GOOS=windows GOARCH=amd64 go build -o go-orca-windows-amd64.exe .
CGO_ENABLED=0 GOOS=darwin  GOARCH=amd64 go build -o go-orca-darwin-amd64 .
CGO_ENABLED=0 GOOS=darwin  GOARCH=arm64 go build -o go-orca-darwin-arm64 .

# 或 Docker 一键全平台
docker build -t go-orca-builder .
docker create --name extract go-orca-builder
docker cp extract:/dist ./dist && docker rm extract
```

### CEF GUI (嵌入 Chromium)

```bash
# 下载 CEF binary (以 CEF 118 为例)
# https://cef-builds.spotifycdn.com/index.html

export CEF_DIR=/path/to/cef_binary_118.../Release
export CGO_CFLAGS="-I$CEF_DIR/../include"
export CGO_LDFLAGS="-L$CEF_DIR -lcef"
export CGO_ENABLED=1
go build -tags cef -o go-orca-cef .

# 运行时需要 CEF framework
export CEF_DIR=/path/to/cef/Release
./go-orca-cef gui
# → 自动创建 .app bundle + Helpers + 复制 CEF framework
# → re-exec from bundle
# → CEF init + daemon + 嵌入浏览器窗口
```

### Docker 交叉编译 (CLI-only)

```dockerfile
FROM docker.1ms.run/golang:1.26-alpine AS builder
ENV GOPROXY=https://goproxy.cn,direct
# ... 见 Dockerfile
```

Docker 镜像源: `docker.1ms.run` (不依赖 Docker Hub)
Go 模块代理: `goproxy.cn` (不依赖 proxy.golang.org)

输出 5 个零依赖二进制:
- `go-orca-linux-amd64` (13M, ELF x86-64)
- `go-orca-linux-arm64` (12M, ELF aarch64)
- `go-orca-windows-amd64.exe` (13M, PE32+ x86-64)
- `go-orca-darwin-amd64` (13M, Mach-O x86_64)
- `go-orca-darwin-arm64` (12M, Mach-O arm64)

## 路线图

### ✅ 已完成
- [x] daemon + CLI + Unix socket RPC
- [x] 终端管理 (PTY, xterm.js, WebSocket, resize)
- [x] 浏览器管理 (chromedp, 多 tab, project 隔离)
- [x] 项目 CRUD (JSON 持久化)
- [x] Web UI (侧边栏 + 终端 + 浏览器 Canvas)
- [x] CDP screencast → Canvas (鼠标/键盘转发)
- [x] CEF 嵌入 Chromium (CGo 桥接, `--in-process-gpu`, 窗口验证)
- [x] Docker 交叉编译 (CLI-only, 5 平台, docker.1ms.run 镜像源)

### 🔜 待做

**CLI 对齐 (见 §CLI 对齐说明):**
- [ ] **P0**: 重命名 (`output`→`read`, `kill`→`stop`, `--session`→`--terminal`, `--tab`→`--page`, `send --data`→`send --text --enter`)
- [ ] **P0**: 浏览器命令扁平化 (`browser nav`→`goto`, `browser click`→`click`, 等)
- [ ] **P0**: `snapshot` 命令 (无障碍快照, `--element` ref 的前提)
- [ ] **P1**: `goto back forward reload keypress scroll wait fill select hover`
- [ ] **P1**: `tab show/current/switch/close`, `terminal show/wait/close/rename`
- [ ] **P2**: `mouse move/down/up/wheel`, `check/uncheck/focus/clear/dblclick/drag/upload/get/is/inserttext/find/highlight/download`
- [ ] **P3**: `tab profile`, `set device/offline/headers/credentials/media`, `clipboard`, `dialog`, `storage`, `exec`

**其他:**
- [ ] CEF Linux/Windows 支持 (`bundle_other.go` 实现)
- [ ] CEF 窗口关闭 → 干净退出 (life_span_handler 已实现, 待验证)
- [ ] 终端 session 持久化 (跨 daemon 重启恢复)
- [ ] 终端主题/配色配置
- [ ] 复制粘贴快捷键
- [ ] `main.go` 拆分 (455 行 → 按子命令拆文件)
- [ ] `server.go` 拆分 (390 行 → 按 handler 拆文件)
- [ ] `app.js` 模块化 (439 行 → 按功能拆模块)
- [ ] README.md
