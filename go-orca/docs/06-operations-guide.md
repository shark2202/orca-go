# Orca 运维手册

> 版本 0.1.0 | 部署 / 监控 / 故障排查 / 备份恢复

## 1. 部署模式

### 1.1 前台模式（开发/调试）

```bash
go-orca serve
# Ctrl+C 退出
# 日志输出到 stdout/stderr
```

### 1.2 后台模式（生产推荐）

```bash
# 启动
go-orca serve --fork

# 验证
go-orca status
# 输出: running=true, pid=xxxxx

# 停止
kill $(cat $ORCA_HOME/orca.pid)
# 或
pkill -f "go-orca serve"
```

### 1.3 systemd 服务（Linux 生产推荐）

创建 `/etc/systemd/system/orca.service`：

```ini
[Unit]
Description=Orca Automation Workbench Daemon
After=network.target
Wants=network-online.target

[Service]
Type=forking
ExecStart=/usr/local/bin/orca serve --fork
ExecStop=/bin/kill -TERM $MAINPID
PIDFile=%h/.local/share/orca/orca.pid
Restart=on-failure
RestartSec=5
StartLimitBurst=3
StartLimitIntervalSec=60

# 安全加固
User=orca
Group=orca
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=read-only
ReadWritePaths=%h/.local/share/orca
PrivateTmp=true

# 环境变量
Environment=ORCA_HOME=%h/.local/share/orca
Environment=RUST_LOG=orca=info
Environment=CHROME_PATH=/usr/bin/chromium-browser

[Install]
WantedBy=multi-user.target
```

**操作命令**:

```bash
sudo systemctl daemon-reload
sudo systemctl enable orca       # 开机自启
sudo systemctl start orca        # 启动
sudo systemctl stop orca         # 停止
sudo systemctl restart orca      # 重启
sudo systemctl status orca       # 状态
journalctl -u go-orca -f            # 实时日志
```

### 1.4 Windows 服务（nssm）

```powershell
# 安装 nssm (Non-Sucking Service Manager)
# https://nssm.cc/

nssm install Orca "C:\orca\orca.exe" "serve"
nssm set Orca AppEnvironmentExtra ORCA_HOME=C:\ProgramData\orca
nssm set Orca AppStdout C:\ProgramData\orca\logs\orca.log
nssm set Orca AppStderr C:\ProgramData\orca\logs\orca-error.log
nssm set Orca Start SERVICE_AUTO_START

nssm start Orca
nssm status Orca
nssm stop Orca
nssm remove Orca
```

## 2. 监控

### 2.1 健康检查

```bash
# 方式1: CLI
go-orca status --json
# 检查 "running": true

# 方式2: Socket 探测
test -S $ORCA_HOME/orca.sock && echo "OK" || echo "DOWN"

# 方式3: RPC ping
echo '{"jsonrpc":"2.0","id":1,"method":"system.status","params":{}}' | \
  socat - UNIX-CONNECT:$ORCA_HOME/orca.sock
```

### 2.2 进程监控

```bash
# PID 存活检查
pid=$(cat $ORCA_HOME/orca.pid 2>/dev/null)
[ -n "$pid" ] && kill -0 "$pid" 2>/dev/null && echo "ALIVE" || echo "DEAD"

# 资源占用
ps -p "$pid" -o pid,vsz,rss,%cpu,%mem,etime
```

### 2.3 日志

```bash
# 日志位置
$ORCA_HOME/logs/orca.log

# 实时跟踪
tail -f $ORCA_HOME/logs/orca.log

# systemd 日志
journalctl -u go-orca --since "1 hour ago"

# 按级别过滤
journalctl -u go-orca -p err          # 仅错误
journalctl -u go-orca -p warning      # 警告及以上
```

### 2.4 监控指标（推荐 Prometheus + Grafana）

Orca 暴露以下可抓取指标（通过 RPC `system.metrics`）：

| 指标 | 类型 | 说明 |
|------|------|------|
| `orca_uptime_seconds` | gauge | 运行时长 |
| `orca_projects_total` | gauge | 项目总数 |
| `orca_sessions_total` | gauge | 活跃会话数 |
| `orca_rpc_requests_total` | counter | RPC 请求总数 |
| `orca_rpc_errors_total` | counter | RPC 错误总数 |
| `orca_browser_pages_total` | gauge | 浏览器页面数 |

## 3. 故障排查

### 3.1 常见问题

#### Daemon 无法启动

```bash
# 检查1: 端口/socket 冲突
ls -la $ORCA_HOME/orca.sock
# 如果存在但 daemon 未运行 → 删除残留
rm $ORCA_HOME/orca.sock

# 检查2: 权限
ls -la $ORCA_HOME/
# 确保 orca 用户有读写权限

# 检查3: 前台启动看详细错误
RUST_LOG=debug go-orca serve
```

#### Socket 连接被拒

```bash
# 确认 daemon 运行
go-orca status

# 确认 socket 文件存在
ls -la $ORCA_HOME/orca.sock

# 确认权限
# socket 文件应属于运行 orca 的用户
```

#### Chrome 启动失败

```bash
# 检查 Chrome 路径
which chrome || which chromium
echo $CHROME_PATH

# 手动测试 Chrome
$CHROME_PATH --version

# headless 模式测试
$CHROME_PATH --headless --disable-gpu --dump-dom about:blank
```

#### 项目操作失败

```bash
# 检查 projects.json 完整性
cat $ORCA_HOME/projects.json | python3 -m json.tool

# 如果损坏 → 备份后删除，daemon 会自动创建空文件
cp $ORCA_HOME/projects.json $ORCA_HOME/projects.json.bak
echo '[]' > $ORCA_HOME/projects.json
```

### 3.2 退出码诊断

| 退出码 | 原因 | 排查 |
|--------|------|------|
| 0 | 正常退出 | — |
| 1 | CLI 错误 | 检查命令参数 |
| 2 | 连接错误 | 确认 daemon 运行 + socket 存在 |
| 101 | 初始化失败 | 检查 ORCA_HOME 权限 |
| 102 | Socket 监听失败 | 检查端口冲突 + 残留 socket |
| 130 | SIGINT (Ctrl+C) | 正常中断 |

### 3.3 调试模式

```bash
# 最大日志级别
RUST_LOG=trace go-orca serve

# 仅特定模块
RUST_LOG=orca::terminal=trace,orca::browser=debug go-orca serve

# tokio 运行时调试
RUST_LOG=tokio=trace go-orca serve
```

## 4. 备份与恢复

### 4.1 备份

```bash
# 完整备份
tar czf orca-backup-$(date +%Y%m%d).tar.gz \
  -C $ORCA_HOME \
  projects.json \
  logs/

# 仅项目数据
cp $ORCA_HOME/projects.json orca-projects-$(date +%Y%m%d).json
```

### 4.2 恢复

```bash
# 停止 daemon
go-orca status && kill $(cat $ORCA_HOME/orca.pid)

# 恢复数据
tar xzf orca-backup-20260708.tar.gz -C $ORCA_HOME

# 重启
go-orca serve --fork
```

### 4.3 projects.json 损坏修复

```bash
# 方案1: 从备份恢复
cp $ORCA_HOME/projects.json.bak $ORCA_HOME/projects.json

# 方案2: 手动修复 JSON
python3 -c "
import json, sys
try:
    data = json.load(open('$ORCA_HOME/projects.json'))
    json.dump(data, open('$ORCA_HOME/projects.json', 'w'), indent=2)
    print('OK')
except json.JSONDecodeError as e:
    print(f'ERROR at line {e.lineno}: {e.msg}')
"

# 方案3: 重置为空
echo '[]' > $ORCA_HOME/projects.json
```

## 5. 升级

### 5.1 滚动升级（零停机）

```bash
# 1. 下载新版本
curl -LO https://releases.orca.dev/orca-0.2.0-x86_64-linux.tar.gz

# 2. 解压到临时位置
tar xzf orca-0.2.0-x86_64-linux.tar.gz

# 3. 原子替换二进制
sudo cp orca-0.2.0-x86_64-linux/usr/local/bin/orca /usr/local/bin/orca.new
sudo mv /usr/local/bin/orca.new /usr/local/bin/orca

# 4. 重启 daemon (systemd 会自动拉起)
sudo systemctl restart orca

# 5. 验证
go-orca --version
```

### 5.2 数据迁移

`projects.json` 格式向后兼容。如果新版本引入破坏性变更：

```bash
# 迁移脚本会在首次启动时自动执行
# 备份在 $ORCA_HOME/projects.json.v0.1.0.bak
```

## 6. 安全

### 6.1 Socket 权限

```bash
# 默认: 仅当前用户可连接
ls -la $ORCA_HOME/orca.sock
# srwx------ 1 user user 0 ... orca.sock

# 如需组内共享:
chmod 770 $ORCA_HOME/orca.sock
chgrp orca-users $ORCA_HOME/orca.sock
```

### 6.2 最小权限原则

- 运行用户: 专用 `go-orca` 用户，非 root
- 文件系统: 仅 `$ORCA_HOME` 可写
- 网络: 仅 Unix socket，无 TCP 监听
- PTY: 仅启动指定 shell，无 sudo

### 6.3 审计

```bash
# 操作历史 (通过 RPC system.history)
echo '{"jsonrpc":"2.0","id":1,"method":"system.history","params":{"limit":100}}' | \
  socat - UNIX-CONNECT:$ORCA_HOME/orca.sock
```

## 7. 性能调优

### 7.1 Tokio 运行时

```bash
# 多线程运行时 (默认)
# worker threads = CPU 核心数

# 单线程 (低资源环境)
# 需修改代码: tokio::runtime::Builder::new_current_thread()
```

### 7.2 终端渲染

| 参数 | 默认 | 调优建议 |
|------|------|---------|
| Grid scrollback | 10000 行 | CI 环境可降至 1000 |
| 渲染频率 | 每帧 | Dirty region 优化已内置 |
| PTY buffer | 4096 bytes | 一般无需调整 |

### 7.3 浏览器并发

| 参数 | 默认 | 调优建议 |
|------|------|---------|
| 最大页面数 | 无限制 | 建议限制 10-20 |
| CDP 超时 | 30s | 长页面可增至 60s |
| Chrome 进程 | 每项目一个 | 共享模式可复用 |

## 8. 日常运维清单

| 频率 | 操作 | 命令 |
|------|------|------|
| 每日 | 健康检查 | `go-orca status` |
| 每日 | 日志巡检 | `journalctl -u go-orca -p err --since today` |
| 每周 | 备份 | `tar czf orca-backup-$(date +%Y%m%d).tar.gz -C $ORCA_HOME projects.json` |
| 每周 | 磁盘检查 | `du -sh $ORCA_HOME` |
| 每月 | 版本升级 | 按升级流程操作 |
| 每月 | 日志轮转 | `logrotate /etc/logrotate.d/orca` |
