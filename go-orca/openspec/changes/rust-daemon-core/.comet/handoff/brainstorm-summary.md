# Brainstorm Summary

- Change: rust-daemon-core
- Date: 2026-07-08

## 确认的技术方案

### Crate 布局（D1 修正）
- `cli` 不独立为 crate，作为 `crates/daemon/src/cli.rs` 模块
- 三个 crate: `paths` (纯 lib)、`project` (纯 lib, 依赖 paths)、`daemon` (binary "orca", 依赖 project + paths)
- 单二进制 `orca`: `serve` 子命令启动 daemon，其他子命令作为 CLI 客户端

### RPC 协议（D2 深化）
- Newline-JSON over domain socket，与 Go 版兼容
- C1 只实现一次性单请求模式（CLI 每次执行 = 1 连接 + 1 请求 + 关闭）
- 多请求复用留给 C2 terminal.attach 长连接
- 每连接 spawn 一个 tokio task，连接内串行处理

### Handler 路由（D3 深化）
- 两层查找: 精确匹配 → 前缀匹配 namespace
- ProjectHandler 注册 `project.*`，StatusHandler 注册 `status`
- Placeholder: `terminal.*`/`browser.*`/`desktop.*`/`computer.*` 返回 NOT_IMPLEMENTED

### 错误类型
- PARSE_ERROR / INVALID_REQUEST / METHOD_NOT_FOUND / INVALID_PARAMS
- NOT_IMPLEMENTED / INTERNAL_ERROR
- PROJECT_EXISTS / PROJECT_NOT_FOUND

### Daemon 生命周期
- PID 文件 `$ORCA_HOME/run/orca.pid`，启动前检查防重复
- atomic write projects.json（.tmp → rename）
- `--fork` 后台启动: Unix `daemonize` crate, Windows spawn + detach
- 优雅关闭: Ctrl+C / SIGTERM → CancellationToken → 拒绝新连接 → 5s 等待 → 删 socket + PID

### $ORCA_HOME 布局
```
$ORCA_HOME/
├── run/{orca.sock, orca.pid, orca.lock}
├── projects.json
├── terminals/  (C2)
├── browsers/   (C3)
├── desktops/   (C5)
├── sessions/   (C6)
└── history/    (C6)
```

### 跨平台
- Linux/macOS: Unix domain socket
- Windows: `\\.\pipe\orca` named pipe via `tokio::net::windows::named_pipe`

## 关键取舍与风险

- **取舍**: 全量写回 projects.json vs 增量 — 项目数 <100, 全量 + atomic write 足够
- **风险**: tokio named pipe API 成熟度 — 回退到 `interprocess` crate
- **风险**: CLI/daemon 版本不匹配 — `orca status` 返回版本号, CLI 检查兼容性
- **取舍**: C1 不实现多请求复用 — 简化实现, 后续 C2 扩展

## 测试策略

| 层级 | 范围 | 工具 |
|---|---|---|
| Unit | ProjectManager CRUD, OrcaHome 路径, 错误序列化 | `#[cfg(test)]` + `tempfile` |
| Integration | RPC round-trip | `tokio::test` + `assert_cmd` |
| Platform | Windows named pipe, Unix socket | `#[cfg(unix/windows)]` |
| CLI | project create→list→delete 全流程 | `assert_cmd` + `predicates` |

## Spec Patch

创建 4 个 delta spec 文件（C1 是首个 change, 全部为 ADDED Requirements）:
- `specs/rpc-transport/spec.md` — RPC 协议、分帧、并发、错误码
- `specs/project-management/spec.md` — CRUD、projects.json、原子写
- `specs/cli-command-tree/spec.md` — clap 命令树、--json、--fork
- `specs/daemon-lifecycle/spec.md` — PID 文件、优雅关闭、socket 清理
