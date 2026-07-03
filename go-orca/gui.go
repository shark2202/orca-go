package main

import (
	"fmt"

	"github.com/spf13/cobra"
)

func guiCmd() *cobra.Command {
	var port int
	cmd := &cobra.Command{
		Use:   "gui",
		Short: "Open go-orca in a native desktop window (starts daemon if needed)",
		RunE: func(cmd *cobra.Command, args []string) error {
			url := fmt.Sprintf("http://localhost:%d", port)
			return openWindow(url, port)
		},
	}
	cmd.Flags().IntVar(&port, "port", 7777, "HTTP/WebSocket port for Web UI")
	return cmd
}
