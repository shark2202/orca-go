## 1. Crate 脚手架

- [ ] 1.1 创建 `crates/browser/Cargo.toml`，声明 `chromiumoxide`、`futures`、`serde` 依赖
- [ ] 1.2 创建 `crates/browser/src/lib.rs`，导出公共 API 模块
- [ ] 1.3 在 workspace `Cargo.toml` 添加 `browser` 成员

## 2. 浏览器生命周期管理

- [ ] 2.1 定义 `BrowserInstance { id, project, browser: Browser, user_data_dir, headless }`
- [ ] 2.2 实现 `BrowserManager::launch(project, headless) -> BrowserInstance` — 构建启动参数 + spawn
- [ ] 2.3 实现 `BrowserManager::list() -> Vec<BrowserInfo>` — 列举活跃实例
- [ ] 2.4 实现 `BrowserManager::kill(id)` — 关闭 Chrome 进程 + 清理
- [ ] 2.5 启动参数构建 — `--user-data-dir`、`--headless`（条件）、`--disable-blink-features=AutomationControlled`

## 3. Snapshot（无障碍快照）

- [ ] 3.1 实现 `BrowserInstance::snapshot() -> AccessibilityTree` — 调用 CDP `Accessibility.getFullAXTree`
- [ ] 3.2 定义 `AccessibilityTree { nodes: Vec<AxNode> }`，每个 `AxNode { ref, role, name, value, actions, frame }`
- [ ] 3.3 实现 element ref 分配 — 递增整数，映射到 CDP nodeId
- [ ] 3.4 实现截断逻辑 — 默认 >500 节点时标记 `truncated: true`，提供 `--full` 选项

## 4. 核心命令（P0）

- [ ] 4.1 实现 `browser.goto` — `Page::goto(url)` → 等待 load
- [ ] 4.2 实现 `browser.click` — 按 element ref 查找 → `Element::click()`
- [ ] 4.3 实现 `browser.type` — 按 element ref 查找 → focus → 逐字符输入
- [ ] 4.4 实现 `browser.eval` — `Page::evaluate(js_expression)` → 返回 JSON
- [ ] 4.5 实现 `browser.screenshot` — `Page::screenshot(format)` → PNG base64

## 5. 扩展命令（P1）

- [ ] 5.1 实现 `browser.back/forward/reload` — 导航命令
- [ ] 5.2 实现 `browser.keypress` — 按键名 → 键码 → `Page::press_key`
- [ ] 5.3 实现 `browser.scroll` — 坐标/element + 方向 → JS scroll
- [ ] 5.4 实现 `browser.wait` — 等待条件（visible/hidden/element/count/time）
- [ ] 5.5 实现 `browser.fill` — element ref + value → `Element::set_value`
- [ ] 5.6 实现 `browser.select` — element ref + value → JS option 选择
- [ ] 5.7 实现 `browser.hover` — element ref → `Element::hover`

## 6. 断言命令（P2）

- [ ] 6.1 实现 `browser.is` — `visible/enabled/checked/focused` → bool
- [ ] 6.2 实现 `browser.get` — `name/value/text/rect/src/href` → JSON value
- [ ] 6.3 实现 `browser.check` — 条件断言，失败返回 error

## 7. 标签管理（P2）

- [ ] 7.1 实现 `browser tab show` — 列举所有标签页
- [ ] 7.2 实现 `browser tab current` — 当前激活标签
- [ ] 7.3 实现 `browser tab switch` — 切换标签
- [ ] 7.4 实现 `browser tab close` — 关闭标签

## 8. RPC Handler

- [ ] 8.1 在 daemon handler registry 注册 `browser.*` 方法
- [ ] 8.2 实现 JSON 参数反序列化 → 调用 BrowserManager 方法 → 序列化结果

## 9. 集成测试

- [ ] 9.1 测试 launch → goto "about:blank" → snapshot 返回非空树
- [ ] 9.2 测试 snapshot → click element ref → 验证页面变化
- [ ] 9.3 测试 headless vs 非headless 启动
- [ ] 9.4 测试 user-data-dir 隔离（两个 project 的 cookie 不互相干扰）
