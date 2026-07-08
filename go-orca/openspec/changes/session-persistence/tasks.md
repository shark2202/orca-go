## 1. Crate 脚手架

- [ ] 1.1 创建 `crates/persistence/Cargo.toml`，声明 `serde`/`serde_json`/`chrono` 依赖
- [ ] 1.2 创建 `crates/persistence/src/lib.rs`，导出公共 API 模块
- [ ] 1.3 在 workspace `Cargo.toml` 添加 `persistence` 成员

## 2. 数据模型

- [ ] 2.1 定义 `SessionState { terminals: Vec<TerminalRef>, browsers: Vec<BrowserRef>, desktops: Vec<DesktopRef> }`
- [ ] 2.2 定义 `TerminalRef { id, project, cwd, title }`
- [ ] 2.3 定义 `BrowserRef { project, url, headless }`
- [ ] 2.4 定义 `DesktopRef { id, project, r#type, status }`
- [ ] 2.5 定义 `ActionRecord { timestamp, action, app, element_index, params, result, screenshot_path }`

## 3. 会话状态持久化

- [ ] 3.1 实现 `SessionStore::save(state) -> Result` — 序列化到 `sessions.json`（write tmp → rename）
- [ ] 3.2 实现 `SessionStore::load() -> SessionState` — 读取 `sessions.json`，损坏时返回空状态
- [ ] 3.3 实现原子写入 — 写入 `.sessions.json.tmp` → `rename` 到 `sessions.json`
- [ ] 3.4 实现损坏恢复 — JSON 解析失败时返回空 `SessionState` + 日志警告

## 4. 操作历史

- [ ] 4.1 实现 `HistoryWriter::new(desktop_id) -> HistoryWriter` — 创建/打开 JSONL 文件
- [ ] 4.2 实现 `HistoryWriter::append(record: ActionRecord)` — 序列化一行 + append
- [ ] 4.3 实现文件命名 — `<desktop_id>/<yyyyMMdd_HHmmss>.jsonl`
- [ ] 4.4 实现 `HistoryWriter::flush()` — 确保写入磁盘

## 5. 截图存储

- [ ] 5.1 实现 `ScreenshotStore::save(desktop_id, png_bytes) -> String` — 写入 PNG 文件，返回路径
- [ ] 5.2 实现文件命名 — `<desktop_id>/<yyyyMMdd_HHmmss>_<seq>.png`
- [ ] 5.3 实现目录创建 — 首次写入时创建 `screenshots/<desktop_id>/`

## 6. Daemon 集成

- [ ] 6.1 在 daemon 启动时调用 `SessionStore::load()` 恢复会话列表
- [ ] 6.2 实现终端恢复 — 重新 spawn PTY（cwd + command），标记 `restored: true`
- [ ] 6.3 实现浏览器恢复 — 重新 launch Chrome（project + url），标记 `restored: true`
- [ ] 6.4 实现桌面恢复 — 尝试 reconnect named pipe，失败标记 `stale: true`
- [ ] 6.5 在 daemon 关闭时（SIGTERM/SIGINT handler）调用 `SessionStore::save()`
- [ ] 6.6 实现优雅关闭钩子 — `tokio::signal::ctrl_c()` + `unix::signal(SIGTERM)`

## 7. Computer-Use 集成

- [ ] 7.1 在 `computer.*` handler 中，每个动作完成后创建 `ActionRecord`
- [ ] 7.2 截图保存为 PNG 文件，`ActionRecord.screenshot_path` 引用路径
- [ ] 7.3 调用 `HistoryWriter::append(record)` 写入 JSONL
- [ ] 7.4 `ActionRecord.result` 只存摘要（不内联完整 app-state，避免文件膨胀）

## 8. 集成测试

- [ ] 8.1 测试 sessions.json 写入 → 读取 → 数据一致
- [ ] 8.2 测试 sessions.json 损坏 → 返回空状态 + 不崩溃
- [ ] 8.3 测试 daemon 启动恢复 — 创建会话 → 关闭 daemon → 重启 → 会话列表恢复
- [ ] 8.4 测试操作历史 — 执行 computer click → 验证 JSONL 文件包含 ActionRecord
- [ ] 8.5 测试截图存储 — 执行 computer get-app-state → 验证 PNG 文件存在
