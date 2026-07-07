package terminal

import (
	"fmt"
	"io"
	"os"
	"os/exec"
	"sync"
	"time"

	"github.com/google/uuid"
)

// Session is a single PTY terminal session.
type Session struct {
	ID           string
	Project      string
	Cwd          string
	Title        string
	pty          PTY
	output       []byte // ring buffer of recent output
	mu           sync.Mutex
	subscribers  []chan []byte // fan-out: one channel per WebSocket client
	subMu        sync.Mutex
	createdAt    time.Time
	done         chan struct{} // closed when PTY process exits
	lastOutputAt time.Time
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
	shell := defaultShell()
	cmd := exec.Command(shell)
	cmd.Dir = cwd
	cmd.Env = os.Environ()
	p, err := newPTY(cmd)
	if err != nil {
		return "", fmt.Errorf("pty start: %w", err)
	}
	id := uuid.NewString()[:8]
	s := &Session{
		ID:        id,
		Project:   project,
		Cwd:       cwd,
		pty:       p,
		createdAt: time.Now(),
		done:      make(chan struct{}),
	}
	m.sessions.Store(id, s)
	// Drain PTY output into buffer + fan-out to all subscribers
	go func() {
		buf := make([]byte, 4096)
		for {
			n, err := p.Read(buf)
			if n > 0 {
				data := make([]byte, n)
				copy(data, buf[:n])
				s.mu.Lock()
				s.output = append(s.output, data...)
				if len(s.output) > maxOutputBuffer {
					s.output = s.output[len(s.output)-maxOutputBuffer:]
				}
				s.lastOutputAt = time.Now()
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
		close(s.done)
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
	Title     string    `json:"title"`
	CreatedAt time.Time `json:"createdAt"`
}

func (m *Manager) List() []ListInfo {
	var list []ListInfo
	m.sessions.Range(func(key, value any) bool {
		s := value.(*Session)
		s.mu.Lock()
		title := s.Title
		s.mu.Unlock()
		list = append(list, ListInfo{ID: s.ID, Project: s.Project, Cwd: s.Cwd, Title: title, CreatedAt: s.createdAt})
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
	return s.pty.Resize(rows, cols)
}

// ShowInfo describes a session with a preview of recent output.
type ShowInfo struct {
	ID        string    `json:"id"`
	Project   string    `json:"project"`
	Cwd       string    `json:"cwd"`
	Title     string    `json:"title"`
	CreatedAt time.Time `json:"createdAt"`
	Preview   string    `json:"preview"`
}

// Show returns metadata and a preview of recent output for a session.
func (m *Manager) Show(id string) (*ShowInfo, error) {
	v, ok := m.sessions.Load(id)
	if !ok {
		return nil, fmt.Errorf("session not found: %s", id)
	}
	s := v.(*Session)
	s.mu.Lock()
	title := s.Title
	preview := string(s.output)
	if len(preview) > 1024 {
		preview = preview[len(preview)-1024:]
	}
	s.mu.Unlock()
	return &ShowInfo{
		ID:        s.ID,
		Project:   s.Project,
		Cwd:       s.Cwd,
		Title:     title,
		CreatedAt: s.createdAt,
		Preview:   preview,
	}, nil
}

// Wait blocks until a condition is met or timeout.
// condition: "exit" (wait for PTY process to exit) or "tui-idle" (no output for 500ms).
func (m *Manager) Wait(id, condition string, timeoutMs int) error {
	v, ok := m.sessions.Load(id)
	if !ok {
		if condition == "exit" {
			return nil
		}
		return fmt.Errorf("session not found: %s", id)
	}
	s := v.(*Session)
	if timeoutMs <= 0 {
		timeoutMs = 30000
	}
	timeout := time.After(time.Duration(timeoutMs) * time.Millisecond)
	switch condition {
	case "exit":
		select {
		case <-s.done:
			return nil
		case <-timeout:
			return fmt.Errorf("timeout waiting for exit")
		}
	case "tui-idle":
		for {
			select {
			case <-s.done:
				return nil
			case <-timeout:
				return fmt.Errorf("timeout waiting for tui-idle")
			case <-time.After(100 * time.Millisecond):
				s.mu.Lock()
				idle := time.Since(s.lastOutputAt)
				s.mu.Unlock()
				if idle > 500*time.Millisecond {
					return nil
				}
			}
		}
	default:
		return fmt.Errorf("unknown wait condition: %s (use exit or tui-idle)", condition)
	}
}

// Rename sets the title of a session.
func (m *Manager) Rename(id, title string) error {
	v, ok := m.sessions.Load(id)
	if !ok {
		return fmt.Errorf("session not found: %s", id)
	}
	s := v.(*Session)
	s.mu.Lock()
	s.Title = title
	s.mu.Unlock()
	return nil
}
