#!/bin/bash
# Build go-orca with CEF support.
# Usage: ./build-cef.sh
#
# Prerequisites:
#   1. CEF binary downloaded and extracted
#   2. CEF_DIR env var pointing to the Release directory
#   3. CGO_CFLAGS/CGO_LDFLAGS pointing to CEF headers/library
#
# Example:
#   export CEF_DIR=/path/to/cef_binary_118.../Release
#   export CGO_CFLAGS="-I$CEF_DIR/.."
#   export CGO_LDFLAGS="-L$CEF_DIR -lcef -Wl,-rpath,$CEF_DIR"
#   ./build-cef.sh

set -e

export SDKROOT=$(xcrun --show-sdk-path)
export CPLUS_INCLUDE_PATH=$SDKROOT/usr/include/c++/v1
export CGO_ENABLED=1

echo "=== Building go-orca with CEF ==="
go build -tags cef -o go-orca-cef .

echo "=== Building go-orca without CEF (webview fallback) ==="
go build -o go-orca .

echo "=== Done ==="
echo "  go-orca-cef  — CEF embedded Chromium (requires CEF runtime)"
echo "  go-orca      — webview fallback (no CEF needed)"
echo ""
echo "To run CEF mode:"
echo "  export CEF_DIR=/path/to/cef/Release"
echo "  export GO_ORCA_HOME=~/.go-orca"
echo "  ./go-orca-cef gui"
