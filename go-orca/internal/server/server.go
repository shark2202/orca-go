package server

import (
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io/fs"
	"log"
	"net/http"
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
	Session string `json:"session"`
	Data    string `json:"data"`
}
type termIDParams struct {
	Session string `json:"session"`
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
type brwTabIDParams struct {
	Project string `json:"project"`
	Tab     string `json:"tab"`
}
type brwNavParams struct {
	Project string `json:"project"`
	Tab     string `json:"tab"`
	URL     string `json:"url"`
}
type brwClickParams struct {
	Project  string `json:"project"`
	Tab      string `json:"tab"`
	Selector string `json:"selector"`
}
type brwTypeParams struct {
	Project  string `json:"project"`
	Tab      string `json:"tab"`
	Selector string `json:"selector"`
	Text     string `json:"text"`
}
type brwEvalParams struct {
	Project string `json:"project"`
	Tab     string `json:"tab"`
	Expr    string `json:"expr"`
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
		return map[string]bool{"ok": true}, s.termMgr.Send(pm.Session, pm.Data)
	})
	s.rpcSrv.Handle("terminal.output", func(p any) (any, error) {
		var pm termIDParams
		reparam(p, &pm)
		out, err := s.termMgr.Output(pm.Session)
		return map[string]string{"data": string(out)}, err
	})
	s.rpcSrv.Handle("terminal.list", func(_ any) (any, error) {
		return s.termMgr.List(), nil
	})
	s.rpcSrv.Handle("terminal.kill", func(p any) (any, error) {
		var pm termIDParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.termMgr.Kill(pm.Session)
	})
	s.rpcSrv.Handle("terminal.resize", func(p any) (any, error) {
		var pm termResizeParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.termMgr.Resize(pm.Session, pm.Rows, pm.Cols)
	})

	// --- Browser (project-isolated, multi-tab) ---
	s.rpcSrv.Handle("browser.launch", func(p any) (any, error) {
		var pm brwProjectParams
		reparam(p, &pm)
		_, err := s.brwMgr.Launch(pm.Project, pm.Headless)
		return map[string]bool{"ok": true}, err
	})
	s.rpcSrv.Handle("browser.tab.create", func(p any) (any, error) {
		var pm brwTabCreateParams
		reparam(p, &pm)
		tabID, err := s.brwMgr.CreateTab(pm.Project, pm.URL)
		return map[string]string{"tab": tabID}, err
	})
	s.rpcSrv.Handle("browser.tab.list", func(p any) (any, error) {
		var pm brwProjectParams
		reparam(p, &pm)
		return s.brwMgr.ListTabs(pm.Project)
	})
	s.rpcSrv.Handle("browser.tab.close", func(p any) (any, error) {
		var pm brwTabIDParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.CloseTab(pm.Project, pm.Tab)
	})
	s.rpcSrv.Handle("browser.nav", func(p any) (any, error) {
		var pm brwNavParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Nav(pm.Project, pm.Tab, pm.URL)
	})
	s.rpcSrv.Handle("browser.click", func(p any) (any, error) {
		var pm brwClickParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Click(pm.Project, pm.Tab, pm.Selector)
	})
	s.rpcSrv.Handle("browser.type", func(p any) (any, error) {
		var pm brwTypeParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Type(pm.Project, pm.Tab, pm.Selector, pm.Text)
	})
	s.rpcSrv.Handle("browser.screenshot", func(p any) (any, error) {
		var pm brwTabIDParams
		reparam(p, &pm)
		buf, err := s.brwMgr.Screenshot(pm.Project, pm.Tab)
		if err != nil {
			return nil, err
		}
		return map[string]string{"data": base64.StdEncoding.EncodeToString(buf)}, nil
	})
	s.rpcSrv.Handle("browser.eval", func(p any) (any, error) {
		var pm brwEvalParams
		reparam(p, &pm)
		return s.brwMgr.Eval(pm.Project, pm.Tab, pm.Expr)
	})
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
	s.rpcSrv.Handle("browser.list", func(_ any) (any, error) {
		return s.brwMgr.List(), nil
	})
	s.rpcSrv.Handle("browser.kill", func(p any) (any, error) {
		var pm brwProjectParams
		reparam(p, &pm)
		return map[string]bool{"ok": true}, s.brwMgr.Kill(pm.Project)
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
