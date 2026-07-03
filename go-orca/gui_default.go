//go:build !cef

package main

import "fmt"

// preInit is a no-op when CEF is not enabled.
func preInit() {}

// openWindow returns an error — GUI requires CEF build (-tags cef).
func openWindow(url string, port int) error {
	return fmt.Errorf("GUI not available in this build. Rebuild with: go build -tags cef")
}
