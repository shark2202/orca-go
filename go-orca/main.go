package main

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
	"os"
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
	root.AddCommand(serveCmd(), terminalCmd(), browserCmd(), guiCmd(), projectCmd(),
		tabCmd(), snapshotCmd(), gotoCmd(), clickCmd(), typeCmd(), evalCmd(), screenshotCmd(),
		fillCmd(), selectCmd(), hoverCmd(), keypressCmd(), scrollCmd(),
		backCmd(), forwardCmd(), reloadCmd(), waitCmd())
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
		termReadCmd(),
		termListCmd(),
		termStopCmd(),
		termShowCmd(),
		termWaitCmd(),
		termRenameCmd(),
		termCloseCmd(),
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
	var terminal, text string
	var enter, interrupt bool
	cmd := &cobra.Command{
		Use:   "send",
		Short: "Send input to a terminal session",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.send", map[string]any{
				"terminal":  terminal,
				"text":      text,
				"enter":     enter,
				"interrupt": interrupt,
			})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&terminal, "terminal", "", "terminal handle")
	cmd.Flags().StringVar(&text, "text", "", "text to send")
	cmd.Flags().BoolVar(&enter, "enter", false, "append Enter (newline)")
	cmd.Flags().BoolVar(&interrupt, "interrupt", false, "send Ctrl+C before text")
	return cmd
}

func termReadCmd() *cobra.Command {
	var terminal string
	cmd := &cobra.Command{
		Use:   "read",
		Short: "Read buffered output from a terminal session",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.read", map[string]string{"terminal": terminal})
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
	cmd.Flags().StringVar(&terminal, "terminal", "", "terminal handle")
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

func termStopCmd() *cobra.Command {
	var terminal string
	cmd := &cobra.Command{
		Use:   "stop",
		Short: "Stop a terminal session",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.stop", map[string]string{"terminal": terminal})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&terminal, "terminal", "", "terminal handle")
	return cmd
}

// --- browser lifecycle (project-isolated) ---

func browserCmd() *cobra.Command {
	cmd := &cobra.Command{Use: "browser", Short: "Manage browser instances (project-isolated)"}
	cmd.AddCommand(
		browserLaunchCmd(),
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

// --- tab management (flattened top-level) ---

func tabCmd() *cobra.Command {
	cmd := &cobra.Command{Use: "tab", Short: "Manage browser tabs"}
	cmd.AddCommand(tabCreateCmd(), tabListCmd(), tabCloseCmd(), tabShowCmd(), tabCurrentCmd(), tabSwitchCmd())
	return cmd
}

func tabCreateCmd() *cobra.Command {
	var project, url string
	cmd := &cobra.Command{
		Use:   "create",
		Short: "Open a new tab, returns tab ID",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("tab.create", map[string]string{"project": project, "url": url})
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

func tabListCmd() *cobra.Command {
	var project string
	cmd := &cobra.Command{
		Use:   "list",
		Short: "List tabs in a project's browser",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("tab.list", map[string]string{"project": project})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	return cmd
}

func tabCloseCmd() *cobra.Command {
	var project, page string
	cmd := &cobra.Command{
		Use:   "close",
		Short: "Close a browser tab",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("tab.close", map[string]string{"project": project, "page": page})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	return cmd
}

// --- browser interaction (flattened top-level) ---

func snapshotCmd() *cobra.Command {
	var project, page string
	cmd := &cobra.Command{
		Use:   "snapshot",
		Short: "Accessibility snapshot, returns element ref tree",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("snapshot", map[string]string{"project": project, "page": page})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	return cmd
}

func gotoCmd() *cobra.Command {
	var project, page, url string
	cmd := &cobra.Command{
		Use:   "goto",
		Short: "Navigate a tab to a URL",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("goto", map[string]string{"project": project, "page": page, "url": url})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().StringVar(&url, "url", "", "URL")
	return cmd
}

func clickCmd() *cobra.Command {
	var project, page, element string
	cmd := &cobra.Command{
		Use:   "click",
		Short: "Click an element (ref from snapshot or CSS selector)",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("click", map[string]string{"project": project, "page": page, "element": element})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().StringVar(&element, "element", "", "element ref (@eN) or CSS selector")
	return cmd
}

func typeCmd() *cobra.Command {
	var project, page, input string
	cmd := &cobra.Command{
		Use:   "type",
		Short: "Type text at current focus",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("type", map[string]string{"project": project, "page": page, "input": input})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().StringVar(&input, "input", "", "text to type")
	return cmd
}

func evalCmd() *cobra.Command {
	var project, page, expression string
	cmd := &cobra.Command{
		Use:   "eval",
		Short: "Evaluate a JS expression",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("eval", map[string]string{"project": project, "page": page, "expression": expression})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().StringVar(&expression, "expression", "", "JS expression")
	return cmd
}

func screenshotCmd() *cobra.Command {
	var project, page string
	cmd := &cobra.Command{
		Use:   "screenshot",
		Short: "Capture a screenshot (PNG to stdout)",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("screenshot", map[string]string{"project": project, "page": page})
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
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	return cmd
}

// --- browser interaction P1 (flattened top-level) ---

func fillCmd() *cobra.Command {
	var project, page, element, value string
	cmd := &cobra.Command{
		Use:   "fill",
		Short: "Clear an element and enter text into it",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("fill", map[string]string{"project": project, "page": page, "element": element, "value": value})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().StringVar(&element, "element", "", "element ref (@eN) or CSS selector")
	cmd.Flags().StringVar(&value, "value", "", "text to enter")
	return cmd
}

func selectCmd() *cobra.Command {
	var project, page, element, value string
	cmd := &cobra.Command{
		Use:   "select",
		Short: "Select an option in a <select> element",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("select", map[string]string{"project": project, "page": page, "element": element, "value": value})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().StringVar(&element, "element", "", "element ref (@eN)")
	cmd.Flags().StringVar(&value, "value", "", "option value to select")
	return cmd
}

func hoverCmd() *cobra.Command {
	var project, page, element string
	cmd := &cobra.Command{
		Use:   "hover",
		Short: "Hover over an element",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("hover", map[string]string{"project": project, "page": page, "element": element})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().StringVar(&element, "element", "", "element ref (@eN) or CSS selector")
	return cmd
}

func keypressCmd() *cobra.Command {
	var project, page, key string
	cmd := &cobra.Command{
		Use:   "keypress",
		Short: "Press a key (e.g. Enter, Tab, Escape)",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("keypress", map[string]string{"project": project, "page": page, "key": key})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().StringVar(&key, "key", "", "DOM key name (Enter, Tab, Escape, ArrowUp, etc.)")
	return cmd
}

func scrollCmd() *cobra.Command {
	var project, page, direction string
	var amount int
	cmd := &cobra.Command{
		Use:   "scroll",
		Short: "Scroll the page",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("scroll", map[string]any{"project": project, "page": page, "direction": direction, "amount": amount})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().StringVar(&direction, "direction", "down", "up or down")
	cmd.Flags().IntVar(&amount, "amount", 0, "pixels to scroll (default 600)")
	return cmd
}

func backCmd() *cobra.Command {
	var project, page string
	cmd := &cobra.Command{
		Use:   "back",
		Short: "Navigate back in history",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("back", map[string]string{"project": project, "page": page})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	return cmd
}

func forwardCmd() *cobra.Command {
	var project, page string
	cmd := &cobra.Command{
		Use:   "forward",
		Short: "Navigate forward in history",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("forward", map[string]string{"project": project, "page": page})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	return cmd
}

func reloadCmd() *cobra.Command {
	var project, page string
	cmd := &cobra.Command{
		Use:   "reload",
		Short: "Reload the current page",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("reload", map[string]string{"project": project, "page": page})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	return cmd
}

func waitCmd() *cobra.Command {
	var project, page string
	var timeoutMs int
	cmd := &cobra.Command{
		Use:   "wait",
		Short: "Wait for the page to be idle",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("wait", map[string]any{"project": project, "page": page, "timeoutMs": timeoutMs})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().IntVar(&timeoutMs, "timeout", 0, "timeout in ms (default 30000)")
	return cmd
}

// --- tab management P1 ---

func tabShowCmd() *cobra.Command {
	var project, page string
	cmd := &cobra.Command{
		Use:   "show",
		Short: "Show details of a specific tab",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("tab.show", map[string]string{"project": project, "page": page})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	return cmd
}

func tabCurrentCmd() *cobra.Command {
	var project string
	cmd := &cobra.Command{
		Use:   "current",
		Short: "Show the current active tab",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("tab.current", map[string]string{"project": project})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	return cmd
}

func tabSwitchCmd() *cobra.Command {
	var project, page string
	var index int
	cmd := &cobra.Command{
		Use:   "switch",
		Short: "Switch to a tab by page ID or index",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("tab.switch", map[string]any{"project": project, "page": page, "index": index})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&project, "project", "", "project ID")
	cmd.Flags().StringVar(&page, "page", "", "page ID")
	cmd.Flags().IntVar(&index, "index", -1, "tab index (0-based)")
	return cmd
}

// --- terminal P1 ---

func termShowCmd() *cobra.Command {
	var terminal string
	cmd := &cobra.Command{
		Use:   "show",
		Short: "Show terminal session metadata and output preview",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.show", map[string]string{"terminal": terminal})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&terminal, "terminal", "", "terminal handle")
	return cmd
}

func termWaitCmd() *cobra.Command {
	var terminal, condition string
	var timeoutMs int
	cmd := &cobra.Command{
		Use:   "wait",
		Short: "Wait for a condition (exit or tui-idle)",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.wait", map[string]any{"terminal": terminal, "for": condition, "timeoutMs": timeoutMs})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&terminal, "terminal", "", "terminal handle")
	cmd.Flags().StringVar(&condition, "for", "exit", "condition: exit or tui-idle")
	cmd.Flags().IntVar(&timeoutMs, "timeout-ms", 0, "timeout in ms (default 30000)")
	return cmd
}

func termRenameCmd() *cobra.Command {
	var terminal, title string
	cmd := &cobra.Command{
		Use:   "rename",
		Short: "Rename a terminal session",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.rename", map[string]string{"terminal": terminal, "title": title})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&terminal, "terminal", "", "terminal handle")
	cmd.Flags().StringVar(&title, "title", "", "new title")
	return cmd
}

func termCloseCmd() *cobra.Command {
	var terminal string
	cmd := &cobra.Command{
		Use:   "close",
		Short: "Close a terminal session",
		RunE: func(cmd *cobra.Command, args []string) error {
			resp, err := rpc.Call("terminal.close", map[string]string{"terminal": terminal})
			return rpcErr(resp, err)
		},
	}
	cmd.Flags().StringVar(&terminal, "terminal", "", "terminal handle")
	return cmd
}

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
