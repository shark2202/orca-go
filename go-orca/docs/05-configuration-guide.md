# Orca 配置手册

> 版本 0.1.0 | 环境变量 + 项目配置 + 运行时配置

## 1. 配置体系总览

Orca 采用**三层配置**模型：

| 层级 | 来源 | 优先级 | 作用域 |
|------|------|--------|--------|
| L1 环境变量 | Shell / systemd | 最高 | 全局 |
| L2 项目配置 | `project create` 参数 | 中 | 单项目 |
| L3 运行时默认 | 代码内置默认值 | 最低 | 全局 |

## 2. 环境变量

### 2.1 ORCA_HOME — 数据目录

Orca 所有持久化数据的根目录。

```bash
export ORCA_HOME=/custom/path/to/orca-data
```

**解析顺序** (paths crate `orca_home()` 函数):

| 优先级 | 来源 | 平台 | 路径示例 |
|--------|------|------|---------|
| 1 | `$ORCA_HOME` 环境变量 | 全平台 | 自定义 |
| 2 | XDG 数据目录 | Linux | `$XDG_DATA_HOME/orca` 或 `~/.local/share/orca` |
| 3 | AppData | Windows | `%APPDATA%\orca` |
| 4 | Application Support | macOS | `~/Library/Application Support/orca` |

**目录结构**:
```
$ORCA_HOME/
├── projects.json        # 项目注册表
├── orca.sock            # RPC Unix socket (运行时)
├── orca.pid             # PID 文件 (后台模式)
└── logs/                # 日志目录
    └── orca.log
```

### 2.2 CHROME_PATH — Chrome 可执行文件路径

浏览器控制 (C3) 使用，覆盖自动检测。

```bash
# Linux
export CHROME_PATH=/usr/bin/chromium-browser

# macOS
export CHROME_PATH=/Applications/Chromium.app/Contents/MacOS/Chromium

# Windows
set CHROME_PATH=C:\Program Files\Google\Chrome\Application\chrome.exe
```

**自动检测顺序** (browser crate `BrowserConfig`):
1. `CHROME_PATH` 环境变量
2. `which chrome` / `which chromium`
3. 常见路径: `/usr/bin/google-chrome`, `/usr/bin/chromium-browser`

### 2.3 RUST_LOG — 日志级别

控制 tokio/tracing 日志输出：

```bash
export RUST_LOG=orca=info              # 仅 orca 模块 info 级别
export RUST_LOG=orca=debug             # debug 级别 (开发用)
export RUST_LOG=orca::terminal=trace   # 仅 terminal 子模块 trace
export RUST_LOG=info                   # 全局 info
```

| 级别 | 用途 |
|------|------|
| `error` | 仅错误 |
| `warn` | 警告 + 错误 |
| `info` | 一般信息 (生产推荐) |
| `debug` | 调试详情 |
| `trace` | 全量跟踪 (性能影响大) |

### 2.4 ORCA_SOCKET_PATH — 自定义 Socket 路径

覆盖默认的 `$ORCA_HOME/orca.sock`：

```bash
export ORCA_SOCKET_PATH=/tmp/custom-orca.sock
```

## 3. 项目配置

每个项目通过 `project create` 创建时设定配置，存储在 `projects.json`。

### 3.1 Project 数据结构

```rust
pub struct Project {
    pub name: String,          // 唯一标识
    pub cwd: String,           // 工作目录
    pub headless: bool,        // 无头模式
    pub created_at: DateTime<Utc>,  // 创建时间 (自动)
}
```

### 3.2 projects.json 格式

```json
[
  {
    "name": "webapp",
    "cwd": "/home/user/projects/webapp",
    "headless": false,
    "created_at": "2026-07-08T15:30:00Z"
  },
  {
    "name": "ci-run",
    "cwd": "/tmp/ci-workspace",
    "headless": true,
    "created_at": "2026-07-08T16:00:00Z"
  }
]
```

### 3.3 持久化机制

- **原子写入**: 先写临时文件，再 `fs::rename` 替换 (project crate `Manager::save()`)
- **文件路径**: `$ORCA_HOME/projects.json`
- **编码**: UTF-8 JSON, pretty-printed (4-space indent)

### 3.4 headless 模式影响

| headless=false | headless=true |
|----------------|---------------|
| GUI 窗口显示 | 无 GUI 窗口 |
| 浏览器可见 | 浏览器 `--headless` |
| 适合开发调试 | 适合 CI/CD |
| 适合交互式操作 | 适合批量自动化 |

## 4. 浏览器配置 (BrowserConfig)

```rust
pub struct BrowserConfig {
    pub chrome_path: Option<String>,  // Chrome 路径 (None=自动检测)
    pub headless: bool,               // 无头模式
    pub window_size: (u32, u32),      // 窗口尺寸 (width, height)
}
```

**默认值**:
- `chrome_path`: `None` (自动检测)
- `headless`: `false`
- `window_size`: `(1280, 720)`

## 5. 终端配置 (Terminal)

终端配置通过 Grid 尺寸和 PTY 参数控制：

| 参数 | 默认值 | 说明 |
|------|--------|------|
| Grid columns | 80 | 初始列数 |
| Grid rows | 24 | 初始行数 |
| Scrollback | 10000 | 回滚缓冲行数 |
| PTY shell | `$SHELL` 或 `/bin/sh` | 默认 Shell |

**动态调整**: `Session::resize(cols, rows)` 发送 SIGWINCH 到 PTY。

## 6. GUI 配置 (iced)

GUI 使用 iced 框架，配置通过 `Settings` 结构：

```rust
pub struct Settings {
    pub theme: Theme,         // 主题: Light / Dark / Custom
    pub font_size: f32,       // 基础字号
    pub window_size: (u32, u32), // 窗口尺寸
}
```

**默认值**:
- `theme`: `Theme::Dark`
- `font_size`: `14.0`
- `window_size`: `(1024, 768)`

## 7. CEF 配置 (cef-bridge)

CEF 嵌入式浏览器桥接配置：

| 参数 | 说明 |
|------|------|
| CEF runtime path | CEF 动态库搜索路径 |
| JS↔Rust bridge | 双向消息通道，`bridge.rs` 定义 |
| Lifecycle | Uninitialized → Initialized → Running → Shutdown |

**状态机** (CefLifecycle):
```
Uninitialized ──init()──→ Initialized ──run()──→ Running ──shutdown()──→ Shutdown
     │                        │
     └── AlreadyInitialized   └── NotInitialized (错误)
```

## 8. 完整环境变量参考

| 变量 | 必需 | 默认值 | 说明 |
|------|------|--------|------|
| `ORCA_HOME` | ❌ | 平台 XDG/AppData | 数据根目录 |
| `CHROME_PATH` | ❌ | 自动检测 | Chrome/Chromium 路径 |
| `RUST_LOG` | ❌ | `info` | 日志级别 |
| `ORCA_SOCKET_PATH` | ❌ | `$ORCA_HOME/orca.sock` | RPC socket 路径 |
| `ORCA_PID_FILE` | ❌ | `$ORCA_HOME/orca.pid` | PID 文件路径 |
| `NO_COLOR` | ❌ | — | 禁用终端颜色输出 |
