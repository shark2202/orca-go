// Package paths resolves go-orca's home directory from $GO_ORCA_HOME,
// defaulting to ~/.go-orca. All on-disk state (config, sessions, browser
// data, unix socket) lives under this root.
package paths

import (
	"os"
	"path/filepath"
)

// Home returns the go-orca root directory: $GO_ORCA_HOME or ~/.go-orca.
func Home() string {
	if h := os.Getenv("GO_ORCA_HOME"); h != "" {
		return h
	}
	return filepath.Join(os.Getenv("HOME"), ".go-orca")
}
