package browser

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"sync"
	"time"

	"github.com/chromedp/cdproto/input"
	"github.com/chromedp/cdproto/page"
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

	mu                sync.Mutex
	onFrame           func(string) // base64 JPEG, nil if not screencasting
	listenerAdded     bool
}

// Instance is one Chrome process scoped to a project, holding multiple tabs.
type Instance struct {
	Project    string
	allocCtx   context.Context
	browserCtx context.Context // first context, keeps browser alive
	cancel     context.CancelFunc
	tabs       sync.Map // map[string]*Tab
	createdAt  time.Time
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
func (m *Manager) Click(project, tabID, selector string) error {
	tab, err := m.tab(project, tabID)
	if err != nil {
		return err
	}
	return chromedp.Run(tab.ctx, chromedp.Click(selector, chromedp.ByQuery))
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
