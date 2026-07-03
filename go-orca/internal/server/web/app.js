// go-orca Web UI — multi-tab terminal + multi-tab browser in one GUI
// Each tab can be individually toggled to read-only (view, no interact).

// === State ===
const ws = new WebSocket(`ws://${location.host}/ws`);
const terms = {};        // sessionId → {term, fit, project, readOnly}
const browserTabs = {};  // tabId → {project, url, readOnly, screencasting}
const openTabs = [];     // [{type:'terminal'|'browser', id, project, label}]
let activeTab = null;    // {type, id, project}
const expandedProjects = new Set();
const projectData = {};  // name → {cwd, headless}

// === WebSocket ===
ws.onopen = () => { loadProjects(); };
ws.onclose = () => setTimeout(() => location.reload(), 1000);
ws.onmessage = (ev) => {
  const msg = JSON.parse(ev.data);
  if (msg.type === 'pty' && terms[msg.session]) {
    terms[msg.session].term.write(UA(msg.data));
  } else if (msg.type === 'screencast' && activeTab?.type === 'browser' && activeTab.id === msg.tab) {
    drawFrame(msg.data);
  }
};

// base64 → Uint8Array for xterm binary-safe write
function UA(b64) {
  const raw = atob(b64), a = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i++) a[i] = raw.charCodeAt(i);
  return a;
}

function sendWS(action, extra) {
  if (ws.readyState === 1) ws.send(JSON.stringify({action, ...extra}));
}

// === RPC ===
async function rpc(method, params) {
  const r = await fetch('/rpc', {method:'POST', headers:{'Content-Type':'application/json'}, body:JSON.stringify({method, params})});
  return r.json();
}

// === Projects (CRUD) ===
async function loadProjects() {
  const r = await rpc('project.list', {});
  const list = r.result || [];
  list.forEach(p => projectData[p.name] = p);
  renderSidebar();
  // Auto-expand first project
  if (list.length > 0 && expandedProjects.size === 0) {
    expandedProjects.add(list[0].name);
    renderSidebar();
  }
}

function renderSidebar() {
  const el = document.getElementById('project-list');
  el.innerHTML = '';
  const names = Object.keys(projectData).sort();
  for (const name of names) {
    const p = projectData[name];
    const expanded = expandedProjects.has(name);
    const div = document.createElement('div');
    div.className = 'project-item';
    div.innerHTML = `
      <div class="project-header ${expanded ? 'expanded' : ''}" onclick="toggleProject('${name}')">
        <span>${expanded ? '▼' : '▶'}</span>
        <span class="name">${esc(name)}</span>
        <span class="actions">
          <button onclick="event.stopPropagation();showEditProject('${name}')" title="Edit">✎</button>
          <button onclick="event.stopPropagation();deleteProject('${name}')" title="Delete">🗑</button>
        </span>
      </div>
      <div class="project-children" id="children-${name}" style="${expanded ? '' : 'display:none'}"></div>
    `;
    el.appendChild(div);
    if (expanded) loadProjectChildren(name);
  }
}

async function toggleProject(name) {
  if (expandedProjects.has(name)) expandedProjects.delete(name);
  else expandedProjects.add(name);
  renderSidebar();
}

async function loadProjectChildren(name) {
  const el = document.getElementById(`children-${name}`);
  if (!el) return;
  el.innerHTML = '';
  // Terminals
  const tr = await rpc('terminal.list', {});
  (tr.result || []).filter(t => t.project === name).forEach(t => {
    el.appendChild(childItem('terminal', t.id, name, t.id));
  });
  // Browser tabs
  const br = await rpc('browser.tab.list', {project: name});
  if (!br.error && br.result) {
    br.result.forEach(t => {
      el.appendChild(childItem('browser', t.id, name, truncate(t.url || 'blank', 20)));
    });
  }
  // Action buttons
  const acts = document.createElement('div');
  acts.style.cssText = 'padding:4px 8px;display:flex;gap:6px;';
  acts.innerHTML = `
    <button class="child-add" onclick="createTerminal('${name}')" style="background:none;border:1px solid var(--border);color:var(--dim);border-radius:4px;padding:2px 6px;cursor:pointer;font-size:11px;">+ Terminal</button>
    <button class="child-add" onclick="createBrowserTab('${name}')" style="background:none;border:1px solid var(--border);color:var(--dim);border-radius:4px;padding:2px 6px;cursor:pointer;font-size:11px;">+ Browser</button>
  `;
  el.appendChild(acts);
}

function childItem(type, id, project, label) {
  const div = document.createElement('div');
  div.className = 'child-item';
  const isActive = activeTab?.type === type && activeTab?.id === id;
  if (isActive) div.classList.add('active');
  div.innerHTML = `
    <span class="icon">${type === 'terminal' ? '▶' : '🌐'}</span>
    <span class="label">${esc(label)}</span>
    <span class="actions"><button onclick="event.stopPropagation();closeTab('${type}','${id}','${project}')">✕</button></span>
  `;
  div.onclick = () => type === 'terminal' ? switchToTerminal(id) : switchToBrowser(project, id);
  return div;
}

function showCreateProject() {
  showModal(`
    <h2>New Project</h2>
    <div class="field"><label>Name</label><input type="text" id="p-name" placeholder="my-project" autofocus></div>
    <div class="field"><label>Working Directory</label><input type="text" id="p-cwd" placeholder="/path/to/project"></div>
    <div class="field"><label><input type="checkbox" id="p-headless"> Browser headless mode</label></div>
    <div class="actions">
      <button class="btn-cancel" onclick="closeModal()">Cancel</button>
      <button class="btn-primary" onclick="doCreateProject()">Create</button>
    </div>
  `);
}

async function doCreateProject() {
  const name = val('p-name'), cwd = val('p-cwd'), headless = document.getElementById('p-headless').checked;
  if (!name) return;
  await rpc('project.create', {name, cwd, headless});
  closeModal();
  projectData[name] = {name, cwd, headless};
  expandedProjects.add(name);
  loadProjects();
}

function showEditProject(name) {
  const p = projectData[name];
  showModal(`
    <h2>Edit Project</h2>
    <div class="field"><label>Name</label><input type="text" value="${esc(p.name)}" disabled></div>
    <div class="field"><label>Working Directory</label><input type="text" id="p-cwd" value="${esc(p.cwd || '')}"></div>
    <div class="field"><label><input type="checkbox" id="p-headless" ${p.headless ? 'checked' : ''}> Browser headless mode</label></div>
    <div class="actions">
      <button class="btn-cancel" onclick="closeModal()">Cancel</button>
      <button class="btn-primary" onclick="doEditProject('${name}')">Save</button>
    </div>
  `);
}

async function doEditProject(name) {
  const cwd = val('p-cwd'), headless = document.getElementById('p-headless').checked;
  await rpc('project.update', {name, cwd, headless});
  closeModal();
  projectData[name].cwd = cwd;
  projectData[name].headless = headless;
  renderSidebar();
}

async function deleteProject(name) {
  if (!confirm(`Delete project "${name}"?`)) return;
  await rpc('project.delete', {name});
  delete projectData[name];
  expandedProjects.delete(name);
  renderSidebar();
}

// === Terminals ===
async function createTerminal(project) {
  const cwd = projectData[project]?.cwd || '';
  const r = await rpc('terminal.create', {project, cwd});
  if (r.result?.session) {
    const sid = r.result.session;
    sendWS('subscribe', {session: sid});
    terms[sid] = {term: null, fit: null, project, readOnly: false};
    // Create xterm.js lazily on first switch
    addOpenTab('terminal', sid, project, sid);
    switchToTerminal(sid);
  }
}

function ensureTerm(sessionId) {
  if (terms[sessionId]?.term) return;
  // ponytail: lazily init project/readOnly, these get set properly by createTerminal
  if (!terms[sessionId]) terms[sessionId] = {project: activeTab?.project || 'default', readOnly: false};
  // Subscribe to WebSocket so this Web UI receives live PTY output
  sendWS('subscribe', {session: sessionId});
  const term = new Terminal({fontSize:13, fontFamily:'Menlo,monospace', cursorBlink:true});
  const fit = new FitAddon.FitAddon();
  term.loadAddon(fit);
  terms[sessionId].term = term;
  terms[sessionId].fit = fit;
  // Input → WebSocket (skip if read-only)
  term.onData(data => {
    if (!terms[sessionId].readOnly) sendWS('input', {session: sessionId, data: btoa(data)});
  });
  term.onResize(({rows, cols}) => {
    sendWS('resize', {session: sessionId, rows, cols});
  });
}

function switchToTerminal(sessionId) {
  // Stop browser screencast if switching from browser
  if (activeTab?.type === 'browser') {
    sendWS('screencast.stop', {project: activeTab.project, tab: activeTab.id});
    browserTabs[activeTab.id].screencasting = false;
  }
  ensureTerm(sessionId);
  activeTab = {type: 'terminal', id: sessionId, project: terms[sessionId].project};
  // Show terminal, hide browser
  document.getElementById('terminal-area').style.display = '';
  document.getElementById('browser-area').style.display = 'none';
  const area = document.getElementById('terminal-area');
  area.innerHTML = '';
  terms[sessionId].term.open(area);
  setTimeout(() => { terms[sessionId].fit.fit(); terms[sessionId].term.focus(); }, 50);
  renderTabBar();
  // Update sidebar active
  refreshSidebarActive();
}

function isReadOnly(sessionId) { return terms[sessionId]?.readOnly || false; }

function toggleTerminalReadOnly(sessionId) {
  terms[sessionId].readOnly = !terms[sessionId].readOnly;
  terms[sessionId].term.options.disableStdin = terms[sessionId].readOnly;
  renderTabBar();
}

// === Browser ===
async function createBrowserTab(project) {
  const headless = projectData[project]?.headless || false;
  await rpc('browser.launch', {project, headless});
  const r = await rpc('browser.tab.create', {project, url: 'about:blank'});
  if (r.result?.tab) {
    const tabId = r.result.tab;
    browserTabs[tabId] = {project, url: 'about:blank', readOnly: false, screencasting: false};
    addOpenTab('browser', tabId, project, '🌐 New Tab');
    switchToBrowser(project, tabId);
  }
}

async function switchToBrowser(project, tabId) {
  // Stop previous screencast
  if (activeTab?.type === 'browser' && activeTab.id !== tabId) {
    sendWS('screencast.stop', {project: activeTab.project, tab: activeTab.id});
    if (browserTabs[activeTab.id]) browserTabs[activeTab.id].screencasting = false;
  }
  activeTab = {type: 'browser', id: tabId, project};
  // Show browser, hide terminal
  document.getElementById('terminal-area').style.display = 'none';
  document.getElementById('browser-area').style.display = 'flex';
  // Start screencast
  if (!browserTabs[tabId].screencasting) {
    sendWS('screencast.start', {project, tab: tabId});
    browserTabs[tabId].screencasting = true;
  }
  // Focus canvas for keyboard
  const canvas = document.getElementById('browser-canvas');
  canvas.setAttribute('tabindex', '0');
  canvas.focus();
  renderTabBar();
  refreshSidebarActive();
}

function toggleBrowserReadOnly(tabId) {
  browserTabs[tabId].readOnly = !browserTabs[tabId].readOnly;
  renderTabBar();
}

async function navigateBrowser() {
  if (activeTab?.type !== 'browser') return;
  const url = document.getElementById('url-input').value;
  if (!url) return;
  await rpc('browser.nav', {project: activeTab.project, tab: activeTab.id, url});
  browserTabs[activeTab.id].url = url;
  updateTabLabel('browser', activeTab.id, '🌐 ' + truncate(url, 30));
  renderTabBar();
}

async function newBrowserTab() {
  if (activeTab?.type === 'browser') {
    await createBrowserTab(activeTab.project);
  }
}

// === Tab Bar ===
function addOpenTab(type, id, project, label) {
  // Don't duplicate
  if (openTabs.find(t => t.type === type && t.id === id)) return;
  openTabs.push({type, id, project, label});
}

function updateTabLabel(type, id, label) {
  const t = openTabs.find(t => t.type === type && t.id === id);
  if (t) t.label = label;
}

function renderTabBar() {
  const el = document.getElementById('tab-bar');
  el.innerHTML = '';
  for (const t of openTabs) {
    const isActive = activeTab?.type === t.type && activeTab?.id === t.id;
    const readOnly = t.type === 'terminal'
      ? (terms[t.id]?.readOnly || false)
      : (browserTabs[t.id]?.readOnly || false);
    const tab = document.createElement('div');
    tab.className = 'tab' + (isActive ? ' active' : '');
    tab.innerHTML = `
      <span>${esc(t.label)}</span>
      <span class="lock" onclick="event.stopPropagation();toggleReadOnly('${t.type}','${t.id}')" title="${readOnly ? 'Read-only (click to enable interaction)' : 'Interactive (click to lock)'}">${readOnly ? '🔒' : '🔓'}</span>
      <span class="close" onclick="event.stopPropagation();closeTab('${t.type}','${t.id}','${t.project}')">×</span>
    `;
    tab.onclick = () => t.type === 'terminal' ? switchToTerminal(t.id) : switchToBrowser(t.project, t.id);
    el.appendChild(tab);
  }
}

function toggleReadOnly(type, id) {
  if (type === 'terminal') toggleTerminalReadOnly(id);
  else toggleBrowserReadOnly(id);
}

async function closeTab(type, id, project) {
  if (type === 'terminal') {
    sendWS('unsubscribe', {session: id});
    await rpc('terminal.kill', {session: id});
    delete terms[id];
  } else {
    sendWS('screencast.stop', {project, tab: id});
    await rpc('browser.tab.close', {project, tab: id});
    delete browserTabs[id];
  }
  // Remove from openTabs
  const idx = openTabs.findIndex(t => t.type === type && t.id === id);
  if (idx >= 0) openTabs.splice(idx, 1);
  // Switch to next tab
  if (activeTab?.id === id) {
    if (openTabs.length > 0) {
      const next = openTabs[Math.min(idx, openTabs.length - 1)];
      if (next.type === 'terminal') switchToTerminal(next.id);
      else switchToBrowser(next.project, next.id);
    } else {
      activeTab = null;
      document.getElementById('terminal-area').style.display = 'none';
      document.getElementById('browser-area').style.display = 'none';
    }
  }
  renderTabBar();
  loadProjectChildren(project);
}

// === Canvas: screencast rendering + interaction ===
function drawFrame(b64) {
  const canvas = document.getElementById('browser-canvas');
  const ctx = canvas.getContext('2d');
  const img = new Image();
  img.onload = () => {
    canvas.width = img.width;
    canvas.height = img.height;
    ctx.drawImage(img, 0, 0);
  };
  img.src = 'data:image/jpeg;base64,' + b64;
}

// Canvas click → CDP mouse event (skip if read-only)
document.addEventListener('DOMContentLoaded', () => {
  const canvas = document.getElementById('browser-canvas');
  canvas.addEventListener('click', (e) => {
    if (activeTab?.type !== 'browser') return;
    if (browserTabs[activeTab.id]?.readOnly) return;
    const rect = canvas.getBoundingClientRect();
    const scaleX = canvas.width / rect.width;
    const scaleY = canvas.height / rect.height;
    const x = (e.clientX - rect.left) * scaleX;
    const y = (e.clientY - rect.top) * scaleY;
    sendWS('screencast.click', {project: activeTab.project, tab: activeTab.id, x, y});
  });
  // Keyboard → CDP (skip if read-only)
  canvas.addEventListener('keydown', (e) => {
    if (activeTab?.type !== 'browser') return;
    if (browserTabs[activeTab.id]?.readOnly) return;
    e.preventDefault();
    const keyCodes = {'Enter':13,'Tab':9,'Backspace':8,'Escape':27,'ArrowLeft':37,'ArrowUp':38,'ArrowRight':39,'ArrowDown':40,'Delete':46};
    if (keyCodes[e.key]) {
      sendWS('screencast.key', {project: activeTab.project, tab: activeTab.id, keyCode: keyCodes[e.key]});
    } else if (e.key.length === 1) {
      sendWS('screencast.type', {project: activeTab.project, tab: activeTab.id, text: e.key});
    }
  });
});

// === Config Modal ===
function openConfig() {
  showModal(`
    <h2>Settings</h2>
    <div class="info-row"><span class="label">Data Directory</span><span>$GO_ORCA_HOME</span></div>
    <div class="info-row"><span class="label">Daemon Port</span><span>7777</span></div>
    <div class="info-row"><span class="label">Projects</span><span>${Object.keys(projectData).length}</span></div>
    <div class="actions">
      <button class="btn-primary" onclick="closeModal()">Close</button>
    </div>
  `);
}

// === Helpers ===
function showModal(html) {
  document.getElementById('modal-content').innerHTML = html;
  document.getElementById('modal-overlay').classList.add('show');
}
function closeModal() {
  document.getElementById('modal-overlay').classList.remove('show');
}
function val(id) { return document.getElementById(id)?.value || ''; }
function esc(s) { return String(s).replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/>/g,'&gt;').replace(/"/g,'&quot;'); }
function truncate(s, n) { return s.length > n ? s.slice(0, n) + '…' : s; }
function refreshSidebarActive() {
  document.querySelectorAll('.child-item').forEach(el => el.classList.remove('active'));
  // Re-render children for active project
  if (activeTab?.project) loadProjectChildren(activeTab.project);
}

// Enter key in URL bar handled in HTML. Also handle Ctrl+L to focus URL bar.
document.addEventListener('keydown', (e) => {
  if (e.ctrlKey && e.key === 'l' && activeTab?.type === 'browser') {
    e.preventDefault();
    document.getElementById('url-input').focus();
  }
});
