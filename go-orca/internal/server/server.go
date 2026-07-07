package server

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io/fs"
	"log"
	"net/http"
	"runtime"
	"sync"
	"time"

	"github.com/gorilla/websocket"
	"github.com/orca/go-orca/internal/browser"
	"github.com/orca/go-orca/internal/project"
	"github.com/orca/go-orca/internal/rpc"
	"github.com/orca/go-orca/internal/terminal"
)

// Server is the daemon: RPC + HTTP + WebSocket.
type Server struct {
	termMgr   *terminal.Manager
	brwMgr    *browser.Manager
	projStore *project.Store
	rpcSrv    *rpc.Server
	upgrader  websocket.Upgrader
}

func New() *Server {
	return &Server{
		termMgr:   terminal.NewManager(),
		brwMgr:    browser.NewManager(),
		projStore: project.NewStore(),
		rpcSrv:    rpc.NewServer(),
		upgrader:  websocket.Upgrader{CheckOrigin: func(r *http.Request) bool { return true }},
	}
}

func (s *Server) Start() error {
	s.registerHandlers()
	if err := s.rpcSrv.Listen(); err != nil {
		return err
	}
	go s.rpcSrv.Serve()
	http.HandleFunc("/rpc", s.handleHTTPRPC)
	http.HandleFunc("/ws", s.handleWS)
	http.HandleFunc("/", s.serveWeb)
	log.Println("[go-orca] daemon: RPC on unix socket, Web UI on http://localhost:7777")
	return http.ListenAndServe(":7777", nil)
}

// handleHTTPRPC bridges browser fetch('/rpc') → RPC handlers.
func (s *Server) handleHTTPRPC(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Method string `json:"method"`
		Params any    `json:"params"`
	}
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		http.Error(w, err.Error(), 400)
		return
	}
	result, err := s.rpcSrv.Dispatch(req.Method, req.Params)
	resp := map[string]any{}
	if err != nil {
		resp["error"] = err.Error()
	} else {
		resp["result"] = result
	}
	w.Header().Set("Content-Type", "application/json")
	json.NewEncoder(w).Encode(resp)
}

// --- param types ---

type termCreateParams struct {
	Project string `json:"project"`
	Cwd     string `json:"cwd"`
}
type termSendParams struct {
	Terminal  string `json:"terminal"`
	Text      string `json:"text"`
	Enter     bool   `json:"enter,omitempty"`
	Interrupt bool   `json:"interrupt,omitempty"`
}
type termIDParams struct {
	Terminal string `json:"terminal"`
}
type termResizeParams struct {
	Session string `json:"session"`
	Rows    int    `json:"rows"`
	Cols    int    `json:"cols"`
}
type brwProjectParams struct {
	Project  string `json:"project"`
	Headless bool   `json:"headless,omitempty"`
}
type brwPageParams struct {
	Project string `json:"project"`
	Page    string `json:"page"`
}
type brwGotoParams struct {
	Project string `json:"project"`
	Page    string `json:"page"`
	URL     string `json:"url"`
}
type brwElementParams struct {
	Project string `json:"project"`
	Page    string `json:"page"`
	Element string `json:"element"`
}
type brwTypeParams struct {
	Project string `json:"project"`
	Page    string `json:"page"`
	Input   string `json:"input"`
}
type brwEvalParams struct {
	Project    string `json:"project"`
	Page       string `json:"page"`
	Expression string `json:"expression"`
}
type brwFillParams struct {
	Project string `json:"project"`
	Page    string `json:"page"`
	Element string `json:"element"`
	Value   string `json:"value"`
}
type brwKeypressParams struct {
	Project string `json:"project"`
	Page    string `json:"page"`
	Key     string `json:"key"`
}
type brwScrollParams struct {
	Project   string `json:"project"`
	Page      string `json:"page"`
	Direction string `json:"direction"`
	Amount    int    `json:"amount,omitempty"`
}
type brwWaitParams struct {
	Project   string `json:"project"`
	Page      string `json:"page"`
	TimeoutMs int    `json:"timeoutMs,omitempty"`
}
type brwSwitchParams struct {
	Project string `json:"project"`
	Page    string `json:"page"`
	Index   int    `json:"index,omitempty"`
}
type termWaitParams struct {
	Terminal  string `json:"terminal"`
	For       string `json:"for"`
	TimeoutMs int    `json:"timeoutMs,omitempty"`
}
type termRenameParams struct {
	Terminal string `json:"terminal"`
	Title    string `json:"title"`
}
type brwTabCreateParams struct {
	Project string `json:"project"`
	URL     string `json:"url"`
}
type brwClickAtParams struct {
	Project string  `json:"project"`
	Tab     string  `json:"tab"`
	X       float64 `json:"x"`
	Y       float64 `json:"y"`
}
type brwTypeTextParams struct {
	Project string `json:"project"`
	Tab     string `json:"tab"`
	Text    string `json:"text"`
}
type brwPressKeyParams struct {
	Project string `json:"project"`
	Tab     string `json:"tab"`
	KeyCode int    `json:"keyCode"`
}
type projCreateParams struct {
	Name     string `json:"name"`
	Cwd      string `json:"cwd"`
	Headless bool   `json:"headless"`
}
type projNameParams struct {
	Name string `json:"name"`
}
type projUpdateParams struct {
	Name     string `json:"name"`
	Cwd      string `json:"cwd"`
	Headless bool   `json:"headless"`
}

func (s *Server) registerHandlers() {
	// --- Project CRUD ---
	s.rpcSrv.Handle("project.create", func(p any) (any, error) {
		var pm projCreateParams
		reparam(p, &pm)
		return s.projStore.Create(pm.Name, pm.Cwd, pm.Headless)
	})
	s.rpcSrv.Handle("project.list", func(_ any) (any, error) {
		return s.projStore.List(), nil
	})
	s.rpcSrv.Handle("project.update", func(p any) (any, error) {
		var pm projUpdateParams
		reparam(p, &pm)
		return s.projStore.Update(pm.Name, pm.Cwd, pm.Headless)
	})
	s.rpcSrv.Handle("project.delete", func(p any) (any, error) {
		var pm projNameParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.projStore.Delete(pm.Name)
	})

	// --- Terminal (project-scoped) ---
	s.rpcSrv.Handle("terminal.create", func(p any) (any, error) {
		var pm termCreateParams
		reparam(p, &pm)
		id, err := s.termMgr.Create(pm.Project, pm.Cwd)
		return map[string]string{"session": id}, err
	})
	s.rpcSrv.Handle("terminal.send", func(p any) (any, error) {
		var pm termSendParams
		reparam(p, &pm)
		data := pm.Text
		if pm.Interrupt {
			data = "\x03" + data
		}
		if pm.Enter {
			if runtime.GOOS == "windows" {
				data += "\r"
			} else {
				data += "\n"
			}
		}
		return map[string]bool{"ok": true}, s.termMgr.Send(pm.Terminal, data)
	})
	s.rpcSrv.Handle("terminal.read", func(p any) (any, error) {
		var pm termIDParams
		reparam(p, &pm)
		out, err := s.termMgr.Output(pm.Terminal)
		return map[string]string{"data": string(out)}, err
	})
	s.rpcSrv.Handle("terminal.list", func(_ any) (any, error) {
		return s.termMgr.List(), nil
	})
	s.rpcSrv.Handle("terminal.stop", func(p any) (any, error) {
		var pm termIDParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.termMgr.Kill(pm.Terminal)
	})
	s.rpcSrv.Handle("terminal.resize", func(p any) (any, error) {
		var pm termResizeParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.termMgr.Resize(pm.Session, pm.Rows, pm.Cols)
	})

	// --- Browser lifecycle (project-isolated) ---
	s.rpcSrv.Handle("browser.launch", func(p any) (any, error) {
		var pm brwProjectParams
		reparam(p, &pm)
		_, err := s.brwMgr.Launch(pm.Project, pm.Headless)
		return map[string]bool{"ok": true}, err
	})
	s.rpcSrv.Handle("browser.list", func(_ any) (any, error) {
		return s.brwMgr.List(), nil
	})
	s.rpcSrv.Handle("browser.kill", func(p any) (any, error) {
		var pm brwProjectParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Kill(pm.Project)
	})

	// --- Tab management (flattened top-level) ---
	s.rpcSrv.Handle("tab.create", func(p any) (any, error) {
		var pm brwTabCreateParams
		reparam(p, &pm)
		tabID, err := s.brwMgr.CreateTab(pm.Project, pm.URL)
		return map[string]string{"tab": tabID}, err
	})
	s.rpcSrv.Handle("tab.list", func(p any) (any, error) {
		var pm brwProjectParams
		reparam(p, &pm)
		return s.brwMgr.ListTabs(pm.Project)
	})
	s.rpcSrv.Handle("tab.close", func(p any) (any, error) {
		var pm brwPageParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.CloseTab(pm.Project, pm.Page)
	})

	// --- Browser interaction (flattened top-level) ---
	s.rpcSrv.Handle("snapshot", func(p any) (any, error) {
		var pm brwPageParams
		reparam(p, &pm)
		return s.brwMgr.Snapshot(pm.Project, pm.Page)
	})
	s.rpcSrv.Handle("goto", func(p any) (any, error) {
		var pm brwGotoParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Nav(pm.Project, pm.Page, pm.URL)
	})
	s.rpcSrv.Handle("click", func(p any) (any, error) {
		var pm brwElementParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Click(pm.Project, pm.Page, pm.Element)
	})
	s.rpcSrv.Handle("type", func(p any) (any, error) {
		var pm brwTypeParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.TypeText(pm.Project, pm.Page, pm.Input)
	})
	s.rpcSrv.Handle("eval", func(p any) (any, error) {
		var pm brwEvalParams
		reparam(p, &pm)
		return s.brwMgr.Eval(pm.Project, pm.Page, pm.Expression)
	})
	s.rpcSrv.Handle("screenshot", func(p any) (any, error) {
		var pm brwPageParams
		reparam(p, &pm)
		buf, err := s.brwMgr.Screenshot(pm.Project, pm.Page)
		if err != nil {
			return nil, err
		}
		return map[string]string{"data": base64.StdEncoding.EncodeToString(buf)}, nil
	})

	// --- Browser interaction P1 (flattened top-level) ---
	s.rpcSrv.Handle("fill", func(p any) (any, error) {
		var pm brwFillParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Fill(pm.Project, pm.Page, pm.Element, pm.Value)
	})
	s.rpcSrv.Handle("select", func(p any) (any, error) {
		var pm brwFillParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Select(pm.Project, pm.Page, pm.Element, pm.Value)
	})
	s.rpcSrv.Handle("hover", func(p any) (any, error) {
		var pm brwElementParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Hover(pm.Project, pm.Page, pm.Element)
	})
	s.rpcSrv.Handle("keypress", func(p any) (any, error) {
		var pm brwKeypressParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.KeyPress(pm.Project, pm.Page, pm.Key)
	})
	s.rpcSrv.Handle("scroll", func(p any) (any, error) {
		var pm brwScrollParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Scroll(pm.Project, pm.Page, pm.Direction, pm.Amount)
	})
	s.rpcSrv.Handle("back", func(p any) (any, error) {
		var pm brwPageParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Back(pm.Project, pm.Page)
	})
	s.rpcSrv.Handle("forward", func(p any) (any, error) {
		var pm brwPageParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Forward(pm.Project, pm.Page)
	})
	s.rpcSrv.Handle("reload", func(p any) (any, error) {
		var pm brwPageParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Reload(pm.Project, pm.Page)
	})
	s.rpcSrv.Handle("wait", func(p any) (any, error) {
		var pm brwWaitParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Wait(pm.Project, pm.Page, pm.TimeoutMs)
	})

	// --- Tab management P1 ---
	s.rpcSrv.Handle("tab.show", func(p any) (any, error) {
		var pm brwPageParams
		reparam(p, &pm)
		return s.brwMgr.ShowTab(pm.Project, pm.Page)
	})
	s.rpcSrv.Handle("tab.current", func(p any) (any, error) {
		var pm brwProjectParams
		reparam(p, &pm)
		id, err := s.brwMgr.CurrentTab(pm.Project)
		if err != nil {
			return nil, err
		}
		return map[string]string{"page": id}, nil
	})
	s.rpcSrv.Handle("tab.switch", func(p any) (any, error) {
		var pm brwSwitchParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.SwitchTab(pm.Project, pm.Page, pm.Index)
	})

	// --- Terminal P1 ---
	s.rpcSrv.Handle("terminal.show", func(p any) (any, error) {
		var pm termIDParams
		reparam(p, &pm)
		return s.termMgr.Show(pm.Terminal)
	})
	s.rpcSrv.Handle("terminal.wait", func(p any) (any, error) {
		var pm termWaitParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.termMgr.Wait(pm.Terminal, pm.For, pm.TimeoutMs)
	})
	s.rpcSrv.Handle("terminal.rename", func(p any) (any, error) {
		var pm termRenameParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.termMgr.Rename(pm.Terminal, pm.Title)
	})
	s.rpcSrv.Handle("terminal.close", func(p any) (any, error) {
		var pm termIDParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.termMgr.Kill(pm.Terminal)
	})

	// --- GUI helpers (WebSocket screencast bridge, internal) ---
	s.rpcSrv.Handle("browser.clickat", func(p any) (any, error) {
		var pm brwClickAtParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.ClickAt(pm.Project, pm.Tab, pm.X, pm.Y)
	})
	s.rpcSrv.Handle("browser.typetext", func(p any) (any, error) {
		var pm brwTypeTextParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.TypeText(pm.Project, pm.Tab, pm.Text)
	})
	s.rpcSrv.Handle("browser.presskey", func(p any) (any, error) {
		var pm brwPressKeyParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.PressKey(pm.Project, pm.Tab, pm.KeyCode)
	})
}

// --- WebSocket: live terminal output + browser screencast ---

func (s *Server) handleWS(w http.ResponseWriter, r *http.Request) {
	conn, err := s.upgrader.Upgrade(w, r, nil)
	if err != nil {
		return
	}
	defer conn.Close()

	connMu := &sync.Mutex{}
	subs := make(map[string]chan []byte) // session -> per-client channel

	// Pump: fan-in from all subscribed channels to this WebSocket client
	go func() {
		ticker := time.NewTicker(10 * time.Millisecond)
		defer ticker.Stop()
		for range ticker.C {
			connMu.Lock()
			for session, ch := range subs {
				select {
				case data, ok := <-ch:
					if !ok {
						// PTY session ended, clean up
						delete(subs, session)
						continue
					}
					msg, _ := json.Marshal(map[string]string{
						"type":    "pty",
						"session": session,
						"data":    base64.StdEncoding.EncodeToString(data),
					})
					conn.WriteMessage(websocket.TextMessage, msg)
				default:
				}
			}
			connMu.Unlock()
		}
	}()

	// Read: subscribe/input/resize/screencast
	for {
		_, msg, err := conn.ReadMessage()
		if err != nil {
			break
		}
		var cmd struct {
			Action  string  `json:"action"`
			Session string  `json:"session"`
			Project string  `json:"project"`
			Tab     string  `json:"tab"`
			Data    string  `json:"data,omitempty"`
			Rows    int     `json:"rows,omitempty"`
			Cols    int     `json:"cols,omitempty"`
			X       float64 `json:"x,omitempty"`
			Y       float64 `json:"y,omitempty"`
			Text    string  `json:"text,omitempty"`
			KeyCode int     `json:"keyCode,omitempty"`
		}
		if json.Unmarshal(msg, &cmd) != nil {
			continue
		}
		connMu.Lock()
		switch cmd.Action {
		case "subscribe":
			if _, ok := subs[cmd.Session]; !ok {
				if ch, ok2 := s.termMgr.Subscribe(cmd.Session); ok2 {
					subs[cmd.Session] = ch
				}
			}
		case "unsubscribe":
			if ch, ok := subs[cmd.Session]; ok {
				delete(subs, cmd.Session)
				s.termMgr.Unsubscribe(cmd.Session, ch)
			}
		case "input":
			if raw, err := base64.StdEncoding.DecodeString(cmd.Data); err == nil {
				s.termMgr.Send(cmd.Session, string(raw))
			}
		case "resize":
			s.termMgr.Resize(cmd.Session, cmd.Rows, cmd.Cols)
		case "screencast.start":
			s.brwMgr.StartScreencast(cmd.Project, cmd.Tab, func(b64 string) {
				connMu.Lock()
				msg, _ := json.Marshal(map[string]any{
					"type":    "screencast",
					"project": cmd.Project,
					"tab":     cmd.Tab,
					"data":    b64,
				})
				conn.WriteMessage(websocket.TextMessage, msg)
				connMu.Unlock()
			})
		case "screencast.stop":
			s.brwMgr.StopScreencast(cmd.Project, cmd.Tab)
		case "screencast.click":
			s.brwMgr.ClickAt(cmd.Project, cmd.Tab, cmd.X, cmd.Y)
		case "screencast.type":
			s.brwMgr.TypeText(cmd.Project, cmd.Tab, cmd.Text)
		case "screencast.key":
			s.brwMgr.PressKey(cmd.Project, cmd.Tab, cmd.KeyCode)
		}
		connMu.Unlock()
	}
	// Tear down: unsubscribe all channels on disconnect
	for session, ch := range subs {
		s.termMgr.Unsubscribe(session, ch)
	}
}

func (s *Server) serveWeb(w http.ResponseWriter, r *http.Request) {
	sub, _ := fs.Sub(webFS, "web")
	http.FileServer(http.FS(sub)).ServeHTTP(w, r)
}

func reparam(params any, target any) {
	b, _ := json.Marshal(params)
	json.Unmarshal(b, target)
}

var _ = fmt.Sprintf
