package terminal

import "io"

// PTY abstracts a pseudo-terminal across platforms.
// Unix uses creack/pty; Windows uses the ConPTY API.
type PTY interface {
	io.ReadWriteCloser
	Resize(rows, cols int) error
}
