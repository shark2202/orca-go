//go:build cef

package main

import (
	"fmt"
	"os"

	"github.com/orca/go-orca/internal/cef"
)

// preInit handles CEF subprocess detection before cobra parses flags.
// CEF spawns helper processes with --type=... args that cobra doesn't understand.
// This must run first: if we're a subprocess, ExecuteProcess blocks until exit.
func preInit() {
	// Windows loads libcef.dll dynamically before any CEF call — zig cc cannot
	// link MSVC's libcef.lib at build time, so resolution happens at runtime.
	// On Linux/macOS this is a no-op (the library is linked via #cgo LDFLAGS).
	if !cef.Load() {
		fmt.Fprintln(os.Stderr, "go-orca: failed to load libcef — set CEF_DIR or place it next to the binary")
		os.Exit(1)
	}
	exitCode := cef.ExecuteProcess()
	if exitCode >= 0 {
		os.Exit(exitCode)
	}
}
