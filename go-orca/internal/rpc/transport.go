package rpc

import (
	"bufio"
	"encoding/json"
	"fmt"
	"net"
	"os"
	"path/filepath"
	"sync"

	"github.com/orca/go-orca/internal/paths"
)

// SocketPath returns the daemon's Unix socket path (under $GO_ORCA_HOME/run).
func SocketPath() string {
	dir := filepath.Join(paths.Home(), "run")
	os.MkdirAll(dir, 0o755)
	return filepath.Join(dir, "go-orca.sock")
}

// Server listens on a Unix socket and dispatches JSON-RPC requests.
type Server struct {
	handlers map[string]Handler
	mu       sync.RWMutex
	listener net.Listener
}

func NewServer() *Server {
	return &Server{handlers: make(map[string]Handler)}
}

func (s *Server) Handle(method string, h Handler) {
	s.mu.Lock()
	s.handlers[method] = h
	s.mu.Unlock()
}

func (s *Server) Listen() error {
	sp := SocketPath()
	os.Remove(sp) // clear stale socket
	l, err := net.Listen("unix", sp)
	if err != nil {
		return fmt.Errorf("listen %s: %w", sp, err)
	}
	s.listener = l
	return nil
}

func (s *Server) Serve() {
	for {
		conn, err := s.listener.Accept()
		if err != nil {
			return
		}
		go s.handleConn(conn)
	}
}

func (s *Server) handleConn(conn net.Conn) {
	defer conn.Close()
	scanner := bufio.NewScanner(conn)
	scanner.Buffer(make([]byte, 1024*1024), 1024*1024)
	for scanner.Scan() {
		var req Request
		if err := json.Unmarshal(scanner.Bytes(), &req); err != nil {
			continue
		}
		s.mu.RLock()
		h, ok := s.handlers[req.Method]
		s.mu.RUnlock()
		resp := Response{ID: req.ID}
		if !ok {
			resp.Error = fmt.Sprintf("unknown method: %s", req.Method)
		} else {
			result, err := h(req.Params)
			if err != nil {
				resp.Error = err.Error()
			} else {
				resp.Result = result
			}
		}
		data, _ := json.Marshal(resp)
		conn.Write(append(data, '\n'))
	}
}

// Dispatch calls a registered handler directly (for HTTP RPC bridge).
func (s *Server) Dispatch(method string, params interface{}) (interface{}, error) {
	s.mu.RLock()
	h, ok := s.handlers[method]
	s.mu.RUnlock()
	if !ok {
		return nil, fmt.Errorf("unknown method: %s", method)
	}
	return h(params)
}

// Call sends a request to the daemon and returns the response.
func Call(method string, params interface{}) (*Response, error) {
	conn, err := net.Dial("unix", SocketPath())
	if err != nil {
		return nil, fmt.Errorf("daemon not running: %w", err)
	}
	defer conn.Close()
	req := Request{ID: 1, Method: method, Params: params}
	data, err := json.Marshal(req)
	if err != nil {
		return nil, err
	}
	conn.Write(append(data, '\n'))
	line, err := bufio.NewReader(conn).ReadString('\n')
	if err != nil {
		return nil, err
	}
	var resp Response
	if err := json.Unmarshal([]byte(line), &resp); err != nil {
		return nil, err
	}
	return &resp, nil
}
