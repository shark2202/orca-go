## Why

go-orca 的业务闭环和数据闭环需要会话持久化和操作历史。daemon 重启后应恢复活跃的终端/浏览器/桌面会话。computer-use 的操作链（动作 + 截图 + 结果）需要持久化记录，供 AI 回顾和测试结果审计。当前 PRD 标注了 `sessions.json`、`history/`、`screenshots/` 目录，需要完整设计数据模型和恢复流程。

## What Changes

- 新增 `crates/persistence/`：会话状态持久化（`sessions.json`）+ 操作历史（`history/<desktop_id>/<timestamp>.jsonl`）+ 截图存储（`screenshots/<desktop_id>/`）
- daemon 启动时读取 `sessions.json` 恢复会话列表（终端/浏览器/桌面）
- `computer.*` 每个动作执行后写入 `ActionRecord` 到 history JSONL 文件
- 截图独立存储为 PNG 文件，`ActionRecord` 只保存路径（不内联 base64）
- daemon 优雅关闭时写入当前会话状态到 `sessions.json`

## Capabilities

### New Capabilities

- `session-state-persistence`: 运行时会话状态（终端/浏览器/桌面）持久化到 `sessions.json`。daemon 启动时恢复，关闭时保存。
- `operation-history`: computer-use 动作链记录。每个动作写入 JSONL 文件（timestamp、action、app、element_index、params、result 摘要、screenshot_path）。
- `screenshot-storage`: 操作历史截图独立存储为 PNG 文件，按 desktop_id 组织目录。

### Modified Capabilities

- `daemon-lifecycle`（来自 C1）: 启动时调用 persistence 恢复会话；关闭时调用 persistence 保存状态
- `computer-use-uia`（来自 C5）: 每个动作执行后写入 ActionRecord

## Impact

- **新增代码**:
  - `crates/persistence/src/` — `lib.rs`、`sessions.rs`(会话状态)、`history.rs`(操作历史)、`screenshot.rs`(截图存储)
  - `crates/daemon/src/recovery.rs` — 启动恢复 + 关闭保存
- **新增依赖**: 无（使用已有的 `serde`/`serde_json`/`chrono`）
- **依赖 change**: `rust-daemon-core` (C1)、`terminal-native` (C2)、`browser-chromiumoxide` (C3)、`computer-use-windows` (C5)
