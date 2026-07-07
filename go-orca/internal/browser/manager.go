package browser

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"github.com/chromedp/cdproto/accessibility"
	"github.com/chromedp/cdproto/cdp"
	"github.com/chromedp/cdproto/dom"
	"github.com/chromedp/cdproto/input"
	"github.com/chromedp/cdproto/page"
	"github.com/chromedp/cdproto/runtime"
	"github.com/chromedp/chromedp"
	"github.com/google/uuid"
	"github.com/orca/go-orca/internal/paths"
)

// Tab is one browser tab within a project's Chrome instance.
type Tab struct {
	ID        string
	URL       string
	ctx       context.Context
	cancel    context.CancelFunc
	createdAt time.Time

	mu            sync.Mutex
	onFrame       func(string) // base64 JPEG, nil if not screencasting
	listenerAdded bool
	snapshotRefs  map[string]cdp.BackendNodeID // ref (@eN) → backend DOM node ID
}

// Instance is one Chrome process scoped to a project, holding multiple tabs.
type Instance struct {
	Project    string
	allocCtx   context.Context
	browserCtx context.Context // first context, keeps browser alive
	cancel     context.CancelFunc
	tabs       sync.Map // map[string]*Tab
	createdAt  time.Time

	mu         sync.Mutex
	currentTab string
}

// Manager manages Chrome instances per project, each with multiple tabs.
type Manager struct {
	instances sync.Map // map[string]*Instance (project → instance)
	dataDir   string
}

func NewManager() *Manager {
	dir := filepath.Join(paths.Home(), "browser")
	os.MkdirAll(dir, 0o755)
	return &Manager{dataDir: dir}
}

// Launch starts a Chrome instance for a project.
func (m *Manager) Launch(project string, headless bool) (*Instance, error) {
	if project == "" {
		project = "default"
	}
	if v, ok := m.instances.Load(project); ok {
		return v.(*Instance), nil
	}
	userDataDir := filepath.Join(m.dataDir, project)
	// Clean up stale SingletonLock from previous daemon session.
	// Without this, relaunching Chrome with the same user-data-dir fails.
	os.Remove(filepath.Join(userDataDir, "SingletonLock"))
	allocOpts := append(chromedp.DefaultExecAllocatorOptions[:],
		chromedp.Flag("headless", headless),
		chromedp.Flag("disable-gpu", headless),
		chromedp.UserDataDir(userDataDir),
	)
	allocCtx, cancel := chromedp.NewExecAllocator(context.Background(), allocOpts...)
	// First NewContext launches Chrome; store it so CreateTab derives tabs from it
	browserCtx, _ := chromedp.NewContext(allocCtx)
	if err := chromedp.Run(browserCtx, chromedp.Navigate("about:blank")); err != nil {
		cancel()
		return nil, fmt.Errorf("chrome launch: %w", err)
	}
	ins := &Instance{
		Project:    project,
		allocCtx:   allocCtx,
		browserCtx: browserCtx,
		cancel:     cancel,
		createdAt:  time.Now(),
	}
	m.instances.Store(project, ins)
	return ins, nil
}

// CreateTab opens a new tab in a project's Chrome and navigates to url.
func (m *Manager) CreateTab(project, url string) (string, error) {
	ins, err := m.instance(project)
	if err != nil {
		return "", err
	}
	if url == "" {
		url = "about:blank"
	}
	// Derive new tab from browserCtx (not allocCtx) — opens tab in existing Chrome
	ctx, cancel := chromedp.NewContext(ins.browserCtx)
	if err := chromedp.Run(ctx, chromedp.Navigate(url)); err != nil {
		cancel()
		return "", fmt.Errorf("tab create: %w", err)
	}
	tabID := uuid.NewString()[:8]
	ins.tabs.Store(tabID, &Tab{
		ID:        tabID,
		URL:       url,
		ctx:       ctx,
		cancel:    cancel,
		createdAt: time.Now(),
	})
	ins.mu.Lock()
	ins.currentTab = tabID
	ins.mu.Unlock()
	return tabID, nil
}

// Nav navigates a specific tab.
func (m *Manager) Nav(project, tabID, url string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	if err := chromedp.Run(tab.ctx, chromedp.Navigate(url)); err != nil {
		return err
	}
	tab.URL = url
	return nil
}

// Click clicks an element in a specific tab.
// If element starts with "@e", it's a ref from snapshot; otherwise CSS selector.
func (m *Manager) Click(project, tabID, element string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	if strings.HasPrefix(element, "@e") {
		return m.clickByRef(tab, element)
	}
	return chromedp.Run(tab.ctx, chromedp.Click(element, chromedp.ByQuery))
}

// clickByRef resolves a snapshot ref to a DOM node and clicks it via CDP.
func (m *Manager) clickByRef(tab *Tab, ref string) error {
	tab.mu.Lock()
	backendID, ok := tab.snapshotRefs[ref]
	tab.mu.Unlock()
	if !ok {
		return fmt.Errorf("element ref not found: %s (run 'snapshot' first)", ref)
	}
	return chromedp.Run(tab.ctx, chromedp.ActionFunc(func(ctx context.Context) error {
		obj, err := dom.ResolveNode().WithBackendNodeID(backendID).Do(ctx)
		if err != nil {
			return fmt.Errorf("resolve node: %w", err)
		}
		_, _, err = runtime.CallFunctionOn("function() { this.click(); }").
			WithObjectID(obj.ObjectID).
			WithUserGesture(true).
			Do(ctx)
		return err
	}))
}

// Type types text into an element in a specific tab.
func (m *Manager) Type(project, tabID, selector, text string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx,
		chromedp.WaitVisible(selector, chromedp.ByQuery),
		chromedp.SendKeys(selector, text, chromedp.ByQuery),
	)
}

// Screenshot captures a specific tab.
func (m *Manager) Screenshot(project, tabID string) ([]byte, error) {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return nil, err
	}
	var buf []byte
	if err := chromedp.Run(tab.ctx, chromedp.CaptureScreenshot(&buf)); err != nil {
		return nil, err
	}
	return buf, nil
}

// Eval evaluates JS in a specific tab.
func (m *Manager) Eval(project, tabID, expr string) (any, error) {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return nil, err
	}
	var result any
	if err := chromedp.Run(tab.ctx, chromedp.Evaluate(expr, &result)); err != nil {
		return nil, err
	}
	return result, nil
}

// TabInfo describes a tab for listing.
type TabInfo struct {
	ID        string    `json:"id"`
	URL       string    `json:"url"`
	CreatedAt time.Time `json:"createdAt"`
}

// ListTabs returns all tabs in a project's browser.
func (m *Manager) ListTabs(project string) ([]TabInfo, error) {
	ins, err := m.instance(project)
	if err != nil {
		return nil, err
	}
	var tabs []TabInfo
	ins.tabs.Range(func(key, value any) bool {
		t := value.(*Tab)
		tabs = append(tabs, TabInfo{ID: t.ID, URL: t.URL, CreatedAt: t.createdAt})
		return true
	})
	return tabs, nil
}

// CloseTab closes a specific tab.
func (m *Manager) CloseTab(project, tabID string) error {
	ins, err := m.instance(project)
	if err != nil {
		return err
	}
	v, ok := ins.tabs.Load(tabID)
	if !ok {
		return fmt.Errorf("tab not found: %s", tabID)
	}
	v.(*Tab).cancel()
	ins.tabs.Delete(tabID)
	return nil
}

// ListInfo describes an instance for listing.
type ListInfo struct {
	Project   string    `json:"project"`
	Tabs      int       `json:"tabs"`
	CreatedAt time.Time `json:"createdAt"`
}

func (m *Manager) List() []ListInfo {
	var list []ListInfo
	m.instances.Range(func(key, value any) bool {
		ins := value.(*Instance)
		count := 0
		ins.tabs.Range(func(_, _ any) bool { count++; return true })
		list = append(list, ListInfo{Project: ins.Project, Tabs: count, CreatedAt: ins.createdAt})
		return true
	})
	return list
}

// Kill terminates a project's Chrome instance.
func (m *Manager) Kill(project string) error {
	v, ok := m.instances.Load(project)
	if !ok {
		return fmt.Errorf("project not found: %s", project)
	}
	v.(*Instance).cancel()
	m.instances.Delete(project)
	return nil
}

func (m *Manager) instance(project string) (*Instance, error) {
	if project == "" {
		project = "default"
	}
	v, ok := m.instances.Load(project)
	if !ok {
		return nil, fmt.Errorf("project browser not launched: %s (run 'go-orca browser launch --project %s' first)", project, project)
	}
	return v.(*Instance), nil
}

func (m *Manager) tab(project, tabID string) (*Tab, error) {
	ins, err := m.instance(project)
	if err != nil {
		return nil, err
	}
	v, ok := ins.tabs.Load(tabID)
	if !ok {
		return nil, fmt.Errorf("tab not found: %s (run 'go-orca browser tab create --project %s --url ...' first)", tabID, project)
	}
	return v.(*Tab), nil
}

// --- Screencast: CDP Page.startScreencast → WebSocket → Canvas ---

// StartScreencast starts CDP screencast on a tab. Each JPEG frame (base64)
// is passed to onFrame. Call StopScreencast to stop streaming.
func (m *Manager) StartScreencast(project, tabID string, onFrame func(string)) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	tab.mu.Lock()
	tab.onFrame = onFrame
	if !tab.listenerAdded {
		tab.listenerAdded = true
		go func() {
			chromedp.ListenTarget(tab.ctx, func(ev interface{}) {
				if e, ok := ev.(*page.EventScreencastFrame); ok {
					tab.mu.Lock()
					cb := tab.onFrame
					tab.mu.Unlock()
					if cb != nil {
						cb(e.Data)
					}
					// Ack to receive next frame
					go chromedp.Run(tab.ctx, page.ScreencastFrameAck(e.SessionID))
				}
			})
		}()
	}
	tab.mu.Unlock()
	return chromedp.Run(tab.ctx,
		page.StartScreencast().
			WithFormat(page.ScreencastFormatJpeg).
			WithQuality(60).
			WithMaxWidth(1920).
			WithMaxHeight(1080),
	)
}

// StopScreencast stops streaming frames for a tab.
func (m *Manager) StopScreencast(project, tabID string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	tab.mu.Lock()
	tab.onFrame = nil
	tab.mu.Unlock()
	return chromedp.Run(tab.ctx, page.StopScreencast())
}

// ClickAt dispatches a mouse click at CSS pixel coordinates (x, y).
// Used by the Canvas → CDP bridge for interactive browser in GUI.
func (m *Manager) ClickAt(project, tabID string, x, y float64) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx,
		input.DispatchMouseEvent(input.MousePressed, x, y).
			WithButton(input.Left).
			WithClickCount(1),
		input.DispatchMouseEvent(input.MouseReleased, x, y).
			WithButton(input.Left).
			WithClickCount(1),
	)
}

// TypeText inserts text at the current cursor position (no element selector needed).
func (m *Manager) TypeText(project, tabID, text string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx, input.InsertText(text))
}

// PressKey dispatches a key press (for Enter, Tab, Backspace, etc.).
// keyCode is the DOM key code (e.g. 13=Enter, 9=Tab, 8=Backspace).
func (m *Manager) PressKey(project, tabID string, keyCode int) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx,
		input.DispatchKeyEvent(input.KeyRawDown).
			WithWindowsVirtualKeyCode(int64(keyCode)),
		input.DispatchKeyEvent(input.KeyUp).
			WithWindowsVirtualKeyCode(int64(keyCode)),
	)
}

// AXNode is a flattened accessibility node for the snapshot command.
type AXNode struct {
	Ref      string    `json:"ref"`
	Role     string    `json:"role"`
	Name     string    `json:"name"`
	Value    string    `json:"value,omitempty"`
	Children []*AXNode `json:"children,omitempty"`
}

// Snapshot returns the accessibility tree with element refs (e.g. @e1, @e2).
func (m *Manager) Snapshot(project, tabID string) ([]*AXNode, error) {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return nil, err
	}
	var nodes []*accessibility.Node
	if err := chromedp.Run(tab.ctx,
		accessibility.Enable(),
		chromedp.ActionFunc(func(ctx context.Context) error {
			result, err := accessibility.GetFullAXTree().Do(ctx)
			if err != nil {
				return err
			}
			nodes = result
			return nil
		}),
	); err != nil {
		return nil, err
	}
	// Build ref map: backendDOMNodeID → @eN
	refMap := map[cdp.BackendNodeID]string{}
	refToBackend := map[string]cdp.BackendNodeID{}
	refIdx := 0
	nextRef := func() string {
		refIdx++
		return fmt.Sprintf("@e%d", refIdx)
	}
	// Build node map: Accessibility.NodeID → *accessibility.Node
	nodeMap := map[accessibility.NodeID]*accessibility.Node{}
	for _, n := range nodes {
		nodeMap[n.NodeID] = n
		if n.BackendDOMNodeID != 0 {
			ref := nextRef()
			refMap[n.BackendDOMNodeID] = ref
			refToBackend[ref] = n.BackendDOMNodeID
		}
	}
	// Convert to AXNode tree (flat list of roots)
	index := map[accessibility.NodeID]*AXNode{}
	var roots []*AXNode
	for _, n := range nodes {
		if n.Ignored {
			continue
		}
		role := ""
		if n.Role != nil {
			json.Unmarshal(n.Role.Value, &role)
		}
		name := ""
		if n.Name != nil {
			json.Unmarshal(n.Name.Value, &name)
		}
		val := ""
		if n.Value != nil {
			json.Unmarshal(n.Value.Value, &val)
		}
		ref := ""
		if n.BackendDOMNodeID != 0 {
			ref = refMap[n.BackendDOMNodeID]
		}
		ax := &AXNode{
			Ref:   ref,
			Role:  role,
			Name:  name,
			Value: val,
		}
		index[n.NodeID] = ax
		if n.ParentID == "" || nodeMap[n.ParentID] == nil || nodeMap[n.ParentID].Ignored {
			roots = append(roots, ax)
		} else {
			parent := index[n.ParentID]
			parent.Children = append(parent.Children, ax)
		}
	}
	tab.mu.Lock()
	tab.snapshotRefs = refToBackend
	tab.mu.Unlock()
	return roots, nil
}

// resolveRef resolves a snapshot ref (@eN) to a remote object for CDP calls.
func (m *Manager) resolveRef(tab *Tab, ref string) (*runtime.RemoteObject, error) {
	tab.mu.Lock()
	backendID, ok := tab.snapshotRefs[ref]
	tab.mu.Unlock()
	if !ok {
		return nil, fmt.Errorf("element ref not found: %s (run 'snapshot' first)", ref)
	}
	var obj *runtime.RemoteObject
	err := chromedp.Run(tab.ctx, chromedp.ActionFunc(func(ctx context.Context) error {
		o, err := dom.ResolveNode().WithBackendNodeID(backendID).Do(ctx)
		obj = o
		return err
	}))
	return obj, err
}

// Fill clears an element and enters text into it.
func (m *Manager) Fill(project, tabID, element, value string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	if strings.HasPrefix(element, "@e") {
		obj, err := m.resolveRef(tab, element)
		if err != nil {
			return err
		}
		valJSON, _ := json.Marshal(value)
		fn := fmt.Sprintf(`function() { this.focus(); this.value = %s; this.dispatchEvent(new Event('input', {bubbles:true})); this.dispatchEvent(new Event('change', {bubbles:true})); }`, string(valJSON))
		return chromedp.Run(tab.ctx, chromedp.ActionFunc(func(ctx context.Context) error {
			_, _, err := runtime.CallFunctionOn(fn).WithObjectID(obj.ObjectID).WithUserGesture(true).Do(ctx)
			return err
		}))
	}
	return chromedp.Run(tab.ctx,
		chromedp.WaitVisible(element, chromedp.ByQuery),
		chromedp.Click(element, chromedp.ByQuery),
		chromedp.SendKeys(element, value, chromedp.ByQuery),
	)
}

// Select chooses an option in a <select> element.
func (m *Manager) Select(project, tabID, element, value string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	if !strings.HasPrefix(element, "@e") {
		return fmt.Errorf("select requires an @eN element ref, got: %s", element)
	}
	obj, err := m.resolveRef(tab, element)
	if err != nil {
		return err
	}
	valJSON, _ := json.Marshal(value)
	fn := fmt.Sprintf(`function() { this.value = %s; this.dispatchEvent(new Event('change', {bubbles:true})); }`, string(valJSON))
	return chromedp.Run(tab.ctx, chromedp.ActionFunc(func(ctx context.Context) error {
		_, _, err := runtime.CallFunctionOn(fn).WithObjectID(obj.ObjectID).Do(ctx)
		return err
	}))
}

// Hover dispatches mouseover/mouseenter on an element.
func (m *Manager) Hover(project, tabID, element string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	if !strings.HasPrefix(element, "@e") {
		selJSON, _ := json.Marshal(element)
		expr := fmt.Sprintf(`(function() { var el = document.querySelector(%s); if (el) { el.dispatchEvent(new MouseEvent('mouseover', {bubbles:true})); el.dispatchEvent(new MouseEvent('mouseenter', {bubbles:true})); } })()`, string(selJSON))
		return chromedp.Run(tab.ctx, chromedp.Evaluate(expr, nil))
	}
	obj, err := m.resolveRef(tab, element)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx, chromedp.ActionFunc(func(ctx context.Context) error {
		_, _, err := runtime.CallFunctionOn(`function() { this.dispatchEvent(new MouseEvent('mouseover', {bubbles:true})); this.dispatchEvent(new MouseEvent('mouseenter', {bubbles:true})); }`).WithObjectID(obj.ObjectID).Do(ctx)
		return err
	}))
}

// KeyPress dispatches a key press by DOM key name (e.g. "Enter", "Tab", "Escape").
func (m *Manager) KeyPress(project, tabID, key string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx,
		input.DispatchKeyEvent(input.KeyRawDown).WithKey(key),
		input.DispatchKeyEvent(input.KeyUp).WithKey(key),
	)
}

// Scroll scrolls the page in a direction by a number of pixels.
func (m *Manager) Scroll(project, tabID, direction string, amount int) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	if amount <= 0 {
		amount = 600
	}
	delta := amount
	if direction == "up" {
		delta = -amount
	}
	return chromedp.Run(tab.ctx, chromedp.Evaluate(fmt.Sprintf("window.scrollBy(0, %d)", delta), nil))
}

// Back navigates to the previous page in history.
func (m *Manager) Back(project, tabID string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx, chromedp.Evaluate("history.back()", nil))
}

// Forward navigates to the next page in history.
func (m *Manager) Forward(project, tabID string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx, chromedp.Evaluate("history.forward()", nil))
}

// Reload reloads the current page.
func (m *Manager) Reload(project, tabID string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx, chromedp.Reload())
}

// Wait blocks until the page is idle (readyState=complete) or timeout.
func (m *Manager) Wait(project, tabID string, timeoutMs int) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	if timeoutMs <= 0 {
		timeoutMs = 30000
	}
	ctx, cancel := context.WithTimeout(tab.ctx, time.Duration(timeoutMs)*time.Millisecond)
	defer cancel()
	return chromedp.Run(ctx, chromedp.ActionFunc(func(ctx context.Context) error {
		for {
			var ready string
			if err := chromedp.Evaluate(`document.readyState`, &ready).Do(ctx); err != nil {
				return err
			}
			if ready == "complete" {
				return nil
			}
			select {
			case <-ctx.Done():
				return ctx.Err()
			case <-time.After(100 * time.Millisecond):
			}
		}
	}))
}

// ShowTab returns metadata for a single tab.
func (m *Manager) ShowTab(project, tabID string) (*TabInfo, error) {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return nil, err
	}
	return &TabInfo{ID: tab.ID, URL: tab.URL, CreatedAt: tab.createdAt}, nil
}

// CurrentTab returns the active tab ID for a project.
func (m *Manager) CurrentTab(project string) (string, error) {
	ins, err := m.instance(project)
	if err != nil {
		return "", err
	}
	ins.mu.Lock()
	defer ins.mu.Unlock()
	if ins.currentTab == "" {
		return "", fmt.Errorf("no current tab for project: %s", project)
	}
	return ins.currentTab, nil
}

// SwitchTab sets the active tab by page ID or index.
func (m *Manager) SwitchTab(project, page string, index int) error {
	ins, err := m.instance(project)
	if err != nil {
		return err
	}
	tabID := page
	if page == "" {
		tabs, err := m.ListTabs(project)
		if err != nil {
			return err
		}
		if index < 0 || index >= len(tabs) {
			return fmt.Errorf("tab index out of range: %d (have %d tabs)", index, len(tabs))
		}
		tabID = tabs[index].ID
	}
	if _, ok := ins.tabs.Load(tabID); !ok {
		return fmt.Errorf("tab not found: %s", tabID)
	}
	ins.mu.Lock()
	ins.currentTab = tabID
	ins.mu.Unlock()
	return nil
}
