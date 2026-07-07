// Package cef provides a CGo binding to CEF's C API for embedding
// Chromium browsers in go-orca. The C bridge (bridge.c) handles struct
// construction; Go calls 6 functions.
//
// Build-time: set CGO_CFLAGS and CGO_LDFLAGS to point to CEF headers and library.
// Runtime: CEF framework must be discoverable via .app bundle or DYLD_LIBRARY_PATH.
package cef

/*
#cgo CFLAGS: -DCEF_STRING_TYPE_UTF16
// Linux/macOS link libcef at build time. Windows loads libcef.dll dynamically
// at runtime via cef_bridge_load (LoadLibrary) — zig cc/LLD cannot link MSVC's
// libcef.lib, so we avoid the link-time dependency entirely on Windows.
#cgo linux LDFLAGS: -lcef
#cgo darwin LDFLAGS: -lcef

// Build-time env vars (set by Makefile or build script):
//   CGO_CFLAGS="-I$CEF_DIR"              ($CEF_DIR/include/capi/ exists)
//   CGO_LDFLAGS="-L$CEF_DIR -Wl,-rpath,$CEF_DIR"  ($CEF_DIR/libcef.dylib exists)

#include <stdlib.h>

int cef_bridge_load(const char* path);
int cef_bridge_execute_process(int argc, char** argv);
int cef_bridge_initialize(int argc, char** argv, const char* framework_dir, const char* resources_dir, const char* locales_dir, const char* subprocess_path);
int cef_bridge_create_browser(const char* url, int width, int height);
void cef_bridge_run_message_loop(void);
void cef_bridge_quit_message_loop(void);
void cef_bridge_do_message_loop_work(void);
void cef_bridge_shutdown(void);
*/
import "C"
import (
	"os"
	"path/filepath"
	"unsafe"
)

// Load dynamically loads the CEF library. On Windows this loads libcef.dll
// via LoadLibrary (avoiding the need for an MSVC import library when building
// with zig cc). On Linux/macOS it is a no-op — the library is linked at build
// time via #cgo LDFLAGS. Must be called before ExecuteProcess/Initialize.
func Load() bool {
	var cPath *C.char
	if dir := CEFDir(); dir != "" {
		// Only Windows uses this path; on Unix cef_bridge_load is a no-op.
		cPath = C.CString(filepath.Join(dir, "libcef.dll"))
		defer C.free(unsafe.Pointer(cPath))
	}
	return C.cef_bridge_load(cPath) != 0
}

// ExecuteProcess checks if this is a CEF subprocess and runs it.
// Returns >=0 if it was a subprocess (caller should exit with that code).
// Returns -1 if this is the main browser process (continue).
func ExecuteProcess() int {
	args := os.Args
	argc := C.int(len(args))
	argv := make([]*C.char, len(args))
	for i, arg := range args {
		argv[i] = C.CString(arg)
	}
	// ponytail: no free — subprocess exits; main process lives for process lifetime
	return int(C.cef_bridge_execute_process(argc, &argv[0]))
}

// Initialize sets up CEF browser process.
func Initialize(p Paths) bool {
	args := os.Args
	argc := C.int(len(args))
	argv := make([]*C.char, len(args))
	for i, arg := range args {
		argv[i] = C.CString(arg)
	}
	var cFw, cRes, cLoc, cSub *C.char
	if p.FrameworkDir != "" {
		cFw = C.CString(p.FrameworkDir)
	}
	if p.ResourcesDir != "" {
		cRes = C.CString(p.ResourcesDir)
	}
	if p.LocalesDir != "" {
		cLoc = C.CString(p.LocalesDir)
	}
	if p.SubprocessPath != "" {
		cSub = C.CString(p.SubprocessPath)
	}
	// ponytail: no free — strings live for process lifetime, CEF copies them internally
	return C.cef_bridge_initialize(argc, &argv[0], cFw, cRes, cLoc, cSub) != 0
}

// CreateBrowser opens a browser window loading the given URL.
func CreateBrowser(url string, width, height int) bool {
	cURL := C.CString(url)
	defer C.free(unsafe.Pointer(cURL))
	return C.cef_bridge_create_browser(cURL, C.int(width), C.int(height)) != 0
}

// RunMessageLoop runs the CEF message loop. Blocks until Quit is called.
func RunMessageLoop() {
	C.cef_bridge_run_message_loop()
}

// QuitMessageLoop stops the CEF message loop.
func QuitMessageLoop() {
	C.cef_bridge_quit_message_loop()
}

// DoMessageLoopWork processes a single batch of CEF events.
// Use in a Go-controlled loop for clean integration with goroutines.
func DoMessageLoopWork() {
	C.cef_bridge_do_message_loop_work()
}

// Shutdown cleans up CEF. Call before exit.
func Shutdown() {
	C.cef_bridge_shutdown()
}
