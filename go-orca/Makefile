# go-orca Makefile

BINARY  = go-orca
VERSION = $(shell git describe --tags --always --dirty 2>/dev/null || echo dev)
LDFLAGS = -s -w

# macOS CGO env (for CEF build)
SDKROOT     = $(shell xcrun --show-sdk-path 2>/dev/null)
CPLUS_FLAGS = $(SDKROOT)/usr/include/c++/v1

# CEF dirs (set via env or default)
CEF_DIR    ?= $(GO_ORCA_HOME)/cef
CEF_INCLUDE = $(CEF_DIR)/../include
CEF_LIB     = $(CEF_DIR)

DIST = dist

# --- default: CLI-only (pure Go, no CGO) ---

.PHONY: build
build:
	CGO_ENABLED=0 go build -ldflags "$(LDFLAGS)" -o $(BINARY) .

# --- CEF GUI build ---

.PHONY: cef
cef:
	SDKROOT=$(SDKROOT) \
	CPLUS_INCLUDE_PATH=$(CPLUS_FLAGS) \
	CGO_ENABLED=1 \
	CGO_CFLAGS="-I$(CEF_INCLUDE)" \
	CGO_LDFLAGS="-L$(CEF_LIB) -lcef" \
	go build -tags cef -ldflags "$(LDFLAGS)" -o $(BINARY)-cef .

# --- cross-compile (Docker) ---

.PHONY: docker
docker:
	docker build -t go-orca-builder .
	docker create --name go-orca-extract go-orca-builder
	rm -rf $(DIST)
	docker cp go-orca-extract:/dist $(DIST)
	docker rm go-orca-extract

# --- cross-compile (local, no Docker) ---

.PHONY: cross
cross: $(DIST)
	CGO_ENABLED=0 GOOS=linux   GOARCH=amd64 go build -ldflags "$(LDFLAGS)" -o $(DIST)/$(BINARY)-linux-amd64       .
	CGO_ENABLED=0 GOOS=linux   GOARCH=arm64 go build -ldflags "$(LDFLAGS)" -o $(DIST)/$(BINARY)-linux-arm64       .
	CGO_ENABLED=0 GOOS=windows GOARCH=amd64 go build -ldflags "$(LDFLAGS)" -o $(DIST)/$(BINARY)-windows-amd64.exe .
	CGO_ENABLED=0 GOOS=darwin  GOARCH=amd64 go build -ldflags "$(LDFLAGS)" -o $(DIST)/$(BINARY)-darwin-amd64      .
	CGO_ENABLED=0 GOOS=darwin  GOARCH=arm64 go build -ldflags "$(LDFLAGS)" -o $(DIST)/$(BINARY)-darwin-arm64      .

$(DIST):
	mkdir -p $(DIST)

# --- clean ---

.PHONY: clean
clean
	rm -rf $(BINARY) $(BINARY)-cef $(DIST)
