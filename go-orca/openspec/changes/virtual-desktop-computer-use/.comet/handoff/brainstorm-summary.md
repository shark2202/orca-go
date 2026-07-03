# Brainstorm Summary

- Change: virtual-desktop-computer-use
- Date: 2026-07-03

## 确认的技术方案

双进程模型，同一二进制不同子命令：
- **Daemon**（控制面，SYSTEM 权限）: `go-orca serve` — desktop.Manager 管理 RDP session 生命周期、本地用户账户、wfreerdp 子进程、agent 进程注入（WTS API）、named pipe 客户端、RPC+WS 对外接口
- **Agent**（数据面，RDP session 内）: `go-orca desktop-agent --pipe <id>` — named pipe server，接收指令执行 COM UI Automation / CopyFromScreen / SendInput

关键决策：
1. Phase 1 架构: Windows RDP + Go-native Win32（坚持 OpenSpec design.md 方向）
2. Agent 部署: WTSQueryUserToken + CreateProcessAsUser 注入同二进制到 RDP session
3. wfreerdp 分发: 预编译二进制捆绑到 release（Apache 2.0 合法，+~10MB）
4. 用户账户: 按需 NetUserAdd 创建（随机密码）/ NetUserDel 删除
5. COM 线程: STA + 专用线程（runtime.LockOSThread + CoInitializeEx），所有 UIA 调用通过 channel 序列化
6. 元素树: 懒加载 + 路径导航（get-app-state 返回 1 层，click/type 按需 RuntimeId 定位）

## 关键取舍与风险

- **Windows-only Phase 1**: 跳过 Linux Xvnc + VNC 路径（研究文档推荐的 MVP），换取 100% 原生桌面等价 + zero CGO。Phase 2 需补充跨平台支持。
- **SYSTEM 权限依赖**: Daemon 必须 SYSTEM 运行（SE_TCB_NAME for WTSQueryUserToken）。非 SYSTEM 环境下功能不可用。
- **wfreerdp 外部依赖**: 虽捆绑分发，但 wfreerdp 版本兼容性/升级需维护。
- **COM STA 序列化**: 所有 UIA 调用序列化到单线程，大元素树遍历可能阻塞，但有 100ms/帧 screencast 帧率限制可接受。
- **无 CI 测试**: Win32/COM/RDP 无法在 CI 跑，依赖手动验证，有遗漏风险。

## 测试策略

分层测试金字塔：
- **单元测试**（~70%，`go test` 全平台）: SessionManager 状态机、pipe 协议序列化、UIA 元素树处理（mock）、JPEG 编码、CLI 参数。TDD。
- **集成测试**（~20%，`go test -tags=integration`，`//go:build windows`）: COM UIA 对真实 Notepad/Calculator、CopyFromScreen、SendInput、WTS API、NetUserAdd/Del
- **E2E**（~10%，`go test -tags=e2e`）: create→agent→screenshot→click→type→verify→kill 全流程

无 CI 自动化，合并前本地 Windows 手动验证。

## Spec Patch

无。OpenSpec specs/ 目录为空，brainstorming 未发现需补充的验收场景（测试策略在 Design Doc 中详述）。
