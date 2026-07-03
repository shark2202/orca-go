package terminal

import (
	"fmt"
	"io"
	"os"
	"os/exec"
	"sync"
	"time"

	"github.com/creack/pty"
	"github.com/google/uuid"
)

// Session is a single PTY terminal session.
type Session struct {
	ID          string
	Project     string
	Cwd         string
	cmd         *exec.Cmd
	pty         *os.File
	output      []byte // ring buffer of recent output
	mu          sync.Mutex
	subscribers []chan []byte // fan-out: one channel per WebSocket client
	subMu       sync.Mutex
	createdAt   time.Time
}

const maxOutputBuffer = 256 * 1024 // 256KB ring buffer

// Manager manages all terminal sessions.
type Manager struct {
	sessions sync.Map // map[string]*Session
}

func NewManager() *Manager {
	return &Manager{}
}

// Create starts a new PTY session in the given cwd, scoped to a project.
func (m *Manager) Create(project, cwd string) (string, error) {
	if cwd == "" {
		cwd, _ = os.Getwd()
	}
	shell := os.Getenv("SHELL")
	if shell == "" {
		shell = "/bin/bash"
	}
	cmd := exec.Command(shell)
	cmd.Dir = cwd
	cmd.Env = os.Environ()
	f, err := pty.Start(cmd)
	if err != nil {
		return "", fmt.Errorf("pty start: %w", err)
	}
	id := uuid.NewString()[:8]
	s := &Session{
		ID:        id,
		Project:   project,
		Cwd:       cwd,
		cmd:       cmd,
		pty:       f,
		createdAt: time.Now(),
	}
	m.sessions.Store(id, s)
	// Drain PTY output into buffer + fan-out to all subscribers
	go func() {
		buf := make([]byte, 4096)
		for {
			n, err := f.Read(buf)
			if n > 0 {
				data := make([]byte, n)
				copy(data, buf[:n])
				s.mu.Lock()
				s.output = append(s.output, data...)
				if len(s.output) > maxOutputBuffer {
					s.output = s.output[len(s.output)-maxOutputBuffer:]
				}
				s.mu.Unlock()
				s.subMu.Lock()
				alive := s.subscribers[:0]
				for _, ch := range s.subscribers {
					select {
					case ch <- data:
						alive = append(alive, ch)
					default:
						// slow subscriber, drop (don't block others)
					}
				}
				s.subscribers = alive
				s.subMu.Unlock()
			}
			if err != nil {
				break // EOF or error, session ended
			}
		}
		// Signal EOF to all subscribers, then clean up
		s.subMu.Lock()
		for _, ch := range s.subscribers {
			close(ch)
		}
		s.subscribers = nil
		s.subMu.Unlock()
		m.sessions.Delete(id)
	}()
	return id, nil
}

// Send writes data to the PTY stdin.
func (m *Manager) Send(id, data string) error {
	v, ok := m.sessions.Load(id)
	if !ok {
		return fmt.Errorf("session not found: %s", id)
	}
	s := v.(*Session)
	_, err := io.WriteString(s.pty, data)
	return err
}

// Output returns the buffered output for a session.
func (m *Manager) Output(id string) ([]byte, error) {
	v, ok := m.sessions.Load(id)
	if !ok {
		return nil, fmt.Errorf("session not found: %s", id)
	}
	s := v.(*Session)
	s.mu.Lock()
	defer s.mu.Unlock()
	out := make([]byte, len(s.output))
	copy(out, s.output)
	return out, nil
}

// Subscribe creates a per-client channel for live PTY output.
func (m *Manager) Subscribe(id string) (chan []byte, bool) {
	v, ok := m.sessions.Load(id)
	if !ok {
		return nil, false
	}
	s := v.(*Session)
	ch := make(chan []byte, 64)
	s.subMu.Lock()
	s.subscribers = append(s.subscribers, ch)
	s.subMu.Unlock()
	return ch, true
}

// Unsubscribe removes a client channel from the session's fan-out list.
func (m *Manager) Unsubscribe(id string, ch chan []byte) {
	v, ok := m.sessions.Load(id)
	if !ok {
		return
	}
	s := v.(*Session)
	s.subMu.Lock()
	for i, sub := range s.subscribers {
		if sub == ch {
			s.subscribers = append(s.subscribers[:i], s.subscribers[i+1:]...)
			break
		}
	}
	s.subMu.Unlock()
}

// ListInfo describes a session for listing.
type ListInfo struct {
	ID        string    `json:"id"`
	Project   string    `json:"project"`
	Cwd       string    `json:"cwd"`
	CreatedAt time.Time `json:"createdAt"`
}

func (m *Manager) List() []ListInfo {
	var list []ListInfo
	m.sessions.Range(func(key, value any) bool {
		s := value.(*Session)
		list = append(list, ListInfo{ID: s.ID, Project: s.Project, Cwd: s.Cwd, CreatedAt: s.createdAt})
		return true
	})
	return list
}

// Kill terminates a session.
func (m *Manager) Kill(id string) error {
	v, ok := m.sessions.Load(id)
	if !ok {
		return fmt.Errorf("session not found: %s", id)
	}
	s := v.(*Session)
	s.pty.Close()
	s.cmd.Process.Kill()
	m.sessions.Delete(id)
	return nil
}

// Resize updates the PTY window size to match the terminal emulator.
// Without this, full-screen TUI apps (vim, htop, less) render garbage.
func (m *Manager) Resize(id string, rows, cols int) error {
	v, ok := m.sessions.Load(id)
	if !ok {
		return fmt.Errorf("session not found: %s", id)
	}
	s := v.(*Session)
	return pty.Setsize(s.pty, &pty.Winsize{Rows: uint16(rows), Cols: uint16(cols)})
}
