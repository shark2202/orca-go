# internal/cef — CGo binding to CEF C API

Embeds Chromium in go-orca via CEF's C API, with a thin CGo bridge.
Based on [cefcapi](https://github.com/cztomczak/cefcapi) patterns.

## Files

| File | Lines | Role |
|------|-------|------|
| `bridge.c` | 151 | C bridge: 4-function refcounting, `on_before_command_line_processing`, `life_span_handler`, 8 exported functions |
| `cef.go` | 106 | Go API: ExecuteProcess, Initialize, CreateBrowser, RunMessageLoop, etc. |
| `bundle_darwin.go` | 172 | macOS: .app bundle creation, Helper apps, CEF path resolution |
| `bundle_other.go` | 29 | Linux/Windows: stubs (not yet implemented) |

## Build

Two modes via build tags:

```bash
# Webview mode (default, no CEF dependency)
go build -o go-orca .

# CEF mode (requires CEF headers + library)
export CEF_DIR=/path/to/cef/Release
export CGO_CFLAGS="-I$CEF_DIR/../include"
export CGO_LDFLAGS="-L$CEF_DIR -lcef"
go build -tags cef -o go-orca-cef .
```

## Runtime

CEF framework must be discoverable. Resolution order:
1. `CEF_DIR` env var → `$CEF_DIR/Chromium Embedded Framework.framework/`
2. `$GO_ORCA_HOME/cef/` → bundled CEF

On macOS, `EnsureBundle()` creates a `.app` bundle with the binary,
CEF framework, and Helper apps, then re-execs. This is required for
CEF's subprocess model.

## Key design decisions

### 4-function fake refcounting

CEF's `cef_base_ref_counted_t` has 4 function pointers: `add_ref`,
`release`, `has_one_ref`, `has_at_least_one_ref`. All are no-op (return
1). This is the cefcapi pattern — most client handlers can outlive
`cef_shutdown`, so real reference counting is unnecessary.

### `on_before_command_line_processing` → `--in-process-gpu`

Injects `--in-process-gpu` + `--no-sandbox` into CEF's command line.
This runs GPU code in the main process, avoiding the need for a
separate GPU Helper subprocess. On macOS, Helper subprocesses require
proper code signing — `--in-process-gpu` bypasses this entirely.

### `life_span_handler.on_before_close` → `cef_quit_message_loop`

When the browser window closes, calls `cef_quit_message_loop()` for
clean exit.

### `preInit` before cobra

CEF subprocesses pass `--type=gpu-process` etc. that cobra doesn't
understand. `preInit` calls `cef.ExecuteProcess()` before cobra parses
flags. Build-tagged: `preinit_cef.go` (`//go:build cef`) vs
`preinit_default.go` (no-op).

## Status

- ✅ macOS: working (window creates, no GPU crash, process stable)
- ❌ Linux: `bundle_other.go` stub only
- ❌ Windows: `bundle_other.go` stub only
