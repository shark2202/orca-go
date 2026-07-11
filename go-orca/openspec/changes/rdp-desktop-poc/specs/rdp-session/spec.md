## ADDED Requirements

### Requirement: 创建 RDP 虚拟桌面会话
系统 SHALL 支持通过 `orca desktop create --project <name>` 创建 RDP 虚拟桌面会话，包括：创建本地 Windows 用户账户、将该账户加入 Remote Desktop Users 组、启动 wfreerdp 连接 localhost:3389。

#### Scenario: 成功创建 RDP 会话
- **WHEN** 用户执行 `orca desktop create --project test`
- **THEN** 系统创建本地用户账户 `orca-test-<id>`，启动 wfreerdp 进程，返回 desktop ID

#### Scenario: wfreerdp 连接成功
- **WHEN** wfreerdp 进程启动后
- **THEN** 通过 WTS 枚举发现新的 RDP 会话，会话状态为 Active

### Requirement: 在 RDP 会话内注入 agent 子进程
系统 SHALL 支持在 RDP 会话内启动 agent 子进程，通过 `WTSQueryUserToken` + `CreateProcessAsUserW` 实现。

#### Scenario: agent 进程启动成功
- **WHEN** RDP 会话已 active
- **THEN** agent 子进程在该会话内运行，通过 Named Pipe 与 daemon 建立连接

### Requirement: 终止 RDP 会话
系统 SHALL 支持通过 `orca desktop kill --desktop <id>` 终止会话，包括 WTSLogoffSession + NetUserDel 清理。

#### Scenario: 成功终止会话
- **WHEN** 用户执行 `orca desktop kill --desktop d1`
- **THEN** RDP 会话终止，agent 进程退出，用户账户删除

### Requirement: 列举桌面会话
系统 SHALL 支持通过 `orca desktop list` 返回所有活跃桌面会话。

#### Scenario: 返回会话列表
- **WHEN** 用户执行 `orca desktop list`
- **THEN** 返回包含 desktop ID、project、status 的列表
