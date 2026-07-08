## Context

go-orca Rust 版的浏览器自动化使用 chromiumoxide 替代 Go 版的 chromedp。两者都是 CDP（Chrome DevTools Protocol）客户端，API 模式接近。原版 orca 有 40+ browser 子命令，需要对齐以保证 AI 自动化测试能力不退化。关键约束：snapshot 返回的无障碍树必须包含 element ref（稳定索引），与 computer-use 的 element-index 机制对齐。

## Goals / Non-Goals

**Goals:**
- chromiumoxide 管理 Chrome 生命周期（launch/kill）
- 每个 project 独立 user-data-dir
- CDP snapshot → 无障碍树 + element ref
- 完整 browser 命令集（goto/click/type/eval/screenshot/fill/select/hover/wait/keypress/scroll/back/forward/reload）
- `is`/`get`/`check` 断言命令
- `tab show/current/switch/close/profile` 标签管理
- `--headless` 窗口可见性控制

**Non-Goals:**
- CEF 嵌入式浏览器（C4 gui-wxdragon 负责）
- GUI 标签栏（C4）
- 反检测的深度定制（基本 Chrome 指纹足够）

## Decisions

### D1: CDP 客户端 — chromiumoxide

**选择:** 使用 `chromiumoxide` crate。

**理由:** Rust 生态最成熟的 CDP 客户端，支持全 CDP domain，async/tokio 原生。API 模式（`Page::goto`、`Page::evaluate`、`Page::find_element`）与 chromedp 接近，迁移成本低。

### D2: Element Ref — CDP Accessibility Tree

**选择:** 使用 CDP `Accessibility.getFullAXTree` 获取无障碍树，每个节点分配递增 element ref。

**理由:** 对齐原版 orca 的 snapshot 机制。AI 通过 element ref 引用元素（`click --element <ref>`），与 computer-use 的 `--element-index <n>` 语义一致。element ref 在下次 snapshot 前有效。

### D3: User-Data-Dir 隔离

**选择:** 每个 project 一个 Chrome user-data-dir：`$ORCA_HOME/browser/<project>/`。

**理由:** 浏览器 profile 隔离保证不同项目的 cookie/缓存/localStorage 不互相干扰。Chrome `--user-data-dir` 参数控制。

### D4: 命令分批实现

**选择:** 分三批实现 browser 命令：
- P0: `launch/list/kill/goto/snapshot/click/type/eval/screenshot`
- P1: `back/forward/reload/keypress/scroll/wait/fill/select/hover`
- P2: `is/get/check`、`tab show/current/switch/close`、`mouse move/down/up/wheel`、`find/highlight/download`、`tab profile`、`set device/offline/headers/credentials/media`、`clipboard/dialog/storage/exec`

**理由:** P0 覆盖核心闭环（launch → goto → snapshot → click → type → screenshot），P1 补全常用操作，P2 补充高级功能。

### D5: 反检测 — Chrome 指纹

**选择:** 启动参数 `--disable-blink-features=AutomationControlled` + `--excludeSwitches=enable-automation`。

**理由:** 基本反检测足够大部分测试场景。深度反检测（CDP 泄漏修补）留给后续迭代。

## Risks / Trade-offs

### [风险] chromiumoxide 维护活跃度
→ 缓解: chromiumoxide 是当前 Rust CDP 首选，无更好替代；必要时可 fork 维护

### [风险] CDP accessibility tree 节点数量大时性能
→ 缓解: snapshot 默认截断（如 >500 节点），提供 `--full` 选项

### [权衡] chromiumoxide vs 直接 CDP WebSocket
→ chromiumoxide 封装了协议握手/事件分发/错误恢复，不重复造轮子
