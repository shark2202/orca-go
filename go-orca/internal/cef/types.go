// Non-CGo type definitions for CEF package.
// Split from cef.go so these types are available even when CGo is disabled
// (e.g. cross-compiling with CGO_ENABLED=0 for syntax checking).

package cef

// Paths holds CEF runtime resource locations.
type Paths struct {
	FrameworkDir   string // dir containing libcef.so/dll (or .framework on macOS)
	ResourcesDir   string // icudtl.dat, *.pak files
	LocalesDir     string // locales/*.pak
	SubprocessPath string // path to executable for CEF helper subprocesses
}
