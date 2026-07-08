# Orca 使用手册

> 版本 0.1.0 | CLI + RPC 双接口

## 1. 概述

Orca 是终端 + 浏览器 + GUI 自动化测试工作台，提供两种交互方式：

| 接口 | 协议 | 用途 |
|------|------|------|
| CLI | 命令行 (clap) | 人工操作、脚本编排 |
| RPC | JSON-RPC 2.0 over Unix socket | 程序化调用、IDE/工具集成 |

## 2. CLI 命令参考

### 2.1 全局

```bash
go-orca --version          # 显示版本号
go-orca --help             # 显示帮助
```

### 2.2 serve — 启动守护进程

```bash
go-orca serve              # 前台运行
go-orca serve --fork       # 后台运行 (仅 Unix，使用 daemonize)
```

**行为**:
- 创建 `$ORCA_HOME/orca.sock` Unix domain socket
- 注册 RPC handler: `system.*`, `project.*`, `terminal.*`, `browser.*`, `desktop.*`, `computer.*`
- 前台模式: 阻塞当前终端，Ctrl+C 退出
- 后台模式: fork 到后台，写 PID 文件到 `$ORCA_HOME/orca.pid`

### 2.3 status — 查询状态

```bash
go-orca status             # 人类可读格式
go-orca status --json      # JSON 格式
```

**输出示例**:
```json
{
  "running": true,
  "pid": 12345,
  "socket": "/home/user/.local/share/orca/orca.sock",
  "uptime_secs": 3600,
  "projects": 3,
  "sessions": 2
}
```

### 2.4 project — 项目管理

项目是 Orca 的核心组织单元，每个项目绑定一个工作目录和配置。

#### project create

```bash
go-orca project create \
  --name my-project \
  --cwd /path/to/project \
  --headless \
  --json
```

| 参数 | 必需 | 说明 |
|------|------|------|
| `--name` | ✅ | 项目名称（唯一标识） |
| `--cwd` | ✅ | 项目工作目录 |
| `--headless` | ❌ | 无头模式（不显示 GUI） |
| `--json` | ❌ | JSON 输出 |

**输出示例**:
```json
{
  "name": "my-project",
  "cwd": "/path/to/project",
  "headless": true,
  "created_at": "2026-07-08T15:30:00Z"
}
```

#### project list

```bash
go-orca project list           # 表格格式
go-orca project list --json    # JSON 格式
```

#### project update

```bash
go-orca project update \
  --name my-project \
  --cwd /new/path \
  --headless=false \
  --json
```

| 参数 | 必需 | 说明 |
|------|------|------|
| `--name` | ✅ | 要更新的项目名称 |
| `--cwd` | ❌ | 新工作目录 |
| `--headless` | ❌ | 新 headless 设置 |
| `--json` | ❌ | JSON 输出 |

#### project delete

```bash
go-orca project delete --name my-project --json
```

### 2.5 terminal — 终端命令 (C2)

```bash
go-orca terminal <subcommand>   # 占位符，C2 阶段扩展
```

**已实现功能** (terminal 库内部):
- PTY 会话管理 (`Session::new`, `Session::write`, `Session::resize`)
- VTE ANSI 解析器 (`VteHandler` 处理 escape sequences)
- 字符网格渲染 (`Grid` — 24-bit color, scroll regions, cursor)
- 鼠标输入 (SGR-1006 协议)
- Dirty region 渲染优化

### 2.6 browser — 浏览器命令 (C3)

```bash
go-orca browser <subcommand>    # 占位符，C3 阶段扩展
```

**已实现功能** (browser 库内部):
- Chrome 进程生命周期 (`BrowserProcess::launch`, `kill`, `pid`)
- Page 导航和快照 (`Page::navigate`, `snapshot`)
- CDP 连接管理 (chromiumoxide)
- 配置: `BrowserConfig { chrome_path, headless, window_size }`

### 2.7 desktop — 桌面命令 (C5)

```bash
go-orca desktop <subcommand>    # 占位符
```

### 2.8 computer — Computer-use 命令 (C5)

```bash
go-orca computer <subcommand>   # 占位符
```

## 3. RPC 接口

### 3.1 连接

```bash
# Unix socket 路径
$ORCA_HOME/orca.sock

# 默认路径
# Linux:   ~/.local/share/orca/orca.sock
# macOS:   ~/Library/Application Support/orca/orca.sock
# Windows: %APPDATA%\orca\orca.sock (named pipe)
```

### 3.2 协议格式 (JSON-RPC 2.0)

**请求**:
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "project.create",
  "params": {
    "name": "test",
    "cwd": "/tmp",
    "headless": true
  }
}
```

**响应**:
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": {
    "name": "test",
    "cwd": "/tmp",
    "headless": true,
    "created_at": "2026-07-08T15:30:00Z"
  }
}
```

**错误**:
```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "error": {
    "code": -32600,
    "message": "project already exists: test"
  }
}
```

### 3.3 RPC 方法路由

Handler 注册采用**两层路由**（`HandlerRegistry`）：

1. **精确匹配** (`register_exact`): `system.status`, `project.create`, `project.list`, `project.update`, `project.delete`
2. **前缀匹配** (`register_prefix`): `terminal.*` → TerminalHandler, `browser.*` → BrowserHandler, `desktop.*` → DesktopHandler, `computer.*` → ComputerHandler

### 3.4 示例: 用 socat 调用 RPC

```bash
# 发送 RPC 请求
echo '{"jsonrpc":"2.0","id":1,"method":"project.list","params":{}}' | \
  socat - UNIX-CONNECT:$HOME/.local/share/orca/orca.sock
```

## 4. 典型工作流

### 4.1 交互式终端自动化

```bash
# 1. 启动 daemon
go-orca serve &

# 2. 创建项目
go-orca project create --name webapp --cwd ~/projects/webapp --json

# 3. 启动终端会话 (通过 RPC)
echo '{"jsonrpc":"2.0","id":1,"method":"terminal.start","params":{"project":"webapp"}}' | \
  socat - UNIX-CONNECT:$HOME/.local/share/orca/orca.sock

# 4. 查看状态
go-orca status --json

# 5. 清理
go-orca project delete --name webapp --json
```

### 4.2 浏览器自动化

```bash
# 1. 启动 daemon
go-orca serve &

# 2. 创建 headless 项目
go-orca project create --name scrape --cwd /tmp --headless --json

# 3. 启动浏览器 (通过 RPC)
echo '{"jsonrpc":"2.0","id":1,"method":"browser.launch","params":{"url":"https://example.com"}}' | \
  socat - UNIX-CONNECT:$HOME/.local/share/orca/orca.sock
```

### 4.3 GUI 模式

```bash
# GUI 模式直接启动 (iced 框架)
go-orca serve
# GUI 窗口自动显示，含:
# - Workspace 面板 (项目列表 + 会话管理)
# - Terminal 标签 (嵌入式 PTY)
# - Browser 标签 (CEF 嵌入)
# - 设置面板
```

## 5. 退出码

| 退出码 | 含义 |
|--------|------|
| 0 | 成功 |
| 1 | 一般错误 (CLI 参数错误、项目不存在等) |
| 2 | 连接错误 (daemon 未运行、socket 不存在) |
| 101 | Daemon 初始化失败 |
| 102 | Socket 监听失败 |
