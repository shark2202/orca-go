# go-orca cross-compile builder
# Output: CLI binaries for Linux/Windows/macOS (pure Go, zero deps)
#
# CEF GUI build requires platform-specific CEF binaries — build natively:
#   see build-cef.sh

FROM docker.1ms.run/golang:1.26-alpine AS builder

RUN apk add --no-cache git make

ENV GOPROXY=https://goproxy.cn,direct

WORKDIR /src
COPY go.mod go.sum ./
RUN go mod download

COPY . .

RUN mkdir -p /dist

# Default build: pure Go, all platforms, zero CGO
RUN CGO_ENABLED=0 GOOS=linux   GOARCH=amd64 go build -o /dist/go-orca-linux-amd64       . && \
    CGO_ENABLED=0 GOOS=linux   GOARCH=arm64 go build -o /dist/go-orca-linux-arm64       . && \
    CGO_ENABLED=0 GOOS=windows GOARCH=amd64 go build -o /dist/go-orca-windows-amd64.exe . && \
    CGO_ENABLED=0 GOOS=darwin  GOARCH=amd64 go build -o /dist/go-orca-darwin-amd64      . && \
    CGO_ENABLED=0 GOOS=darwin  GOARCH=arm64 go build -o /dist/go-orca-darwin-arm64      .

FROM docker.1ms.run/alpine:3.20
COPY --from=builder /dist /dist
CMD ["ls", "-lh", "/dist"]
