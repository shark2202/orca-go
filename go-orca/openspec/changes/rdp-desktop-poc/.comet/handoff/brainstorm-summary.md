# Brainstorm Summary

- Change: rdp-desktop-poc
- Date: 2026-07-11

## 确认的技术方案

**方案 A：分层 pipe 协议**——单 Named Pipe 实例，JSON line 协议，帧推送与命令共享连接。

**进程模型：**
- `orca-agent.exe` 独立二进制，在 RDP session 内由 daemon 通过 CreateProcessAsUserW 启动
- daemon 通过 PipeBridge（spawn_blocking 桥接同步 pipe I/O）与 agent 通信
- agent 内部 3 个线程：主线程（pipe 事件循环）、COMThread（STA + IUIAutomation）、ScreencastPump（100ms 截图推送）
- GUI 桌面标签通过 broadcast::Receiver 接收帧流，Timer 驱动 on_paint 渲染

**Pipe 协议：**
- 命令请求：`{"id":N,"method":"...","params":{...}}`
- 命令响应：`{"id":N,"result":{...},"error":null}`
- 帧推送：`{"method":"screencast.frame","jpeg":"<base64>"}`（无 id，fire-and-forget）
- agent 串行处理命令，帧推送由独立线程并发写入（Mutex 保护 pipe handle）

**GUI 交互：**
- 鼠标事件：Panel on_left_down → 等比缩放映射 → PipeBridge → agent SendInput
- 键盘事件：Panel on_char → PipeBridge → agent SendInput
- AI 和人工共用同一条 SendInput 输入注入链路

## 关键取舍与风险

| 取舍/风险 | 缓解 |
|-----------|------|
| 帧推送可能阻塞命令响应 | 帧大小控制 50KB 以内（quality 60 + 降采样），不构成实质阻塞 |
| windows crate v0.58 可能缺 UIA/WTS 绑定 | 第一个 task 做编译验证；缺失时 raw syscall 补 |
| CreateProcessAsUserW 需 SE_TCB_NAME | PoC 手动 AdjustTokenPrivileges；生产化后 SYSTEM 服务 |
| pipe 写入需线程安全 | Mutex<pipe_handle> 保护主线程 + ScreencastPump 并发写入 |
| COM STA 线程 Drop 时 CoUninitialize | Go 版遗漏的 bug，Rust 版用 Drop trait 保证清理 |

## 测试策略

- 单元测试：COMThread channel、SAFEARRAY 解包、坐标缩放、RAII Drop
- 集成测试：Named Pipe 连接、JSON line 协议请求/响应
- E2E：desktop create → agent pipe → get-app-state → click → desktop kill
- 手动验证：GUI 帧渲染 + 鼠标/键盘交互

## Spec Patch

无。OpenSpec delta spec 验收场景已覆盖所有核心需求。
