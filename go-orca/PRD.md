# orca PRD

## 核心场景

AI 通过 CLI 控制**终端 + 浏览器 + 桌面 GUI**。人通过原生 GUI 监控。浏览器、终端、虚拟桌面按 project 组织，每个 project 支持多终端 + 多浏览器标签页 + 多虚拟桌面会话。

**虚拟桌面用途：** 在隔离的桌面环境中跑原生 GUI 自动化测试。被测应用看到真实 OS 桌面环境，渲染/输入/焦点/窗口管理行为与真实桌面一致，否则自动化测试结果无效。

**computer-use 定位：** 语义级桌面 GUI 自动化——通过无障碍树（UI Automation / AT-SPI / AX API）枚举元素、获取应用状态快照、执行 click/type/set-value/drag/scroll 等操作。组合虚拟桌面（隔离） + computer-use（语义自动化）构成完整 GUI 自动化测试工作台。

## 技术选型

| 维度 | 选择 | 理由 |
|---|---|---|
| 语言 | Rust | 系统级 GUI 场景，Go 缺乏成熟的跨平台原生 GUI 栈 |
| GUI 框架 | wxWidgets via wxdragon | MIT/Apache-2.0 双授权，无 Qt 的 LGPL 合规风险 |
| 终端渲染 | 原生自绘（参考 herdr） | 真实 PTY + ANSI 字符网格，非 xterm.js 模拟；herdr 13k+ stars 验证了路线 |
| 浏览器嵌入 | tauri-apps/cef-rs | Tauri 官方 CEF 绑定，生产级，全平台 |
| 浏览器自动化 | chromiumoxide | Rust 版 chromedp，CDP 协议控制 |
| 桌面 GUI 自动化 | 平台原生无障碍 API | Windows: IUIAutomation / Linux: AT-SPI / macOS: CoreFoundation AX |
| CLI | clap | Rust 生态标准 |

## 不做

- ❌ Go — 跨平台原生 GUI 生态不成熟
- ❌ Qt — 国内 LGPL 合规风险真实存在
- ❌ xterm.js + Canvas — 非原生终端，Web 渲染延迟高于原生
- ❌ Electron — 150MB+，不需要
- ❌ CEF 作为顶层窗口宿主 — CEF 应嵌入标签页，不是反过来

## 架构

```
┌──────────────────────────────────────────────────────────┐
│ wxdragon 原生 GUI 主窗口                                   │
│                                                          │
│ ┌────────┬──────────────────────────────────────────────┐ │
│ │ ⚙ 配置  │  [▶ term1] [▶ term2] [🌐 tab1] [🖥 desk1] [+]  │ │
│ ├────────┼──────────────────────────────────────────────┤ │
│ │ 项目树  │                                              │ │
│ │        │  ┌──────────────────────────────────────┐    │ │
│ │        │  │  term1: ANSI 字符网格 (原生自绘)       │    │ │
│ │        │  │  或                                    │    │ │
│ │        │  │  tab1: CEF 嵌入 Chromium (SetAsChild)  │    │ │
│ │        │  │  或                                    │    │ │
│ │        │  │  desk1: 虚拟桌面 screencast (Canvas)    │    │ │
│ │        │  └──────────────────────────────────────┘    │ │
│ └────────┴──────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────┘

后端 daemon (独立进程，tokio 异步运行时):
  AI Agent → CLI (Unix socket RPC) → daemon
                                      ├── 项目管理器 (JSON 持久化)
                                      ├── 终端管理器 (portable-pty)
                                      ├── 浏览器管理器 (外部 Chrome + chromiumoxide)
                                      │     1 project = 1 Chrome 实例 → N tabs
                                      │     --user-data-dir 按 project 隔离
                                      └── 桌面管理器 (平台特定 launch + VNC/screenshot)
                                            Linux:   Xvnc
                                            Windows: RDP session + Agent 子进程
                                            macOS:   Virtualization.framework VM
                                            
                                            Agent 子进程 (Windows/Linux, 运行在虚拟桌面内):
                                              ├── 屏幕截图 (BitBlt / X11 / CGWindowList)
                                              ├── 无障碍树 (UI Automation / AT-SPI / AX API)
                                              ├── 输入注入 (SendInput / xdotool / CGEvent)
                                              └── IPC (named pipe / unix socket)
```

## 构建模式

单一构建模式，始终包含 GUI 依赖：

| 模式 | 构建 | GUI | 二进制大小 | 用途 |
|---|---|---|---|---|
| **Desktop** (唯一) | `cargo build --release` | wxdragon 原生窗口 + CEF 子嵌入 | ~15MB + wxWidgets + CEF | 桌面使用、AI 控制、服务器 |

**统一构建**：wxdragon 主窗口 + 终端原生自绘 + 浏览器 CEF 子嵌入 + 虚拟桌面 screencast。所有功能完整，无 feature flag 切换。

**无显示环境（SSH/服务器）**：`orca serve` 启动 daemon 不开窗口（wxdragon 延迟初始化），AI 通过 CLI 或 Unix socket 控制。GUI 窗口在 `orca gui` 时才创建。

## 运行模式

| 模式 | 命令 | 窗口 | 用途 |
|---|---|---|---|
| GUI | `orca gui` | wxdragon 原生窗口 | 桌面使用，人在一个窗口监控 |
| Daemon-only | `orca serve` | 无（GUI 依赖已编译，不创建窗口） | SSH、服务器、无显示器环境 |
| CLI 客户端 | `orca terminal/browser/desktop/computer ...` | - | AI 或脚本控制，连运行中的 daemon |

## GUI 布局

```
┌──────────────┬───────────────────────────────────────┐
│ ⚙ 配置        │  [▶ term1] [▶ term2] [🌐 tab1] [🌐 tab2] │  ← 标签栏 (wxNotebook)
├──────────────┼───────────────────────────────────────│
│ 项目          │                                       │
│ ▼ orca       │  ┌─────────────────────────────────┐   │
│   ▶ term1    │  │                                 │   │
│   ▶ term2    │  │   原生终端 或 CEF 嵌入浏览器       │   │
│   🌐 tab1    │  │   (按标签类型切换渲染)             │   │
│   🌐 tab2    │  │                                 │   │
│ ▶ my-app     │  │                                 │   │
│ ▶ web-proj   │  └─────────────────────────────────┘   │
│ + 新建项目    │  [URL 栏 — 仅浏览器标签可见]            │
└──────────────┴───────────────────────────────────────┘
   左侧栏              主区域
   (wxTreeCtrl)     (wxNotebook)
```

## 左侧栏设计

### 配置入口

点击 ⚙ 图标弹出配置面板（模态框），使用 wxEntry + wxDialog：

**全局配置：**
- 终端字体、字号、配色方案
- 默认 Shell
- 浏览器 headless 默认值

**项目管理（CRUD）：**

| 操作 | UI 交互 | RPC 方法 |
|---|---|---|
| 新建 | 点击 "+ 新建项目" → 输入名称 + cwd | `project.create` |
| 查看 | 左侧栏展开项目树 | `project.list` |
| 修改 | 右键项目 → 编辑 | `project.update` |
| 删除 | 右键项目 → 删除（联动关闭终端 + Chrome） | `project.delete` |

### 项目树

```
▼ orca                       ← 项目名（展开状态）
  ▶ term1  (8 char ID)       ← 终端标签，点击 → 主区域显示原生终端
  ▶ term2
  🌐 tab1  https://...        ← 浏览器标签，点击 → 主区域显示 CEF
  🌐 tab2  https://...
▶ my-app                     ← 项目名（折叠状态）
▶ web-proj
```

每个项目节点支持：
- **单击**：展开/折叠子节点
- **双击**：在主区域打开该项目的第一个终端
- **右键菜单**：编辑、删除、新建终端、启动浏览器

## 数据模型

```rust
// 持久化在 $ORCA_HOME/projects.json
struct Project {
    name: String,           // 唯一标识
    cwd: String,            // 默认工作目录
    headless: bool,         // Chrome 是否无窗口
    created_at: chrono::DateTime<chrono::Utc>,
}

// 运行时 session
struct TerminalSession {
    id: String,
    project: String,        // 所属项目
    cwd: String,
    title: String,
    // PTY 字段由 portable-pty 管理
}

// ── 会话持久化 (daemon 重启恢复) ──
// 持久化在 $ORCA_HOME/sessions.json
struct SessionState {
    terminals: Vec<TerminalRef>,   // 活跃终端 (id + project + cwd + title)
    browsers: Vec<BrowserRef>,     // 活跃浏览器 (project + url + headless)
    desktops: Vec<DesktopRef>,     // 活跃桌面 (id + project + type + status)
}

struct TerminalRef { id: String, project: String, cwd: String, title: String }
struct BrowserRef  { project: String, url: String, headless: bool }
struct DesktopRef  { id: String, project: String, r#type: String, status: String }

// ── 操作历史 (computer-use 动作链 + 测试结果) ──
// 持久化在 $ORCA_HOME/history/<desktop_id>/<timestamp>.jsonl
struct ActionRecord {
    timestamp: chrono::DateTime<chrono::Utc>,
    action: String,          // "click" / "set-value" / "get-app-state" ...
    app: String,
    element_index: Option<u32>,
    params: serde_json::Value,
    result: serde_json::Value,   // 动作返回的 app-state 快照摘要
    screenshot_path: Option<String>,  // 截图文件路径 (不内联 base64)
}
```

## 主区域设计

### 标签栏

顶部水平 wxNotebook 标签栏，混合终端和浏览器标签：
```
[▶ term1] [▶ term2] [🌐 tab1] [🌐 tab2] [+]
```
- 每个标签显示类型图标 + 名称
- 点击切换主区域内容
- 右键关闭
- `[+]` 按钮新建当前项目类型的标签

### 终端面板（原生自绘）

```
┌─────────────────────────────────────────┐
│ user@mac:~/orca $ ls                     │
│ README.md  main.rs  src/                │
│ user@mac:~/orca $ _                      │
└─────────────────────────────────────────┘
```

**数据流：**
```
用户键盘 → wxKeyEvent → PTY stdin.Write
PTY stdout.Read → vte Parser → 字符网格缓冲区 → DeviceContext 绘制
窗口 resize → 重新计算 cols/rows → PTY.set_size → 重绘网格
```

**技术栈（参考 herdr）：**
- `portable-pty` — 跨平台 PTY 管理（WezTerm 团队出品）
- `vte` — ANSI/VT100 解析器（GNOME VTE 移植）
- 字符网格缓冲区 — 自维护，每格存 char + fg/bg color + attrs
- `wxdragon::dc::DeviceContext` — 原生 GUI 绘制文字（选字体 → DrawText → 逐格渲染）
- 滚动缓冲区 — 环形缓冲区，保留 10,000 行历史

**能力：**
- ✅ 真实 PTY，无中间层
- ✅ 全屏 TUI 完美支持（vim/htop/less/emacs）
- ✅ 零延迟输入（直写 PTY stdin）
- ✅ PTY resize 自动适应
- ✅ 24bit 真彩色
- ✅ 滚动缓冲区
- ✅ 鼠标事件可直达终端内程序（需应用支持）

### 浏览器面板（CEF 嵌入）

```
┌─────────────────────────────────────────┐
│ [https://example.com_______________] [→] │  ← URL 栏 (wxTextCtrl)
├─────────────────────────────────────────┤
│                                         │
│  ┌───────────────────────────────────┐  │
│  │  CEF Chromium (SetAsChild)         │  │
│  │  真实 DOM 渲染，非 screencast       │  │
│  │  完整交互: 点击/键盘/滚动/拖拽       │  │
│  └───────────────────────────────────┘  │
│                                         │
└─────────────────────────────────────────┘
```

**CEF 嵌入架构 (`src/cef/`)：**

```rust
// 使用 tauri-apps/cef-rs
// wxdragon 提供原生 window handle → CEF SetAsChild
use cef::{CefBrowser, CefSettings};
use wxdragon::window::Window;

fn embed_cef_tab(parent: &Window, rect: Rect) -> CefBrowser {
    let settings = CefSettings::default();
    let hwnd = parent.get_handle(); // 平台 HWND / NSView / X11 Window
    let browser = CefBrowser::create_child(hwnd, settings, "about:blank");
    browser.set_bounds(rect);
    browser
}
```

**关键技术点：**
- **CEF 作为标签页子控件**，不是顶层窗口宿主
- **wxdragon wxNotebook 标签切换** → 显示/隐藏 CEF 实例
- **多标签 → 多 CEF browser 实例**，共享 CEF 进程
- **tauri-apps/cef-rs** 提供 `build.rs` 自动下载 CEF 二进制、`bundle-cef-app` 打包工具

**能力：**
- ✅ 真实 DOM 嵌入，非图像流
- ✅ 完整用户交互（文本选中、拖拽、右键菜单）
- ✅ chrome-extension API 可用（隐私/权限控制）
- ✅ 鼠标/键盘直达（零转发开销）
- ✅ URL 导航、前进/后退
- ✅ 多标签
- ⚠️ CEF 依赖 ~500MB 磁盘空间

**与 Go 版差异：** CEF 嵌入替代了 CDP screencast + Canvas 方案。不再需要 JPEG 帧传输和坐标反算。这是原生 GUI 架构带来的根本性改进。

## CEF 进程管理

tauri-apps/cef-rs 提供的进程模型：

```
主进程 (orca)
  ├── wxDragon GUI 线程 (wxEntry 消息循环)
  ├── CEF 浏览器进程 (Chromium 主进程)
  │     ├── GPU 进程
  │     ├── 渲染进程 × N (每 browser 实例一个)
  │     └── 网络进程
  └── tokio 运行时 (daemon 后台任务)
```

- **单例 CEF**：整个 orca 进程一个 CEF 主进程，所有标签共享
- **browser 实例隔离**：每个项目各自 browser context，user-data-dir 隔离
- **进程生命周期**：子进程自动跟随主进程，`cef-rs` 管理

## CLI 接口（与 Orca 原版完全对齐）

```bash
# ── 运行模式 ──
orca serve                              # 启动 daemon（不开窗口，GUI 延迟初始化）
orca serve --port 8080
orca gui                                # GUI 原生窗口

# ── 项目管理 (orca 扩展) ──
orca project create --name my-app --cwd /path [--headless]
orca project list
orca project update --name my-app [--cwd /new] [--headless]
orca project delete --name my-app

# ── 浏览器生命周期 (orca 扩展) ──
orca browser launch --project p1 [--headless]
orca browser list
orca browser kill --project p1

# ── 终端 (与 Orca 对齐) ──
orca terminal create --project my-app [--cwd /path] [--title <name>] [--command <text>] [--focus]
orca terminal list [--project my-app] [--limit <n>]
orca terminal show --terminal <handle>
orca terminal read --terminal <handle> [--cursor <n>] [--limit <n>]
orca terminal send --terminal <handle> --text <text> [--enter] [--interrupt]
orca terminal wait --terminal <handle> --for exit|tui-idle [--timeout-ms <ms>]
orca terminal stop --terminal <handle>
orca terminal rename --terminal <handle> --title <name>
orca terminal switch --terminal <handle>
orca terminal focus --terminal <handle>
orca terminal close --terminal <handle>

# ── 浏览器 tab 管理 ──
orca tab create --project p1 --url "https://..."
orca tab list --project p1 [--json]
orca tab show --project p1 --page <id>
orca tab current --project p1
orca tab switch --project p1 --index <n>|--page <id>
orca tab close --project p1 --index <n>|--page <id>

# ── 浏览器交互 (扁平顶层命令) ──
# 元素定位: --element <ref> 来自 snapshot
orca snapshot --project p1
orca goto --project p1 --url "https://..."
orca click --project p1 --element @e3
orca fill --project p1 --element @e5 --value "hello"
orca type --project p1 --input "hello"
orca select --project p1 --element @e6 --value "option"
orca hover --project p1 --element @e3
orca keypress --project p1 --key Enter
orca scroll --project p1 --direction up|down [--amount <px>]
orca back --project p1
orca forward --project p1
orca reload --project p1
orca screenshot --project p1 [--format png|jpeg]
orca eval --project p1 --expression "document.title"
orca wait --project p1 [--timeout <ms>]
orca check --project p1 --element @e3
orca uncheck --project p1 --element @e3
orca focus --project p1 --element @e3
orca clear --project p1 --element @e5
orca dblclick --project p1 --element @e3
orca drag --project p1 --from @e3 --to @e5
orca upload --project p1 --element @e3 --files <path,...>
orca scrollintoview --project p1 --element @e3
orca get --project p1 --element @e3 --what text|html|value|url|title
orca is --project p1 --element @e3 --what visible|enabled|checked
orca inserttext --project p1 --text "hello"
orca find --project p1 --locator role|text|label --value <v>
orca highlight --project p1 --element @e3
orca download --project p1 --element @e3 --path <file>

# ── 鼠标 ──
orca mouse move --project p1 --x <n> --y <n>
orca mouse down --project p1
orca mouse up --project p1
orca mouse wheel --project p1 --dy <n> [--dx <n>]

# ── profile 管理 ──
orca tab profile list --project p1
orca tab profile create --project p1 --name <name>
orca tab profile delete --project p1 --profile <id>
orca tab profile set --project p1 --page <id> --profile <id>
orca tab profile show --project p1 --page <id>
orca tab profile use-default --project p1 --page <id>
orca tab profile clone --project p1 --page <id> --profile <id>

# ── 模拟 ──
orca set device --project p1 --name "iPhone 12"
orca set offline --project p1 --state on|off
orca set headers --project p1 --headers '{"key":"val"}'
orca set credentials --project p1 --user <u> --pass <p>
orca set media --project p1 --color-scheme dark|light

# ── 剪贴板 ──
orca clipboard read --project p1
orca clipboard write --project p1 --text "hello"

# ── 对话框 ──
orca dialog accept --project p1 [--text "response"]
orca dialog dismiss --project p1

# ── 存储 ──
orca storage local get --project p1 --key <k>
orca storage local set --project p1 --key <k> --value <v>
orca storage local clear --project p1
orca storage session get --project p1 --key <k>
orca storage session set --project p1 --key <k> --value <v>
orca storage session clear --project p1

# ── computer-use 桌面 GUI 自动化 ──
orca computer list-apps --desktop <id> [--json]
orca computer list-windows --desktop <id> --app <app> [--json]
orca computer get-app-state --desktop <id> --app <app> [--restore-window] [--no-screenshot] [--json]
orca computer click --desktop <id> --app <app> --element-index <n> [--json]
orca computer click --desktop <id> --app <app> --x <x> --y <y> [--json]
orca computer type-text --desktop <id> --app <app> --text <text> [--json]
orca computer press-key --desktop <id> --app <app> --key <key> [--json]
orca computer hotkey --desktop <id> --app <app> --key <mod+key> [--json]
orca computer scroll --desktop <id> --app <app> (--element-index <n> | --x <x> --y <y>) --direction up|down [--json]
orca computer drag --desktop <id> --app <app> --from-element-index <n> --to-element-index <n> [--json]
orca computer drag --desktop <id> --app <app> --from-x <x> --from-y <y> --to-x <x> --to-y <y> [--json]
orca computer set-value --desktop <id> --app <app> --element-index <n> --value <text> [--json]
orca computer perform-secondary-action --desktop <id> --app <app> --element-index <n> --action <name> [--json]
orca computer paste-text --desktop <id> --app <app> --text <text> [--json]
orca computer capabilities --json
orca computer permissions --json
# ── computer-use 断言（对齐 browser is） ──
orca computer is --desktop <id> --app <app> --element-index <n> --what visible|enabled|focused|checked [--json]
orca computer get --desktop <id> --app <app> --element-index <n> --what name|value|text|rect [--json]

# ── 虚拟桌面会话管理 ──
orca desktop create --project <name> [--json]
orca desktop list [--json]
orca desktop start --desktop <id> [--json]
orca desktop stop --desktop <id> [--json]
orca desktop screenshot --desktop <id> [--format png|jpeg] [--json]
orca desktop exec --desktop <id> --command <cmd> [--json]
orca desktop kill --desktop <id> [--json]

# ── 原始透传 ──
orca exec --project p1 --command "..."
```

## RPC 协议

Newline-JSON over Unix socket（domain socket）：

```json
{"id":1,"method":"terminal.send","params":{"session":"s1","text":"ls\n","enter":true}}
{"id":1,"result":{},"error":null}
```

CLI 客户端通过 domain socket 连接 daemon，所有命令转为 RPC 调用。总共三组 RPC 方法：

| 组 | 方法前缀 | 示例 |
|---|---|---|
| 终端 | `terminal.*` | `terminal.create` / `send` / `read` / `stop` |
| 浏览器 | `browser.*` / `tab.*` / `snapshot.*` | `browser.launch` / `tab.create` / `snapshot` / `goto` / `click` |
| computer-use | `desktop.*` / `computer.*` | `desktop.create` / `start` / `computer.get-app-state` / `click` |

## 项目隔离

```
// 项目持久化
$ORCA_HOME/projects.json → [{name, cwd, headless, created_at}]

// 终端：每个 PTY 独立进程，关联 project，cwd 隔离
portable_pty::Pty::spawn(cwd: project.cwd)

// 浏览器：每个 project 一个 Chrome 实例，多 tab
$ORCA_HOME/browser/{project}/

// CEF：每个 browser 实例绑定对应 project 的 user-data-dir
// tab 切换 = 切换哪个 browser 实例可见
```

## $ORCA_HOME 目录结构

```
$ORCA_HOME/ (或 ~/.orca/)
├── projects.json              # 项目列表持久化
├── run/
│   └── orca.sock              # daemon domain socket
├── browser/
│   ├── orca/                  # project "orca" 的 Chrome 数据
│   └── my-app/                # project "my-app" 的 Chrome 数据
├── cef/                       # tauri-apps/cef-rs 管理的 CEF 二进制
│   └── (build.rs 自动下载)
├── desktops/                  # 虚拟桌面会话元数据
│   ├── desk_001.json          # 桌面配置 (RDP/VNC 连接参数)
│   └── desk_002.json
├── sessions.json              # 运行时会话状态 (daemon 重启恢复)
├── history/                   # computer-use 操作历史 + 测试结果
│   └── desk_001/
│       ├── 20260708_103000.jsonl  # 按时间戳分文件，每行一个 ActionRecord
│       └── 20260708_103500.jsonl
├── screenshots/               # 操作历史截图 (不内联 base64 到 history)
│   └── desk_001/
│       └── 20260708_103000_001.png
├── terminals/                 # 终端历史缓冲区持久化（待做）
└── agents/                    # computer-use agent 二进制 (按 OS)
    ├── agent_windows.exe      # Windows IUIAutomation agent
    ├── agent_linux            # Linux AT-SPI agent
    └── agent_darwin           # macOS AX agent
```

## 持久化与恢复

### 会话状态持久化（sessions.json）

daemon 运行时维护 `SessionState`（活跃终端 + 浏览器 + 桌面列表），每次状态变更追加写 `sessions.json`。daemon 启动时读取该文件恢复会话：

- **终端**：重建 PTY（cwd + title 恢复，滚动缓冲区丢失——Phase 2 从 `terminals/` 恢复）
- **浏览器**：重新 launch Chrome + 恢复 tab 列表（URL 恢复，页面状态丢失）
- **桌面**：重新连接 RDP 会话（若会话仍存活）或标记为 `disconnected`

### 操作历史（history/）

每个 `computer` 动作自动记录一条 `ActionRecord` 到 `history/<desktop_id>/<timestamp>.jsonl`，截图存到 `screenshots/<desktop_id>/` 独立文件（不内联 base64 到 JSONL，避免文件膨胀）。

用途：
- **测试回放**：按时间线重放动作链，复现 GUI 自动化测试场景
- **调试**：失败动作的 app-state 快照 + 截图用于事后分析
- **审计**：记录 AI 在桌面内执行了哪些操作

### 闭环对齐

| 闭环 | 终端 | 浏览器 | computer-use |
|---|---|---|---|
| 生命周期 | create→send→stop ✅ | launch→goto→click→kill ✅ | desktop.create→computer.*→desktop.kill ✅ |
| 断言 | ❌（终端无断言） | `is`/`get`/`check` ✅ | `computer is`/`get` ✅ |
| 持久化 | sessions.json ✅ | user-data-dir + sessions.json ✅ | desk_*.json + sessions.json ✅ |
| 历史 | ❌（待做） | ❌（CDP 无历史） | history/*.jsonl + screenshots/ ✅ |

## 终端模拟器能力

| 能力 | 支持 | 技术 |
|---|---|---|
| PTY 管理 | ✅ | portable-pty (WezTerm) |
| ANSI 渲染 | ✅ | vte parser + 自绘字符网格 |
| 键盘输入 | ✅ | 直写 PTY stdin（零延迟） |
| PTY resize | ✅ | portable-pty.set_size → vim/htop 可用 |
| 24bit 真彩色 | ✅ | vte 全量支持 |
| 滚动缓冲 | ✅ | 环形缓冲区，10k 行可配置 |
| 多标签 | ✅ | wxNotebook |
| 全屏 TUI | ✅ | vim/htop/less/top/emacs 完美 |
| 原生窗口 | ✅ | wxdragon 原生控件 |
| SSH | ⚠️ | 用 `ssh` 命令 |
| 主题/配色 | 🔜 | 终端配色方案配置 |
| 鼠标事件 | ✅ | SGR mouse mode 转发到 PTY |

**参考项目：** herdr（基于 portable-pty + vte，Rust 终端 multiplexer，13k+ stars）

## 浏览器能力

| 能力 | GUI 模式 (CEF 嵌入) | Headless (chromiumoxide) | 说明 |
|---|---|---|---|
| Chrome 窗口 | ✅ CEF 嵌入 | ✅ 无窗口 | |
| 多标签 | ✅ | ✅ | 1 project = N tabs |
| 项目隔离 | ✅ | ✅ | user-data-dir per project |
| 实时画面 | ✅ 真实 DOM | ❌ 无 GUI | GUI 模式无 screencast 延迟 |
| 鼠标点击 | ✅ 原生事件 | ✅ CDP 事件 | |
| 键盘输入 | ✅ 原生事件 | ✅ CDP 事件 | |
| URL 导航 | ✅ | ✅ | |
| 截图 | ✅ | ✅ | |
| JS 执行 | ✅ chromedp | ✅ chromiumoxide | |
| 反检测 | ✅ Chrome 指纹 | ✅ Chrome 指纹 | |
| 文本选中 | ✅ 原生 | ❌ | GUI 模式改进 |

## computer-use 桌面 GUI 自动化

**双进程模型：** daemon 是控制面（解析 RPC、调度会话、对外暴露 CLI），真正执行 GUI 自动化的代码运行在虚拟桌面会话内的 **agent 子进程**。这样 COM/UIA/AT-SPI/AX 调用都发生在目标桌面环境内，跨会话边界干净隔离，daemon 自身不持有桌面资源。

**桌面类型：**
- `desktop` 标签 = VNC/screencast（像素级，坐标点击）— 用于人工监控被测桌面画面
- `computer` 命令 = 无障碍树（语义级，element-index 点击）— 用于 AI 自动化被测 GUI

两者操作同一批虚拟桌面会话，互补：AI 跑 `computer.*` 做语义操作，人通过 `desktop` 标签看实时画面。

**数据流：**
```
CLI/RPC → daemon ── named pipe/unix socket ──→ agent (会话内)
                                                     ├── 截图: BitBlt / X11 / CGWindowList
                                                     ├── 元素树: IUIAutomation / AT-SPI / AX
                                                     └── 输入注入: SendInput / xdo / CGEvent
        ←────────────── JSON 响应（tree+screenshot）────────┘
        
GUI desktop 标签 ← WebSocket ← daemon ← JPEG 帧流 ← agent 周期截图 (100ms/帧)
```

**Phase 1（当前）：仅 Windows RDP 隔离模式。** Linux 桌面场景少，macOS 需 Virtualization.framework 驱动且无现成绑定，当前阶段不做。

| 平台 | 虚拟桌面方案 | 无障碍 API | Rust crate |
|---|---|---|---|
| **Windows** ✅ | RDP session（wfreerdp） | IUIAutomation COM + BitBlt + SendInput | `windows` crate |
| Linux 🔜 | Xvnc（有需求但桌面场景少） | AT-SPI | `atspi` + `x11rb` |
| macOS 🔜 | Virtualization.framework VM（复杂） | CoreFoundation AX | `accessibility` sys crate |

**安全防护（参考原版 runtime.ps1）：**
- **blocked-apps 黑名单：** 1Password / Bitwarden / Dashlane / LastPass / NordPass / ProtonPass — 直接 `app_blocked` 错误
- **敏感元素 redaction：** password/passcode/secret/PIN 字段值返回 `[redacted]`
- **键盘焦点检查：** 输入前校验窗口焦点，提供 `--restore-window` 重试

**element-index 语义：** 与 browser 的 `--element <ref>` 同构 —— 都是无障碍树快照后的稳定索引（短期内有效，UI 变化即失效）。每个 `computer` 动作返回更新后的 app-state 快照，AI 用最新快照选下一个 index，与 browser 的 `snapshot → click → snapshot` 循环一致。

**与原版 orca `orca computer` 区别：** 原版直接操作宿主桌面；go-orca 在隔离的虚拟桌面会话内操作（测试隔离），通过 `--desktop <id>` 指定会话。

## 模块

| 模块 | 技术 | 职责 |
|---|---|---|
| daemon | tokio + UnixListener | RPC server，管理 PTY + Chrome + 项目 |
| CLI | clap | 所有子命令，发 RPC 到 daemon |
| GUI | wxdragon | 原生窗口、标签管理、项目树 |
| 终端渲染 | portable-pty + vte | PTY 管理、ANSI 解析、字符网格、DeviceContext 绘制 |
| CEF 嵌入 | tauri-apps/cef-rs | CEF 子控件嵌入、browser 实例管理 |
| 浏览器 CDP | chromiumoxide | 外部 Chrome 自动化、snapshot/click/type/eval |
| 桌面会话 | RDP / Xvnc / VM | 虚拟桌面 launch/start/stop/screenshot/exec |
| computer-use | 平台无障碍 API | 桌面 GUI 自动化、元素树、app 状态快照、input 注入 |
| 项目管理 | serde_json + fs | CRUD，持久化在 projects.json |
| RPC | domain socket + JSON | CLI ↔ daemon 通信 |

## 目录结构

```
orca/
├── Cargo.toml                       # workspace 配置
├── build.rs                         # CEF 二进制下载 (cef-rs build.rs)
├── src/
│   └── main.rs                      # CLI 入口 + clap 命令树
│
├── crates/
│   ├── daemon/                      # daemon 核心
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── server.rs            # RPC server (tokio)
│   │   │   ├── protocol.rs          # JSON-RPC 消息定义
│   │   │   └── transport.rs         # Unix socket 传输层
│   │   └── Cargo.toml
│   │
│   ├── terminal/                    # 终端管理
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── manager.rs           # PTY session 生命周期
│   │   │   └── renderer.rs          # vte parser + 字符网格缓冲区
│   │   └── Cargo.toml
│   │
│   ├── browser/                     # 浏览器管理
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── manager.rs           # chromiumoxide 浏览器管理
│   │   │   ├── snapshot.rs          # 无障碍快照
│   │   │   └── interaction.rs       # click/type/eval 等浏览器交互
│   │   └── Cargo.toml
│   │
│   ├── project/                     # 项目管理
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   └── store.rs             # JSON 持久化, CRUD
│   │   └── Cargo.toml
│   │
│   ├── paths/                       # 路径工具
│   │   ├── src/
│   │   │   └── lib.rs               # $ORCA_HOME 路径集中
│   │   └── Cargo.toml
│   │
│   ├── gui/                         # GUI (feature = "gui")
│   │   ├── src/
│   │   │   ├── lib.rs               # GUI 入口
│   │   │   ├── window.rs            # 主窗口 (wxFrame + wxNotebook + wxTreeCtrl)
│   │   │   ├── sidebar.rs           # 左侧栏 - 项目树
│   │   │   ├── terminal_tab.rs      # 终端标签 - 字符网格绘制
│   │   │   ├── browser_tab.rs       # 浏览器标签 - CEF 子嵌入
│   │   │   ├── tab_bar.rs           # 标签栏逻辑
│   │   │   ├── config_dialog.rs     # 配置面板
│   │   │   └── icons.rs             # 内置图标
│   │   ├── Cargo.toml
│   │   └── build.rs                 # CEF 嵌入配置
│   │
│   └── cef-bridge/                  # CEF Rust 绑定封装 (feature = "gui")
│       ├── src/
│       │   ├── lib.rs               # cef-rs 封装
│       │   └── embed.rs             # SetAsChild 窗口嵌入
│       └── Cargo.toml
│
│   ├── desktop/                    # 虚拟桌面会话管理 (Daemon 侧)
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── manager.rs          # 会话生命周期: launch/screenshot/exec/kill
│   │   │   ├── session.rs          # 单会话状态 (RDP/Xvnc/VM)
│   │   │   └── screencast.rs       # JPEG 帧流 → WebSocket
│   │   └── Cargo.toml
│
│   └── computer-use/               # 桌面 GUI 自动化 (Agent 侧，运行在会话内)
│       ├── src/
│       │   ├── lib.rs              # agent 入口 + IPC server (named pipe/unix socket)
│       │   ├── windows/            # Windows: IUIAutomation + BitBlt + SendInput
│       │   ├── linux/              # Linux: AT-SPI + XGetImage + xdotool
│       │   ├── macos/              # macOS: AX API + CGWindowList + CGEvent
│       │   ├── tree.rs             # 无障碍元素树序列化 (index/controlType/name/value/frame/actions)
│       │   ├── screenshot.rs       # 屏幕截图 → PNG → base64
│       │   ├── input.rs            # 鼠标/键盘/滚动/拖拽输入注入
│       │   └── safety.rs           # blocked-apps 黑名单 + 敏感字段 redaction
│       └── Cargo.toml
│
├── PRD.md                            # 本文档
├── README.md
└── LICENSE
```

**取消项目：** 不再需要 `internal/cef/` (Go CGo 桥接)、`internal/server/web/` (index.html + app.js)、`energy-poc/`。

## 依赖

### Rust 依赖 (全部)

- `portable-pty` — PTY 管理（WezTerm 出品）
- `vte` — ANSI/VT100 解析器
- `chromiumoxide` — CDP 浏览器自动化
- `clap` — CLI 参数解析
- `serde` / `serde_json` — 序列化
- `tokio` — 异步运行时
- `chrono` — 时间处理
- `uuid` — session/tab ID 生成
- `dunce` — 路径规范化（跨平台）

### GUI 依赖 (feature = "gui")

- `wxdragon` — wxWidgets Rust 绑定 (MIT/Apache-2.0)
- `cef` (tauri-apps/cef-rs) — CEF Rust 绑定

### computer-use 依赖（按平台）

- **Windows（Phase 1）**: `windows` crate — IUIAutomation COM + Win32 BitBlt + SendInput
- **Linux（🔜 后续）**: `atspi` crate + `x11` + `xdo`
- **macOS（🔜 后续）**: `accessibility-sys` crate + `core-graphics` + CGEventPost

### wxWidgets 运行时

- Linux: `libwxgtk3.2-dev` (apt) 或 `wxWidgets` (brew)
- macOS: `wxwidgets` (brew) 或自编译 framework
- Windows: `vcpkg install wxwidgets` 或 `msys2`

wxWidgets 为 LGPL 带静态链接例外，商用无合规风险。

### CEF 运行时

cef-rs 的 build.rs 自动下载 CEF 二进制到 `$ORCA_HOME/cef/`。首次构建需下载 ~300MB。

## 构建

```bash
# Linux
sudo apt install libwxgtk3.2-dev   # 或 brew install wxwidgets
cargo build --release

# macOS
brew install wxwidgets
cargo build --release
# 运行时需 macOS .app bundle（wxdragon + cef-rs 自动处理）

# Windows
# 1. 安装 MSYS2 + wxWidgets 或 vcpkg
# 2. 安装 Visual Studio Build Tools
cargo build --release
```

## 参考项目

| 项目 | 参考方向 | Stars | 关键点 |
|---|---|---|---|
| [herdr](https://github.com/ogulcancelik/herdr) | 终端实现 | 13.3k | portable-pty + vte, 原生终端 multiplexer, 10MB 二进制 |
| [superfile](https://github.com/yorukot/superfile) | TUI 模式 | 参考用 | Bubble Tea，非原生 GUI，纯文本场景 |
| [cef-rs](https://github.com/tauri-apps/cef-rs) | CEF 嵌入 | Tauri 官方 | build.rs 自动管理 CEF 二进制, bundle 工具 |
| [wxdragon](https://github.com/AllenDang/wxDragon) | GUI 框架 | 24k+ downloads | Rust wxWidgets 绑定, MIT 授权 |

## 实现优先级

### P0 (核心基础设施 — 三大支柱)

*终端 + 浏览器（共享 daemon 基础设施）*
1. daemon + RPC transport (tokio + domain socket + JSON-RPC)
2. 项目管理 CRUD (serde_json + fs)
3. CLI 命令树 (clap)
4. 终端管理 (`terminal create/read/send/stop/list`)
5. 浏览器生命周期 (`browser launch/list/kill`)
6. `snapshot` + 基础浏览器交互 (`goto/click/type/eval/screenshot`)

*桌面 GUI 自动化（独立支柱，依赖 daemon）*
7. 虚拟桌面会话管理 (`desktop create/list/start/stop`)，Phase 1 仅 Windows RDP
8. Agent 子进程基础 — 桌面内启动 + IPC (named pipe / unix socket)
9. 无障碍树获取 (`computer get-app-state`) + 截图 → PNG base64
10. 基础操作 (`computer click/type-text/press-key`) — Windows RDP + IUIAutomation 先行，Phase 1 仅 Windows

### P1 (GUI 核心 + computer-use 扩展)

11. wxdragon 主窗口 + 标签栏 (wxFrame + wxNotebook)
12. 终端标签 — 字符网格渲染 (portable-pty + vte + DeviceContext)
13. CEF 嵌入标签 — `SetAsChild` + browser 实例管理
14. 侧边栏项目树 (wxTreeCtrl)
15. desktop 标签 — 虚拟桌面 screencast Canvas (VNC/JPEG 流)
16. `computer hotkey/scroll/set-value/paste-text/drag`

### P2 (完整功能)

18. `back/forward/reload/keypress/scroll/wait/fill/select/hover`
19. `tab show/current/switch/close`
20. `terminal show/wait/close/rename`
21. `computer perform-secondary-action` + 敏感元素 redaction + blocked-apps

### P3 (补充)

22. `mouse move/down/up/wheel`
23. `check/uncheck/focus/clear/dblclick/drag/upload/get/is`
24. `find/highlight/download/inserttext/scrollintoview`
25. `tab profile`, `set device/offline/headers/credentials/media`
26. `clipboard`, `dialog`, `storage`, `exec`

### 待规划

- 终端 session 持久化（跨 daemon 重启恢复）
- 终端主题/配色配置 UI
- 复制粘贴快捷键（终端 native selection）
- CEF 窗口关闭干净退出
- 日志/诊断系统

## 迁移计划（Go → Rust）

### 背景

Go 版虚拟桌面 + computer-use 已在 `D:\orca-go\.worktrees\feature\20260703\virtual-desktop-computer-use` 完成 89%（62/70 tasks，~40 文件，~110KB Go 代码）。API 覆盖率验证：Go 代码中所有 Win32/COM API 在 Rust `windows` crate 中均有类型化绑定对应。Go 版作为**参照实现**，Rust 版为目标实现。

### 迁移策略

**参照移植，非从零开始。** 逐模块对照 Go 实现，利用 Rust 类型系统和 RAII 消除 Go 版的 unsafe 模式（GDI defer 清理、reparam 双重 marshal、手动 fan-out 引用计数）。`windows` crate 的类型化 COM vtable 绑定替代 `go-ole` 的 IDispatch 晚期绑定——更安全但翻译体量大。

### 阶段分解

| 阶段 | 内容 | 预估 | 风险 | 参照 Go 文件 |
|---|---|---|---|---|
| **M0 骨架** | Cargo workspace + 9 crate 骨架 + RPC transport + CLI 命令树 + 项目 CRUD | 2-3 天 | 低 | `protocol.go`, `rpc_handlers.go`, `win32.go` |
| **M1 终端** | portable-pty + vte + 字符网格 + DeviceContext 渲染 + session 管理 | 5-7 天 | 中 | (无 Go 参照，参考 herdr) |
| **M2 浏览器** | chromiumoxide + CEF 嵌入 (cef-rs) + browser 生命周期 + tab 管理 + snapshot/click/type | 5-7 天 | 中 | (Go 版用 chromedp，概念对齐) |
| **M3 桌面会话** | WTS 枚举 + CreateProcessAsUserW + NetUser 账户 + wfreerdp 启动 + named pipe IPC + session manager | 5-7 天 | **高** | `inject_windows.go`, `account_windows.go`, `rdp_windows.go`, `pipe_*.go`, `manager.go`, `session.go` |
| **M4 computer-use** | COM 线程 (STA) + UIA 引擎 + 截图 (GDI) + 输入注入 + 进程枚举 + 窗口枚举 + 安全防护 | 10-14 天 | **最高** | `uia_windows.go`, `screenshot_windows.go`, `input_windows.go`, `process_windows.go`, `winutil_windows.go`, `com_thread*.go`, `agent.go` |
| **M5 GUI** | wxdragon 主窗口 + wxNotebook + 终端标签 + CEF 标签 + desktop 标签 + 侧边栏 | 5-7 天 | 中 | (Go 版用 Web UI，无直接参照) |
| **M6 集成收尾** | 端到端测试 + bug 修复 + 文档 | 3-5 天 | 低 | — |
| | **合计** | **35-40 天** | | |

### 高风险区（M3-M4）

| # | 模块 | 风险点 | 预估 | 缓解 |
|---|---|---|---|---|
| 1 | `uia_windows.go` → `crates/computer-use/src/windows/uia.rs` | COM 晚→早绑定翻译（~30 CallMethod 调用点 + 30 pattern 探测）+ SAFEARRAY 解包（RuntimeId=i32[], BoundingRect=f64[]）+ 元素 refcount cache 重构（AddRef/Release → ComObject Clone/Drop） | 8-12 天 | 先写 PoC：`CoCreateInstance::<CUIAutomation, IUIAutomation>` + `ElementFromHandle` + `CurrentName` 验证绑定可用 |
| 2 | `inject_windows.go` → `crates/desktop/src/windows/inject.rs` | WTS 会话数组遍历 + `CreateProcessAsUserW` 12 参数 + env block 生命周期 + 双 handle 清理 + SE_TCB_NAME（须 SYSTEM 运行） | 3 天 | 单元测试 WTS 枚举；集成测试需 SYSTEM 环境 |
| 3 | COM STA 线程 | IUIAutomation 要求 STA (`COINIT_APARTMENTTHREADED`)；专用 `std::thread` + channel dispatch；async-pipe (tokio) ↔ sync-COM 桥接 | 1 天 | 独立 `std::thread`（非 tokio task）；`mpsc::channel` 提交闭包 |
| 4 | `winutil_windows.go` → `crates/computer-use/src/windows/winutil.rs` | `EnumDesktopWindows` 回调 + `LPARAM` 转 `*mut Vec<WindowInfo>` + 生命周期不变量 | 1.5 天 | `extern "system" fn` 回调；unsafe 块标注 soundness |
| 5 | `manager.go` → `crates/desktop/src/manager.rs` | heartbeat↔Kill 竞争 + 3 步 rollback 阶梯（rollbackUser → rollbackRDP → rollbackAgent） | 3 天 | `CancellationToken` + `JoinHandle` + `Mutex` 快照排序 |

### Rust 范式改进（移植时自动获得）

| Go 问题 | Rust 改进 |
|---|---|
| GDI handle `defer` 清理（"先还原再删除"隐患） | RAII `Drop` wrapper 自动释放 |
| `reparam` 双重 marshal hack（`any` → typed struct） | 消失（Rust 类型化反序列化） |
| 手动 screencast fan-out 引用计数 | `tokio::sync::broadcast` |
| `INPUT` union `[32]byte` padding hack | `INPUT_0` tagged union |
| `runtime.LockOSThread` + goroutine | 不需要（Rust 线程即 OS 线程） |
| `syscall.NewCallback`（栈不可移动约束） | `extern "system" fn`（无此约束） |

### 移植时修复的 Go 版 bug

1. **`com_thread_windows.go` 缺 `CoUninitialize`** — COM 线程退出时未清理，Rust 版在 thread shutdown 时补上
2. **未用声明** — `SetForegroundWindow`（input_windows.go）、`QueryFullProcessImageNameW` + `OpenProcess`（process_windows.go）声明但未调用——决定完成功能还是删除

### Go 参照实现位置

```
D:\orca-go\.worktrees\feature\20260703\virtual-desktop-computer-use\
└── internal/desktop/          # ~40 文件，~110KB
    ├── manager.go             # session 生命周期 + rollback + heartbeat
    ├── session.go             # 状态容器 + 状态机
    ├── rpc_handlers.go        # desktop.* + computer.* RPC handlers
    ├── protocol.go            # pipe JSON 协议定义
    ├── pipe_client.go         # daemon 侧 pipe client + demux
    ├── pipe_client_windows.go # CreateFile 轮询拨号
    ├── pipe_server.go         # agent 侧 JSON-line server
    ├── pipe_listen_windows.go # CreateNamedPipe + ConnectNamedPipe
    ├── pipe_security_windows.go # SDDL DACL
    ├── ws_screencast.go       # JPEG 帧流 fan-out
    ├── win32.go               # 跨平台 trait 定义
    ├── win32_windows.go       # Windows 工厂
    ├── rdp_windows.go         # wfreerdp 启动
    ├── account_windows.go     # NetUserAdd/Del
    ├── inject_windows.go      # WTS + CreateProcessAsUserW
    └── agent/
        ├── agent.go           # agent 主循环 + watchdog + blocked-apps
        ├── uia_windows.go     # ★ UI Automation COM 引擎 (707 行)
        ├── screenshot_windows.go # GDI BitBlt + JPEG
        ├── input_windows.go   # SendInput + SetCursorPos
        ├── process_windows.go # Toolhelp 进程快照
        ├── winutil_windows.go # EnumDesktopWindows 回调
        ├── com_thread.go      # COM 线程函数序列化器
        ├── com_thread_windows.go # STA 初始化
        └── win32_agent.go     # agent 侧 trait 定义
```

### Go 版 8 个 pending tasks（迁移前可选完成）

| Task | 描述 | 迁移影响 |
|---|---|---|
| 3.2 | 用户账户 provisioning | M3 需重写 |
| 3.3 | RDP 启动 (wfreerdp/mstsc) | M3 需重写 |
| 4.5 | 浏览器 tab 压缩 | M2 需重写 |
| 5.2 | PrintWindow 截图回退 | M4 可选实现 |
| 5.8 | paste-text 剪贴板 | M4 需实现 |
| 6.2 | FindApp 模糊匹配 | M4 需实现 |
| 6.3 | ListWindows | M4 需实现 |
| 6.4 | 窗口焦点管理 | M4 需实现 |

**建议：** 不必先完成 Go 版 pending tasks——Rust 版会从零实现这些功能。Go 版作为设计参照即可。
