# Orca 打包手册

> 版本 0.1.0 | 覆盖 Windows / Linux / macOS

## 1. 打包策略

Orca 采用 **单二进制 + 配置目录** 的打包模型，无额外动态依赖：

| 组成 | 内容 |
|------|------|
| 主二进制 | `go-orca` (release build) |
| 配置目录 | `$ORCA_HOME/` (运行时自动创建) |
| 数据文件 | `projects.json`, `orca.sock` (运行时生成) |

## 2. Release 构建 + Strip

```bash
cd go-orca

# 步骤1: Release 构建
cargo build --release

# 步骤2: Strip (Linux/macOS)
strip target/release/go-orca

# 步骤3: 验证二进制
./target/release/go-orca --version
# 输出: orca 0.1.0
```

### Cargo.toml profile.release（workspace 级）

当前 workspace `Cargo.toml` 使用默认 release profile。如需更激进优化，可添加：

```toml
[profile.release]
opt-level = 3
lto = true
codegen-units = 1
strip = true
```

## 3. 各平台打包格式

### 3.1 Windows — ZIP 包

```powershell
# 构建产物
$binary = "target\release\orca.exe"

# 创建 ZIP
Compress-Archive -Path $binary -DestinationPath "orca-0.1.0-x86_64-windows.zip"

# 验证
Expand-Archive "orca-0.1.0-x86_64-windows.zip" -DestinationPath test_unpack
test_unpack\orca.exe --version
```

**包内容**:
```
orca-0.1.0-x86_64-windows.zip
└── orca.exe          (~1.5-2 MB, 单文件自包含)
```

### 3.2 Linux — tar.gz + systemd unit

```bash
# 构建
cargo build --release --target x86_64-unknown-linux-gnu
strip target/x86_64-unknown-linux-gnu/release/orca

# 打包
mkdir -p orca-0.1.0-x86_64-linux/usr/local/bin
cp target/x86_64-unknown-linux-gnu/release/orca orca-0.1.0-x86_64-linux/usr/local/bin/

# systemd unit 文件 (见运维手册)
cp docs/orca.service orca-0.1.0-x86_64-linux/usr/lib/systemd/system/

tar czf orca-0.1.0-x86_64-linux.tar.gz orca-0.1.0-x86_64-linux/
```

**包内容**:
```
orca-0.1.0-x86_64-linux.tar.gz
└── orca-0.1.0-x86_64-linux/
    ├── usr/local/bin/orca
    └── usr/lib/systemd/system/orca.service
```

### 3.3 macOS — .app bundle（CEF 模式）

```bash
# 构建
cargo build --release --target aarch64-apple-darwin  # 或 x86_64
strip target/release/go-orca

# 创建 .app 结构 (CEF 嵌入需要)
mkdir -p Orca.app/Contents/MacOS
mkdir -p Orca.app/Contents/Frameworks
mkdir -p Orca.app/Contents/Resources
cp target/release/go-orca Orca.app/Contents/MacOS/

# Info.plist (见附录 A)
cp docs/Info.plist Orca.app/Contents/

# 打包为 dmg (需 create-dmg 工具)
create-dmg Orca.app orca-0.1.0-macos.dmg
```

## 4. Cargo Install 方式（开发者打包）

```bash
# 直接从源码安装到 ~/.cargo/bin/
cargo install --path crates/daemon

# 或从 git repo
cargo install --git <repo-url> --branch feature/20260708/rust-daemon-core

# 安装后二进制位置
# Linux/macOS: ~/.cargo/bin/orca
# Windows:     %USERPROFILE%\.cargo\bin\orca.exe
```

## 5. 包校验

每个发布包必须通过以下校验：

| 校验项 | 命令 | 预期 |
|--------|------|------|
| 版本号 | `go-orca --version` | `go-orca 0.1.0` |
| 启动 | `go-orca serve` | 无报错，监听 socket |
| 状态 | `go-orca status` | 返回 JSON 状态 |
| 项目管理 | `go-orca project list --json` | 返回 `[]` 或项目列表 |
| 测试 | `cargo test --release` | 212 passed, 0 failed |

## 6. 版本号规则

遵循 workspace `Cargo.toml` 中的 `workspace.package.version`：
- 当前: `0.1.0`
- 格式: `MAJOR.MINOR.PATCH` (SemVer)
- 包名格式: `go-orca-{version}-{arch}-{platform}.{ext}`

---

### 附录 A: Info.plist (macOS)

```xml
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleName</key><string>Orca</string>
    <key>CFBundleDisplayName</key><string>Orca Automation Workbench</string>
    <key>CFBundleIdentifier</key><string>com.orca.daemon</string>
    <key>CFBundleVersion</key><string>0.1.0</string>
    <key>CFBundleShortVersionString</key><string>0.1.0</string>
    <key>CFBundleExecutable</key><string>go-orca</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>LSMinimumSystemVersion</key><string>10.15</string>
</dict>
</plist>
```
