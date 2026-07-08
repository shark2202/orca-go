# Orca 产品文档

> Orca Automation Workbench v0.1.0 — 终端 + 浏览器 + GUI 自动化测试工作台

## 📚 文档索引

| # | 手册 | 文件 | 内容 |
|---|------|------|------|
| 1 | **构建手册** | [01-build-guide.md](01-build-guide.md) | 依赖、构建命令、测试、workspace 结构 |
| 2 | **打包手册** | [02-packaging-guide.md](02-packaging-guide.md) | Release 构建、平台打包、校验、版本号 |
| 3 | **安装手册** | [03-install-guide.md](03-install-guide.md) | 预编译包/cargo install/源码安装、卸载、运行时依赖 |
| 4 | **使用手册** | [04-usage-guide.md](04-usage-guide.md) | CLI 命令参考、RPC 接口、工作流、退出码 |
| 5 | **配置手册** | [05-configuration-guide.md](05-configuration-guide.md) | 环境变量、项目配置、浏览器/终端/GUI/CEF 配置 |
| 6 | **运维手册** | [06-operations-guide.md](06-operations-guide.md) | 部署、监控、故障排查、备份恢复、升级、安全 |

## 🏗️ 产品概览

### 架构

```
┌─────────────────────────────────────────────┐
│                  orca (CLI)                  │
│  serve │ project │ status │ terminal │ ...   │
├─────────────────────────────────────────────┤
│              daemon (核心)                    │
│  RPC Handler │ Session Manager │ Lifecycle   │
├──────────┬──────────┬──────────┬────────────┤
│ terminal │ browser  │   gui    │ cef-bridge │
│ PTY+VTE  │ CDP/CDP  │  iced   │  CEF FFI   │
├──────────┴──────────┴──────────┴────────────┤
│  paths (ORCA_HOME)  │  project (CRUD+持久化) │
└─────────────────────────────────────────────┘
```

### 规模

| 指标 | 数值 |
|------|------|
| Crates | 7 |
| 源文件 | 39 src + 2 test |
| 代码行 | 7,924 LoC |
| 测试 | 212 passed |
| 二进制 | `go-orca` (daemon) |

### 接口

- **CLI**: clap 子命令 (serve, project, status, terminal, browser, desktop, computer)
- **RPC**: JSON-RPC 2.0 over Unix socket (`$ORCA_HOME/orca.sock`)

## ✅ 验收基准

- [x] `cargo check` — 5/5 crates 编译通过
- [x] `cargo test` — 212/212 tests 通过 (3 ignored: 需 Chrome)
- [x] 构建手册 — 完整
- [x] 打包手册 — 完整 (Win/Linux/macOS)
- [x] 安装手册 — 完整 (3 种安装方式)
- [x] 使用手册 — 完整 (CLI + RPC + 工作流)
- [x] 配置手册 — 完整 (环境变量 + 项目 + 运行时)
- [x] 运维手册 — 完整 (部署/监控/故障/备份/升级/安全)
