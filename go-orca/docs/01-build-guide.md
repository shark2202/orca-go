# Orca 构建手册

> 版本 0.1.0 | Rust Edition 2021 | MIT License

## 1. 前置依赖

| 依赖 | 最低版本 | 用途 | 安装方式 |
|------|---------|------|---------|
| Rust toolchain | 1.75+ | 编译器 | `rustup init` → stable |
| Cargo | 随 Rust | 构建系统 | 同上 |
| tokio | 1.x (workspace) | 异步运行时 | Cargo 自动拉取 |
| portable-pty | 0.8 | PTY 抽象层 | Cargo 自动拉取 |
| vte | 0.14 | ANSI/VTE 解析 | Cargo 自动拉取 |
| iced | 0.13 | GUI 框架 | Cargo 自动拉取 |
| chromiumoxide | 0.7 | CDP 浏览器控制 | Cargo 自动拉取 |

### 平台特异依赖

| 平台 | 依赖 | 用途 |
|------|------|------|
| Linux | `libx11-dev`, `libxcb1-dev` | iced GUI 渲染 |
| macOS | Xcode Command Line Tools | iced + CEF |
| Windows | Windows SDK | Win32 API (`windows` crate) |

## 2. 获取源码

```bash
git clone <repo-url> go-orca
cd go-orca
git checkout feature/20260708/rust-daemon-core
```

## 3. 构建命令

### 3.1 Debug 构建（开发用）

```bash
cargo build
# 产物: target/debug/go-orca.exe
```

### 3.2 Release 构建（生产用）

```bash
cargo build --release
# 产物: target/release/go-orca.exe
# 优化: LTO + strip 自动由 profile.release 控制
```

### 3.3 单 crate 构建

```bash
cargo build -p daemon        # 仅构建 daemon 二进制
cargo build -p terminal      # 仅构建 terminal 库
cargo build -p browser       # 仅构建 browser 库
cargo build -p gui           # 仅构建 gui 库
cargo build -p cef-bridge    # 仅构建 cef-bridge 库
```

### 3.4 跨平台交叉编译

```bash
# Linux → Windows (需 x86_64-pc-windows-msvc target)
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc

# macOS → Linux (需 x86_64-unknown-linux-gnu target)
rustup target add x86_64-unknown-linux-gnu
cargo build --release --target x86_64-unknown-linux-gnu
```

## 4. 构建产物

| 产物 | 路径 | 说明 |
|------|------|------|
| `go-orca` (debug) | `target/debug/go-orca[.exe]` | 含调试符号，体积 ~3.5 MB |
| `go-orca` (release) | `target/release/go-orca[.exe]` | 优化二进制，体积 ~1.5-2 MB |
| 库 (.rlib) | `target/{debug,release}/deps/` | 各 crate 编译中间产物 |

## 5. 测试

```bash
# 全量测试
cargo test

# 单 crate 测试
cargo test -p daemon        # 6 tests
cargo test -p terminal      # 44 tests (40 unit + 4 integration)
cargo test -p browser       # 21 tests (3 ignored — 需 Chrome)
cargo test -p gui           # 135 tests
cargo test -p cef-bridge    # 6 tests

# 仅单元测试（跳过集成测试）
cargo test --lib

# 显示测试输出
cargo test -- --nocapture
```

### 已知 ignored 测试

- `browser` crate 有 3 个 `#[ignore]` 测试，需要真实 Chrome/Chromium 进程运行。
- 在 CI 中需配置 `CHROME_PATH` 环境变量或安装 headless Chrome 才能通过。

## 6. 代码检查

```bash
cargo clippy              # Lint
cargo fmt --check         # 格式检查
cargo check               # 快速编译检查（不生成二进制）
```

## 7. Workspace 结构

```
go-orca/
├── Cargo.toml              # workspace 根
├── crates/
│   ├── paths/              # ORCA_HOME 路径解析 (1 src, 158 LoC)
│   ├── project/            # 项目 CRUD 管理 (3 src, 277 LoC)
│   ├── daemon/             # 核心守护进程 + CLI (7 src, 1158 LoC)
│   ├── terminal/           # PTY + VTE 终端 (7 src + 1 test, 1527 LoC)
│   ├── browser/            # CDP 浏览器控制 (6 src + 1 test, 861 LoC)
│   ├── gui/                # iced GUI (12 src, 3700 LoC)
│   └── cef-bridge/         # CEF 嵌入桥接 (3 src, 243 LoC)
├── target/                 # 构建产物
└── docs/                   # 文档（本目录）
```

**总计：39 src + 2 test files，7,924 行 Rust 代码，212 tests**
