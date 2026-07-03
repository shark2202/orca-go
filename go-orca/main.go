package main

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
	"os"
	"strings"
	"time"

	"github.com/orca/go-orca/internal/rpc"
	"github.com/orca/go-orca/internal/server"
	"github.com/spf13/cobra"
)

func main() {
	preInit()
	root := &cobra.Command{
		Use:   "go-orca",
		Short: "AI-controlled terminal + browser",
	}
	root.AddCommand(serveCmd(), terminalCmd(), browserCmd(), guiCmd(), projectCmd())
	if err := root.Execute(); err != nil {
		os.Exit(1)
	}
}

func serveCmd() *cobra.Command {
	var port int
	cmd := &cobra.Command{
		Use:   "serve",
		Short: "Start the daemon (RPC + Web UI)",
		RunE: func(cmd *cobra.Command, args []string) error {
			return runDaemon(port)
		},
	}
	cmd.Flags().IntVar(&port, "port", 7777, "HTTP/WebSocket port")
	return cmd
}

// runDaemon starts the RPC + HTTP + WebSocket server.
func runDaemon(port int) error {
	return server.New().Start()
}

// waitForHTTP polls the URL until it responds or timeout seconds elapse.
func waitForHTTP(url string, timeout int) {
	for i := 0; i < timeout*10; i++ {
		resp, err := rpc.Call("terminal.list", nil)
		if err == nil && resp != nil {
			return
		}
		time.Sleep(100 * time.Millisecond)
	}
}

// --- terminal ---

func terminalCmd() *cobra.Command {
	cmd := &cobra.Command{Use: "terminal", Short: "Manage terminal sessions"}
	cmd.AddCommand(
		termCreateCmd(),
		termSendCmd(),
		termOutputCmd(),
		termListCmd(),
		termKillCmd(),
	)
	return cmd
}

func termCreateCmd() *cobra.Command {
	var project, cwd string
	cmd := &cobra.Command{
		Use:   "create",
		Short: "Create a new terminal session",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.create", map[string]string{"project": project, "cwd": cwd})
			if err != nil {
				return err
			}
			if resp.Error != "" {
				return fmt.Errorf(resp.Error)
			}
			fmt.Println(resp.Result.(map[string]any)["session"])
			return nil
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project name")
	cmd.Flags().StringVar(&cwd, "cwd", "", "working directory")
	return cmd
}

func termSendCmd() *cobra.Command {
	var session, data string
	cmd := &cobra.Command{
		Use:   "send",
		Short: "Send input to a terminal session",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.send", map[string]string{"session": session, "data": unescape(data)})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&session, "session", "", "session ID")
	cmd.Flags().StringVar(&data, "data", "", "data to send (\\n, \\t, \\r are unescaped)")
	return cmd
}

func termOutputCmd() *cobra.Command {
	var session string
	cmd := &cobra.Command{
		Use:   "output",
		Short: "Read buffered output from a terminal session",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.output", map[string]string{"session": session})
			if err != nil {
				return err
			}
			if resp.Error != "" {
				return fmt.Errorf(resp.Error)
			}
			fmt.Print(resp.Result.(map[string]any)["data"])
			return nil
		},
	}
	cmd.Flags().StringVar(&session, "session", "", "session ID")
	return cmd
}

func termListCmd() *cobra.Command {
	return &cobra.Command{
		Use:   "list",
		Short: "List terminal sessions",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.list", nil)
			return rpcErr(resp, err)
		},
	}
}

func termKillCmd() *cobra.Command {
	var session string
	cmd := &cobra.Command{
		Use:   "kill",
		Short: "Kill a terminal session",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.kill", map[string]string{"session": session})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&session, "session", "", "session ID")
	return cmd
}

// --- browser (multi-tab, project-isolated) ---

func browserCmd() *cobra.Command {
	cmd := &cobra.Command{Use: "browser", Short: "Manage browser instances (project-isolated, multi-tab)"}
	cmd.AddCommand(
		browserLaunchCmd(),
		browserTabCmd(),
		browserNavCmd(),
		browserClickCmd(),
		browserTypeCmd(),
		browserScreenshotCmd(),
		browserEvalCmd(),
		browserListCmd(),
		browserKillCmd(),
	)
	return cmd
}

func browserLaunchCmd() *cobra.Command {
	var project string
	var headless bool
	cmd := &cobra.Command{
		Use:   "launch",
		Short: "Launch a Chrome instance for a project",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.launch", map[string]interface{}{"project": project, "headless": headless})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().BoolVar(&headless, "headless", false, "run Chrome in headless mode (no window)")
	return cmd
}

// browser tab create/list/close
func browserTabCmd() *cobra.Command {
	cmd := &cobra.Command{Use: "tab", Short: "Manage browser tabs"}
	cmd.AddCommand(
		browserTabCreateCmd(),
		browserTabListCmd(),
		browserTabCloseCmd(),
	)
	return cmd
}

func browserTabCreateCmd() *cobra.Command {
	var project, url string
	cmd := &cobra.Command{
		Use:   "create",
		Short: "Open a new tab in a project's browser, returns tab ID",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.tab.create", map[string]string{"project": project, "url": url})
			if err != nil {
				return err
			}
			if resp.Error != "" {
				return fmt.Errorf(resp.Error)
			}
			fmt.Println(resp.Result.(map[string]any)["tab"])
			return nil
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&url, "url", "about:blank", "URL to open")
	return cmd
}

func browserTabListCmd() *cobra.Command {
	var project string
	cmd := &cobra.Command{
		Use:   "list",
		Short: "List tabs in a project's browser",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.tab.list", map[string]string{"project": project})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	return cmd
}

func browserTabCloseCmd() *cobra.Command {
	var project, tab string
	cmd := &cobra.Command{
		Use:   "close",
		Short: "Close a browser tab",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.tab.close", map[string]string{"project": project, "tab": tab})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&tab, "tab", "", "tab ID")
	return cmd
}

func browserNavCmd() *cobra.Command {
	var project, tab, url string
	cmd := &cobra.Command{
		Use:   "nav",
		Short: "Navigate a tab to a URL",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.nav", map[string]string{"project": project, "tab": tab, "url": url})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&tab, "tab", "", "tab ID")
	cmd.Flags().StringVar(&url, "url", "", "URL")
	return cmd
}

func browserClickCmd() *cobra.Command {
	var project, tab, selector string
	cmd := &cobra.Command{
		Use:   "click",
		Short: "Click an element by CSS selector",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.click", map[string]string{"project": project, "tab": tab, "selector": selector})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&tab, "tab", "", "tab ID")
	cmd.Flags().StringVar(&selector, "selector", "", "CSS selector")
	return cmd
}

func browserTypeCmd() *cobra.Command {
	var project, tab, selector, text string
	cmd := &cobra.Command{
		Use:   "type",
		Short: "Type text into an element",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.type", map[string]string{"project": project, "tab": tab, "selector": selector, "text": text})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&tab, "tab", "", "tab ID")
	cmd.Flags().StringVar(&selector, "selector", "", "CSS selector")
	cmd.Flags().StringVar(&text, "text", "", "text to type")
	return cmd
}

func browserScreenshotCmd() *cobra.Command {
	var project, tab string
	cmd := &cobra.Command{
		Use:   "screenshot",
		Short: "Capture a screenshot (base64 to stdout)",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.screenshot", map[string]string{"project": project, "tab": tab})
			if err != nil {
				return err
			}
			if resp.Error != "" {
				return fmt.Errorf(resp.Error)
			}
			b64 := resp.Result.(map[string]any)["data"].(string)
			raw, _ := base64.StdEncoding.DecodeString(b64)
			os.Stdout.Write(raw)
			return nil
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&tab, "tab", "", "tab ID")
	return cmd
}

func browserEvalCmd() *cobra.Command {
	var project, tab, expr string
	cmd := &cobra.Command{
		Use:   "eval",
		Short: "Evaluate a JS expression",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.eval", map[string]string{"project": project, "tab": tab, "expr": expr})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&tab, "tab", "", "tab ID")
	cmd.Flags().StringVar(&expr, "expr", "", "JS expression")
	return cmd
}

func browserListCmd() *cobra.Command {
	return &cobra.Command{
		Use:   "list",
		Short: "List browser instances",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.list", nil)
			return rpcErr(resp, err)
		},
	}
}

func browserKillCmd() *cobra.Command {
	var project string
	cmd := &cobra.Command{
		Use:   "kill",
		Short: "Kill a project's browser instance",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("browser.kill", map[string]string{"project": project})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	return cmd
}

// --- project (CRUD) ---

func projectCmd() *cobra.Command {
	cmd := &cobra.Command{Use: "project", Short: "Manage projects (CRUD)"}
	cmd.AddCommand(projectCreateCmd(), projectListCmd(), projectDeleteCmd(), projectUpdateCmd())
	return cmd
}

func projectCreateCmd() *cobra.Command {
	var name, cwd string
	var headless bool
	cmd := &cobra.Command{
		Use:   "create",
		Short: "Create a project",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("project.create", map[string]any{"name": name, "cwd": cwd, "headless": headless})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&name, "name", "", "project name")
	cmd.Flags().StringVar(&cwd, "cwd", "", "working directory")
	cmd.Flags().BoolVar(&headless, "headless", false, "browser headless mode")
	return cmd
}

func projectListCmd() *cobra.Command {
	return &cobra.Command{
		Use:   "list",
		Short: "List projects",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("project.list", nil)
			return rpcErr(resp, err)
		},
	}
}

func projectDeleteCmd() *cobra.Command {
	var name string
	cmd := &cobra.Command{
		Use:   "delete",
		Short: "Delete a project",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("project.delete", map[string]string{"name": name})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&name, "name", "", "project name")
	return cmd
}

func projectUpdateCmd() *cobra.Command {
	var name, cwd string
	var headless bool
	cmd := &cobra.Command{
		Use:   "update",
		Short: "Update a project",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("project.update", map[string]any{"name": name, "cwd": cwd, "headless": headless})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&name, "name", "", "project name")
	cmd.Flags().StringVar(&cwd, "cwd", "", "working directory")
	cmd.Flags().BoolVar(&headless, "headless", false, "browser headless mode")
	return cmd
}

// --- helpers ---

func rpcErr(resp *rpc.Response, err error) error {
	if err != nil {
		return err
	}
	if resp.Error != "" {
		return fmt.Errorf(resp.Error)
	}
	printJSON(resp.Result)
	return nil
}

func printJSON(v any) {
	b, _ := json.Marshal(v)
	fmt.Println(string(b))
}

// unescape converts common escape sequences (\n, \t, \r) for CLI usage.
func unescape(s string) string {
	s = strings.ReplaceAll(s, "\\n", "\n")
	s = strings.ReplaceAll(s, "\\t", "\t")
	s = strings.ReplaceAll(s, "\\r", "\r")
	return s
}
