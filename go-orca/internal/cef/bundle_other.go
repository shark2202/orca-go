//go:build !darwin

package cef

import (
	"fmt"
	"os"
	"path/filepath"
	"runtime"

	"github.com/orca/go-orca/internal/paths"
)

// libcefName is the platform-specific CEF library filename.
var libcefName = map[string]string{
	"linux":   "libcef.so",
	"windows": "libcef.dll",
}

// requiredResources are files CEF needs at runtime (not the library itself).
// If missing, CEF will crash or fail to render.
var requiredResources = []string{
	"icudtl.dat",             // ICU Unicode data
	"v8_context_snapshot.bin", // V8 engine snapshot
}

// Available reports whether the CEF library is installed.
func Available() bool {
	return findCEFDir() != ""
}

// CEFDir returns the directory containing libcef.so/dll.
// Resolution: CEF_DIR env → $GO_ORCA_HOME/cef/ → next to binary. Empty if not found.
func CEFDir() string {
	return findCEFDir()
}

// InAppBundle is always false on non-darwin (no .app bundle concept).
func InAppBundle() bool {
	return false
}

// EnsureBundle validates that CEF runtime files are present.
//
// Unlike macOS (which needs .app bundle + Helper apps + Info.plist),
// Linux/Windows need no bundle structure — just libcef.so/dll + resource
// files in a directory. The user places them there (or CEF_DIR is set).
//
// This function checks the layout and returns a helpful error if files
// are missing, so failures happen early with a clear message instead of
// a cryptic CEF crash.
func EnsureBundle() error {
	dir := findCEFDir()
	if dir == "" {
		libName := libcefName[runtime.GOOS]
		if libName == "" {
			return fmt.Errorf("CEF not supported on %s/%s", runtime.GOOS, runtime.GOARCH)
		}
		return fmt.Errorf("CEF not found (%s). Set CEF_DIR or install to %s/cef/",
			libName, paths.Home())
	}

	// Resolve resources directory (handles both CEF distribution layouts:
	//   standard: Release/libcef.so + Release/Resources/icudtl.dat
	//   flat:     libcef.so + icudtl.dat in same dir)
	resDir := findResourcesDir(dir)

	var missing []string
	for _, f := range requiredResources {
		if !fileExists(filepath.Join(resDir, f)) {
			missing = append(missing, f)
		}
	}
	// locales/ directory
	if !fileExists(filepath.Join(resDir, "locales")) {
		missing = append(missing, "locales/")
	}
	// at least one .pak file
	paks, _ := filepath.Glob(filepath.Join(resDir, "*.pak"))
	if len(paks) == 0 {
		missing = append(missing, "*.pak")
	}

	if len(missing) > 0 {
		return fmt.Errorf("CEF directory %s missing files: %v\n"+
			"Expected layout: %s/{%s, icudtl.dat, *.pak, locales/}\n"+
			"Or: %s/Resources/{icudtl.dat, *.pak, locales/}",
			dir, missing, dir, libcefName[runtime.GOOS], dir)
	}

	return nil
}

// BundlePaths returns CEF Paths resolved from the CEF install directory.
//
// On Linux/Windows, the CEF distribution has two layouts:
//   standard: Release/{libcef.so, Resources/{icudtl.dat, *.pak, locales/}}
//   flat:     {libcef.so, icudtl.dat, *.pak, locales/}  (all in one dir)
//
// This function handles both by checking for a Resources/ subdirectory.
func BundlePaths() Paths {
	dir := findCEFDir()
	if dir == "" {
		return Paths{}
	}
	resDir := findResourcesDir(dir)
	exe, _ := os.Executable()
	return Paths{
		FrameworkDir:   dir,        // dir containing libcef.so/dll
		ResourcesDir:   resDir,     // icudtl.dat, *.pak
		LocalesDir:     filepath.Join(resDir, "locales"),
		SubprocessPath: exe,        // CEF spawns helper subprocesses from same binary
	}
}

// findCEFDir searches: CEF_DIR env → $GO_ORCA_HOME/cef/ → next to binary.
// The directory must contain the platform's libcef library file.
func findCEFDir() string {
	libName := libcefName[runtime.GOOS]
	if libName == "" {
		return ""
	}

	// 1. CEF_DIR environment variable (explicit user override)
	if d := os.Getenv("CEF_DIR"); d != "" {
		if fileExists(filepath.Join(d, libName)) {
			return d
		}
	}

	// 2. $GO_ORCA_HOME/cef/ (centralized install)
	home := filepath.Join(paths.Home(), "cef")
	if fileExists(filepath.Join(home, libName)) {
		return home
	}

	// 3. Next to the binary (common deployment: binary + CEF files in same dir)
	if exe, err := os.Executable(); err == nil {
		exeDir := filepath.Dir(exe)
		if fileExists(filepath.Join(exeDir, libName)) {
			return exeDir
		}
	}

	return ""
}

// findResourcesDir resolves the resources directory within a CEF install.
// Checks for Resources/ subdirectory (standard CEF distribution layout),
// falls back to the CEF dir itself (flat layout).
func findResourcesDir(cefDir string) string {
	resSub := filepath.Join(cefDir, "Resources")
	if fileExists(filepath.Join(resSub, "icudtl.dat")) {
		return resSub
	}
	return cefDir // flat layout: resources alongside libcef
}

func fileExists(path string) bool {
	_, err := os.Stat(path)
	return err == nil
}
