## Context

PRD 的业务闭环和数据闭环分析发现三个缺口：(1) computer-use 缺少断言命令（已在 C5 补 `computer is/get`）；(2) 运行时会话状态全在内存，daemon 重启丢失一切；(3) computer-use 操作历史无持久化路径。本 change 解决缺口 2 和 3。

## Goals / Non-Goals

**Goals:**
- `sessions.json` 持久化运行时会话状态（终端/浏览器/桌面）
- daemon 启动时恢复会话列表
- daemon 关闭时保存当前状态
- computer-use 动作链写入 JSONL 文件
- 截图独立存储为 PNG，ActionRecord 只存路径
- 历史按 desktop_id + 时间戳组织目录

**Non-Goals:**
- 终端滚动缓冲区持久化（`terminals/` 目录标记待做）
- 历史回放（replay）功能
- 历史搜索/查询 API
- 自动清理旧历史

## Decisions

### D1: 会话状态格式 — sessions.json

**选择:** 单文件 `sessions.json`，包含 `{ terminals: [...], browsers: [...], desktops: [...] }`。

**理由:** 简单，单文件原子写入（write tmp → rename）。daemon 启动时一次性读取。会话数量通常 <100，不需要数据库。

### D2: 历史格式 — JSONL per session

**选择:** `$ORCA_HOME/history/<desktop_id>/<timestamp>.jsonl`，每行一个 `ActionRecord`。

**理由:** JSONL 可流式追加（append-only），无需读取整个文件。按 desktop_id + 时间戳分文件，避免单文件过大。每次 computer-use session 开始时创建新文件。

### D3: 截图存储 — 独立 PNG 文件

**选择:** `$ORCA_HOME/screenshots/<desktop_id>/<timestamp>_<seq>.png`，ActionRecord 中 `screenshot_path` 字段引用路径。

**理由:** 不内联 base64 到 JSONL（文件膨胀）。PNG 无损，适合测试审计。按 desktop_id 组织目录。

### D4: 恢复策略 — 尽力恢复 + 标记 stale

**选择:** daemon 启动时读取 `sessions.json`，对每个会话：
- 终端：尝试重新 spawn PTY（cwd + command），标记 `restored: true`
- 浏览器：尝试重新 launch Chrome（project + url），标记 `restored: true`
- 桌面：尝试 reconnect named pipe，失败标记 `stale: true`

**理由:** PTY 状态无法恢复（进程已死），但可以重新 spawn。Chrome user-data-dir 保留，可恢复。桌面 RDP 会话可能已断开，标记 stale 让用户决定。

### D5: 写入时机 — 动作后 + 关闭时

**选择:** 
- 操作历史：每个 `computer.*` 动作完成后立即 append 一行 JSONL
- 会话状态：daemon 收到 SIGTERM/SIGINT 时写入 `sessions.json`

**理由:** 历史需要实时性（崩溃不丢数据）。会话状态在关闭时一次性写入（频繁写入无必要）。

## Risks / Trade-offs

### [风险] sessions.json 写入时崩溃 → 文件损坏
→ 缓解: write tmp → rename 原子写入；损坏时 fallback 到空会话列表 + 日志警告

### [风险] 历史文件无限增长
→ 缓解: 文档标注清理策略；后续可加自动清理（保留最近 N 天）

### [权衡] JSONL vs SQLite
→ JSONL 简单、无依赖、可流式追加；会话数量小不需要 SQLite
