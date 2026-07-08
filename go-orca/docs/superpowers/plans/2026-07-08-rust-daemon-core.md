---
change: rust-daemon-core
design-doc: docs/superpowers/specs/2026-07-08-rust-daemon-core-design.md
base-ref: 0dd46b14a0c691e3f9e925df3f925e7663c9034f
---

# Rust Daemon Core (C1) Implementation Plan

> **For Claude:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task.

**Goal:** Build the Rust daemon core: workspace scaffold, project management, RPC protocol, handler framework, CLI command tree, and cross-platform lifecycle.

**Architecture:** 3-crate Cargo workspace (`paths`, `project`, `daemon`). Single `orca` binary with `serve` (daemon) and `project`/`status` (CLI client) subcommands. Newline-JSON RPC over Unix domain socket (Unix) / named pipe (Windows).

**Tech Stack:** Rust, tokio (full), serde/serde_json, clap (derive), chrono, uuid, thiserror, scopeguard.

---

## Task 1: Workspace & Crate Scaffold (tasks 1.1-1.5)

**Files:**
- Create: `Cargo.toml` (workspace root)
- Create: `crates/paths/Cargo.toml` + `crates/paths/src/lib.rs`
- Create: `crates/project/Cargo.toml` + `crates/project/src/lib.rs`
- Create: `crates/daemon/Cargo.toml` + `crates/daemon/src/main.rs`

Create the 3-crate workspace with dependency graph: `daemon → project → paths`. Verify `cargo build` compiles.

## Task 2: Data Model & Project Management (tasks 2.1-2.4)

**Files:**
- Create: `crates/project/src/model.rs` — `Project { name, cwd, headless, created_at }`
- Create: `crates/project/src/manager.rs` — `ProjectManager` with load/save/create/list/delete/update
- Create: `crates/paths/src/lib.rs` — `OrcaHome` with init(), socket_path(), pid_path()

Unit tests: ProjectManager CRUD round-trip, empty file recovery, atomic write. OrcaHome path resolution per platform.

## Task 3: RPC Protocol (tasks 3.1-3.4)

**Files:**
- Create: `crates/daemon/src/rpc.rs` — `RpcRequest`, `RpcResponse`, `RpcError`, `RpcServer`, `RpcClient`

Newline-JSON framing. Per-connection tokio task. Error handling for parse errors, unknown methods, connection cleanup.

## Task 4: Handler Framework (tasks 4.1-4.5)

**Files:**
- Create: `crates/daemon/src/handler.rs` — `Handler` trait, `HandlerRegistry`
- Create: `crates/daemon/src/project_handler.rs` — project.* CRUD delegation
- Create: `crates/daemon/src/status_handler.rs` — status (version + pid + uptime)
- Placeholder handlers for terminal.*/browser.*/desktop.*/computer.*

Two-layer routing: exact match → prefix match. UNIT_NOT_FOUND fallback.

## Task 5: CLI Command Tree (tasks 5.1-5.7)

**Files:**
- Create: `crates/daemon/src/cli.rs` — clap derive Parser with subcommands

Commands: `serve [--fork]`, `project {create,list,delete,update}`, `status`. `--json` flag for machine-readable output.

## Task 6: RPC Client (tasks 6.1-6.4)

**Files:**
- Modify: `crates/daemon/src/rpc.rs` — add `RpcClient` with connect/send/timeout
- Create: `tests/cli_integration.rs` — daemon start → project create → list → delete → shutdown

5s timeout. "daemon not running" hint on connection failure.

## Task 7: Graceful Shutdown & Lifecycle (tasks 7.1-7.4)

**Files:**
- Modify: `crates/daemon/src/main.rs` — signal handling, CancellationToken, PID file
- Create: `crates/daemon/src/lifecycle.rs` — PID check, --fork, shutdown sequence

Ctrl+C + SIGTERM. Cancel → reject new → wait in-flight (5s) → cleanup socket+PID. --fork via daemonize (Unix) / spawn+detach (Windows).

## Task 8: Cross-Platform (tasks 8.1-8.5)

**Files:**
- Modify: `crates/daemon/src/rpc.rs` — cfg(windows) named pipe branch
- Modify: `crates/paths/src/lib.rs` — platform path tests

Windows `\\.\pipe\orca` named pipe. Three-platform build verification.
