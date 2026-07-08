# Orca 安装手册

> 版本 0.1.0 | 支持 Windows / Linux / macOS

## 1. 安装方式总览

| 方式 | 适用场景 | 需要源码 | 需要编译 |
|------|---------|---------|---------|
| 预编译包 | 生产部署 | ❌ | ❌ |
| cargo install | 开发者 | ✅ (或 git) | ✅ |
| 源码构建 | 定制/调试 | ✅ | ✅ |

## 2. 预编译包安装

### 2.1 Windows

```powershell
# 步骤1: 下载并解压
Invoke-WebRequest -Uri "https://releases.orca.dev/orca-0.1.0-x86_64-windows.zip" -OutFile orca.zip
Expand-Archive orca.zip -DestinationPath C:\orca

# 步骤2: 加入 PATH
$env:PATH += ";C:\orca"
# 永久:
[Environment]::SetEnvironmentVariable("PATH", $env:PATH + ";C:\orca", "User")

# 步骤3: 验证
go-orca --version
# 输出: orca 0.1.0
```

### 2.2 Linux

```bash
# 步骤1: 下载并解压
curl -LO https://releases.orca.dev/orca-0.1.0-x86_64-linux.tar.gz
tar xzf orca-0.1.0-x86_64-linux.tar.gz

# 步骤2: 安装二进制
sudo cp orca-0.1.0-x86_64-linux/usr/local/bin/orca /usr/local/bin/

# 步骤3: 安装 systemd unit (可选，用于守护进程模式)
sudo cp orca-0.1.0-x86_64-linux/usr/lib/systemd/system/orca.service /usr/lib/systemd/system/
sudo systemctl daemon-reload

# 步骤4: 验证
go-orca --version
```

### 2.3 macOS

```bash
# 方式A: .dmg 安装
# 双击 orca-0.1.0-macos.dmg → 拖入 Applications

# 方式B: Homebrew (如已添加 tap)
brew install orca

# 验证
go-orca --version
```

## 3. cargo install 安装

```bash
# 从本地源码
cd go-orca
cargo install --path crates/daemon

# 从 git 仓库
cargo install --git <repo-url> --branch feature/20260708/rust-daemon-core

# 安装位置
# Linux/macOS: ~/.cargo/bin/orca
# Windows:     %USERPROFILE%\.cargo\bin\orca.exe

# 确保 ~/.cargo/bin 在 PATH 中
echo $PATH | grep cargo || echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> ~/.bashrc
```

## 4. 源码构建安装

```bash
# 完整步骤
git clone <repo-url> go-orca
cd go-orca
git checkout feature/20260708/rust-daemon-core

# 构建 + 测试
cargo build --release
cargo test

# 安装到系统路径
sudo cp target/release/go-orca /usr/local/bin/

# 或用 cargo install
cargo install --path crates/daemon
```

## 5. 首次运行验证

安装完成后，按以下步骤验证：

```bash
# 1. 版本检查
go-orca --version
# 预期: orca 0.1.0

# 2. 帮助信息
go-orca --help
# 预期: 显示所有子命令 (serve, project, status, terminal, browser, desktop, computer)

# 3. 启动守护进程
go-orca serve
# 预期: 前台运行，输出监听 socket 路径

# 4. 另一终端检查状态
go-orca status
# 预期: 返回 daemon 运行状态

# 5. 创建测试项目
go-orca project create --name test --cwd /tmp --headless --json
# 预期: 返回项目 JSON

# 6. 列出项目
go-orca project list --json
# 预期: [{"name":"test","cwd":"/tmp","headless":true,...}]

# 7. 清理
go-orca project delete --name test --json
```

## 6. 卸载

```bash
# 预编译包安装
sudo rm /usr/local/bin/orca          # Linux/macOS
Remove-Item C:\orca\orca.exe         # Windows

# cargo install 安装
cargo uninstall orca

# 清理数据目录
rm -rf ~/.local/share/orca           # Linux (XDG)
rm -rf ~/Library/Application\ Support/orca  # macOS
Remove-Item -Recurse "$env:APPDATA\orca"    # Windows

# 或使用 ORCA_HOME
rm -rf $ORCA_HOME
```

## 7. 依赖运行时

Orca 主二进制**无外部运行时依赖**（静态链接 Rust std）。但以下功能需要外部程序：

| 功能 | 依赖 | 检测方式 |
|------|------|---------|
| 浏览器控制 (C3) | Chrome/Chromium | `which chrome` 或 `CHROME_PATH` 环境变量 |
| CEF GUI (C4) | CEF runtime | `cef-bridge` feature `cef_native` |
| PTY 终端 (C2) | 系统 PTY | 内核自带，无需额外安装 |

### Chrome/Chromium 安装（浏览器控制需要）

```bash
# Linux
sudo apt install chromium-browser    # Debian/Ubuntu
sudo dnf install chromium            # Fedora

# macOS
brew install --cask chromium

# Windows — 已有 Chrome 即可，或设置:
set CHROME_PATH=C:\Program Files\Google\Chrome\Application\chrome.exe
```
