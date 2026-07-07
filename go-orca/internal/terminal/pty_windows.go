//go:build windows

package terminal

import (
	"fmt"
	"os"
	"os/exec"

	"github.com/UserExistsError/conpty"
)

type winPTY struct {
	cpty *conpty.ConPty
}

func newPTY(cmd *exec.Cmd) (PTY, error) {
	shell := cmd.Path
	// CreateProcess expects a command line string; exec.Command resolved
	// the path via LookPath, so cmd.Path is the full exe path.
	opts := []conpty.ConPtyOption{
		conpty.ConPtyDimensions(80, 24),
	}
	if cmd.Dir != "" {
		opts = append(opts, conpty.ConPtyWorkDir(cmd.Dir))
	}
	if len(cmd.Env) > 0 {
		opts = append(opts, conpty.ConPtyEnv(cmd.Env))
	}
	cpty, err := conpty.Start(shell, opts...)
	if err != nil {
		return nil, fmt.Errorf("conpty start: %w", err)
	}
	return &winPTY{cpty: cpty}, nil
}

func (p *winPTY) Read(b []byte) (int, error)  { return p.cpty.Read(b) }
func (p *winPTY) Write(b []byte) (int, error) { return p.cpty.Write(b) }
func (p *winPTY) Close() error {
	return p.cpty.Close()
}
func (p *winPTY) Resize(rows, cols int) error {
	return p.cpty.Resize(cols, rows)
}

func defaultShell() string {
	if shell := os.Getenv("COMSPEC"); shell != "" {
		return shell
	}
	return "cmd.exe"
}
