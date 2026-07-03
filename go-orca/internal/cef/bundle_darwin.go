//go:build darwin

package cef

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"strings"

	"github.com/orca/go-orca/internal/paths"
)

const fwName = "Chromium Embedded Framework.framework"

var helpers = []string{"Helper", "Helper (GPU)", "Helper (Plugin)", "Helper (Renderer)"}

// Available reports whether CEF framework is installed.
func Available() bool {
	return findFrameworkDir() != ""
}

// CEFDir returns the CEF install directory (contains the .framework).
// Resolution: CEF_DIR env → $GO_ORCA_HOME/cef/. Empty if not found.
func CEFDir() string {
	return findFrameworkDir()
}

// InAppBundle reports whether the process is running inside a .app bundle.
func InAppBundle() bool {
	exe, _ := os.Executable()
	return strings.Contains(exe, ".app/Contents/MacOS")
}

// EnsureBundle creates a .app bundle if not already in one, then re-execs.
// CEF on macOS requires .app structure: binary in Contents/MacOS/,
// CEF framework + Helpers in Contents/Frameworks/.
func EnsureBundle() error {
	if InAppBundle() {
		return nil
	}

	fwDir := findFrameworkDir()
	if fwDir == "" {
		return fmt.Errorf("CEF not found. Set CEF_DIR or install to %s/cef", paths.Home())
	}

	exe, _ := os.Executable()
	name := filepath.Base(exe)
	bundle := exe + ".app"

	// Structure
	macOS := filepath.Join(bundle, "Contents", "MacOS")
	res := filepath.Join(bundle, "Contents", "Resources")
	fwBase := filepath.Join(bundle, "Contents", "Frameworks")
	for _, d := range []string{macOS, res, fwBase} {
		os.MkdirAll(d, 0755)
	}

	// Binary
	destBin := filepath.Join(macOS, name)
	copyFile(exe, destBin)
	os.Chmod(destBin, 0755)

	// CEF framework (copy once, ~300MB)
	fwDest := filepath.Join(fwBase, fwName)
	if !fileExists(fwDest) {
		fmt.Println("CEF: copying framework (~300MB)...")
		exec.Command("cp", "-R", fwDir, fwBase).Run()
	}

	// Info.plist + PkgInfo
	writePlist(filepath.Join(bundle, "Contents", "Info.plist"), name, "com.go-orca", false)
	os.WriteFile(filepath.Join(bundle, "Contents", "PkgInfo"), []byte("APPL????"), 0644)

	// Helper apps
	for _, suffix := range helpers {
		hn := name + " " + suffix
		ha := filepath.Join(fwBase, hn+".app")
		if !fileExists(ha) {
			hm := filepath.Join(ha, "Contents", "MacOS")
			hf := filepath.Join(ha, "Contents", "Frameworks")
			hre := filepath.Join(ha, "Contents", "Resources")
			os.MkdirAll(hm, 0755)
			os.MkdirAll(hf, 0755)
			os.MkdirAll(hre, 0755)
			copyFile(destBin, filepath.Join(hm, hn))
			os.Chmod(filepath.Join(hm, hn), 0755)
			writePlist(filepath.Join(ha, "Contents", "Info.plist"), hn, "com.go-orca.helper", true)
			os.WriteFile(filepath.Join(ha, "Contents", "PkgInfo"), []byte("APPL????"), 0644)
			// symlink framework so helper can find it
			os.Symlink("../../../"+fwName, filepath.Join(hf, fwName))
		}
	}

	// Re-exec from bundle
	fmt.Println("CEF: re-execing from .app bundle")
	cmd := exec.Command(destBin, os.Args[1:]...)
	cmd.Stdin = os.Stdin
	cmd.Stdout = os.Stdout
	cmd.Stderr = os.Stderr
	cmd.Env = append(os.Environ(), "GO_ORCA_IN_BUNDLE=1")
	cmd.Run()
	os.Exit(0)
	return nil
}

// BundlePaths returns CEF Paths resolved from the .app bundle.
func BundlePaths() Paths {
	exe, _ := os.Executable()
	contents := filepath.Dir(filepath.Dir(exe)) // .../Foo.app/Contents
	fw := filepath.Join(contents, "Frameworks", fwName)
	return Paths{
		FrameworkDir:   fw,
		ResourcesDir:   filepath.Join(fw, "Resources"),
		LocalesDir:     filepath.Join(fw, "Resources", "locales"),
		SubprocessPath: exe,
	}
}

// findFrameworkDir searches CEF_DIR env, then $GO_ORCA_HOME/cef/.
func findFrameworkDir() string {
	if d := os.Getenv("CEF_DIR"); d != "" {
		fw := filepath.Join(d, fwName)
		if fileExists(filepath.Join(fw, "Chromium Embedded Framework")) {
			return fw
		}
		if filepath.Base(d) == fwName && fileExists(filepath.Join(d, "Chromium Embedded Framework")) {
			return d
		}
	}
	home := filepath.Join(paths.Home(), "cef")
	fw := filepath.Join(home, fwName)
	if fileExists(filepath.Join(fw, "Chromium Embedded Framework")) {
		return fw
	}
	return ""
}

func writePlist(path, execName, bundleID string, uiElement bool) {
	uielem := "false"
	if uiElement {
		uielem = "true"
	}
	plist := fmt.Sprintf(`<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleExecutable</key><string>%s</string>
    <key>CFBundleIdentifier</key><string>%s</string>
    <key>CFBundleName</key><string>%s</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>LSMinimumSystemVersion</key><string>10.15</string>
    <key>LSUIElement</key><string>%s</string>
</dict>
</plist>`, execName, bundleID, execName, uielem)
	os.WriteFile(path, []byte(plist), 0644)
}

func fileExists(path string) bool {
	_, err := os.Stat(path)
	return err == nil
}

func copyFile(src, dst string) error {
	data, err := os.ReadFile(src)
	if err != nil {
		return err
	}
	return os.WriteFile(dst, data, 0755)
}
