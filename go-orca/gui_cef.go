//go:build cef

package main

import (
	"fmt"
	"runtime"

	"github.com/orca/go-orca/internal/cef"
)

// openWindow opens a CEF embedded Chromium browser window.
// preInit (in preinit_cef.go) handles CEF subprocess detection before cobra.
func openWindow(url string, port int) error {
	// macOS: CEF requires .app bundle. EnsureBundle creates one + re-execs.
	if runtime.GOOS == "darwin" {
		if err := cef.EnsureBundle(); err != nil {
			return fmt.Errorf("CEF bundle: %w", err)
		}
	}

	// Start daemon AFTER EnsureBundle (avoids port conflict on re-exec)
	go func() {
		if err := runDaemon(port); err != nil {
			fmt.Printf("daemon error: %v\n", err)
		}
	}()
	waitForHTTP(url, 30)

	// CEF message loop must run on main thread
	runtime.LockOSThread()

	p := cef.BundlePaths()
	if !cef.Initialize(p) {
		return fmt.Errorf("CEF initialization failed")
	}

	cef.CreateBrowser(url, 1200, 800)

	// Blocking message loop — matches CEF's expected usage pattern.
	// DoMessageLoopWork (polling) caused GPU process retry storms on macOS.
	cef.RunMessageLoop()
	return nil
}
