//go:build cef

package main

import (
	"os"

	"github.com/orca/go-orca/internal/cef"
)

// preInit handles CEF subprocess detection before cobra parses flags.
// CEF spawns helper processes with --type=... args that cobra doesn't understand.
// This must run first: if we're a subprocess, ExecuteProcess blocks until exit.
func preInit() {
	exitCode := cef.ExecuteProcess()
	if exitCode >= 0 {
		os.Exit(exitCode)
	}
}
