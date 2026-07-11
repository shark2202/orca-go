//! wxdragon GUI — terminal workbench with menu bar, multi-tab, project tree, context menus.

use std::sync::{Arc, Mutex, mpsc};
use std::io::Read;
use std::time::Duration;
use terminal::pty::PtySize;
use terminal::session::TerminalSession;
use terminal::grid::{Color as TermColor, Grid};
use wxdragon::prelude::*;
use wxdragon::menus::{Menu, MenuBar};
use wxdragon::id::{ID_EXIT, ID_ABOUT, ID_OK};

struct TermTab { session: Arc<Mutex<TerminalSession>>, panel: Panel, rx: mpsc::Receiver<Vec<u8>> }
type SharedData = Arc<Mutex<AppState>>;
struct AppState { tabs: Vec<TermTab>, notebook: Notebook, tree: TreeCtrl, frame: Frame }

// Custom menu IDs
const ID_NEW_PROJECT: i32 = 10100;
const ID_DELETE_PROJECT: i32 = 10101;
const ID_REFRESH_TREE: i32 = 10102;
const ID_NEW_TERMINAL: i32 = 10103;
const ID_CLOSE_TAB: i32 = 10104;

pub fn run_gui(rows: u16, cols: u16, _s: Option<String>, _c: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let pty_size = PtySize { rows, cols, pixel_width: 0, pixel_height: 0 };

    // Auto-dismiss wxWidgets debug warning dialog
    std::thread::spawn(move || {
        for _ in 0..60 {
            #[cfg(windows)] unsafe {
                use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_KEYDOWN, WM_KEYUP};
                let w: Vec<u16> = "wxWidgets Warning\0".encode_utf16().collect();
                if let Ok(h) = FindWindowW(windows::core::PCWSTR(std::ptr::null()), windows::core::PCWSTR(w.as_ptr())) {
                    if h.0 as isize != 0 {
                        let _ = PostMessageW(h, WM_KEYDOWN, windows::Win32::Foundation::WPARAM(0x0D), windows::Win32::Foundation::LPARAM(0));
                        let _ = PostMessageW(h, WM_KEYUP, windows::Win32::Foundation::WPARAM(0x0D), windows::Win32::Foundation::LPARAM(0));
                        break;
                    }
                }
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    });

    wxdragon::main(move |app| {
        let frame = Frame::builder().with_title("go-orca").with_size(Size::new(1280, 800)).build();
        app.set_top_window(&frame);
        let main_panel = Panel::builder(&frame).build();

        // ── Horizontal: tree | notebook ──
        let h_sizer = BoxSizer::builder(Orientation::Horizontal).build();
        let tree = TreeCtrl::builder(&main_panel).build();
        populate_tree(&tree);
        h_sizer.add(&tree, 0, SizerFlag::Expand | SizerFlag::All, 2);
        let notebook = Notebook::builder(&main_panel).build();
        h_sizer.add(&notebook, 1, SizerFlag::Expand | SizerFlag::All, 0);
        main_panel.set_sizer(h_sizer, false);

        // ── Menu bar ──
        let file_menu = Menu::builder()
            .with_title("File")
            .append_item(ID_NEW_PROJECT, "New Project...\tCtrl+N", "Create a new project")
            .append_separator()
            .append_item(ID_EXIT, "Exit\tAlt+F4", "Exit go-orca")
            .build();

        let edit_menu = Menu::builder()
            .with_title("Edit")
            .append_item(ID_DELETE_PROJECT, "Delete Project...\tDel", "Delete the selected project")
            .append_item(ID_REFRESH_TREE, "Refresh Tree\tF5", "Refresh the project tree")
            .build();

        let term_menu = Menu::builder()
            .with_title("Terminal")
            .append_item(ID_NEW_TERMINAL, "New Tab\tCtrl+T", "Open a new terminal tab")
            .append_item(ID_CLOSE_TAB, "Close Tab\tCtrl+W", "Close the active tab")
            .build();

        let help_menu = Menu::builder()
            .with_title("Help")
            .append_item(ID_ABOUT, "About go-orca", "About this application")
            .build();

        let menubar = MenuBar::builder()
            .append(file_menu, "File")
            .append(edit_menu, "Edit")
            .append(term_menu, "Terminal")
            .append(help_menu, "Help")
            .build();

        let data: SharedData = Arc::new(Mutex::new(AppState { tabs: Vec::new(), notebook, tree, frame: frame.clone() }));

        // Bind menu events
        {
            let d = data.clone();
            menubar.on_menu_selected(move |evt: wxdragon::event::MenuEventData| {
                let id = evt.get_id();
                match id {
                    ID_EXIT => { d.lock().unwrap().frame.close(true); }
                    ID_ABOUT => {
                        let dd = d.lock().unwrap();
                        let msg = MessageDialog::builder(&dd.frame, "go-orca v0.1.0\n\nTerminal + Browser + GUI workbench", "About go-orca").build();
                        msg.show_modal();
                    }
                    ID_NEW_TERMINAL => {
                        let n = d.lock().unwrap().tabs.len();
                        add_terminal_tab(&d, pty_size, &format!("term-{}", n));
                    }
                    ID_NEW_PROJECT => {
                        let dd = d.lock().unwrap();
                        let dlg = TextEntryDialog::builder(&dd.frame, "Project name:", "New Project").build();
                        if dlg.show_modal() == ID_OK {
                            if let Some(name) = dlg.get_value() {
                                if !name.is_empty() {
                                    if let Ok(home) = paths::OrcaHome::resolve() {
                                        let mut pm = project::ProjectManager::new(home.projects_file());
                                        let _ = pm.load();
                                        let _ = pm.create(name, ".".into(), false);
                                    }
                                    repopulate_tree(&dd.tree);
                                }
                            }
                        }
                    }
                    ID_CLOSE_TAB => {
                        let mut dd = d.lock().unwrap();
                        if dd.tabs.len() > 1 {
                            let sel = dd.notebook.selection();
                            if sel >= 0 && (sel as usize) < dd.tabs.len() {
                                dd.notebook.remove_page(sel as usize);
                                dd.tabs.remove(sel as usize);
                            }
                        }
                    }
                    ID_DELETE_PROJECT => {
                        let dd = d.lock().unwrap();
                        if let Some(sel) = dd.tree.get_selection() {
                            if let Some(name) = dd.tree.get_item_text(&sel) {
                                if let Ok(home) = paths::OrcaHome::resolve() {
                                    let mut pm = project::ProjectManager::new(home.projects_file());
                                    let _ = pm.load();
                                    let _ = pm.delete(&name);
                                }
                                repopulate_tree(&dd.tree);
                            }
                        }
                    }
                    ID_REFRESH_TREE => { repopulate_tree(&d.lock().unwrap().tree); }
                    _ => {}
                }
            });
        }
        frame.set_menu_bar(menubar);

        // Create first tab
        add_terminal_tab(&data, pty_size, "terminal");

        frame.show(true);
    })
    .map_err(|e| Box::new(std::io::Error::new(std::io::ErrorKind::Other, e.to_string())) as Box<dyn std::error::Error>)?;
    Ok(())
}

// ─── Terminal tab management ───

fn add_terminal_tab(data: &SharedData, pty_size: PtySize, title: &str) {
    let mut session = TerminalSession::new(pty_size).unwrap();
    let reader = session.take_reader().unwrap();
    let session = Arc::new(Mutex::new(session));
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut r = reader; let mut b = [0u8; 4096];
        loop { match r.read(&mut b) {
            Ok(0) => { break; }
            Ok(n) => { if tx.send(b[..n].to_vec()).is_err() { break; } }
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => { std::thread::sleep(Duration::from_millis(5)); }
            Err(_) => { break; }
        }}
    });

    let mut d = data.lock().unwrap();
    let notebook = d.notebook;
    let frame = d.frame;
    let panel = Panel::builder(&notebook).build();
    panel.set_background_color(Colour::rgb(30, 30, 30));
    notebook.add_page(&panel, title, true, None);
    let idx = d.tabs.len();
    d.tabs.push(TermTab { session, panel, rx });
    drop(d);

    // Paint / Key / Char / Timer handlers
    let p_data = data.clone();
    panel.on_paint(move |_| {
        let d = p_data.lock().unwrap();
        if let Some(tab) = d.tabs.get(idx) {
            let s = tab.session.lock().unwrap();
            let g = s.grid();
            let dc = PaintDC::new(&tab.panel);
            render_grid(&dc, g, 14);
        }
    });

    let k_data = data.clone();
    panel.on_key_down(move |wd: wxdragon::event::WindowEventData| {
        if let wxdragon::event::WindowEventData::Keyboard(kb) = wd {
            if let Some(kc) = kb.get_key_code() {
                let e = encode(kc, kb.control_down());
                if !e.is_empty() {
                    let d = k_data.lock().unwrap();
                    if let Some(tab) = d.tabs.get(idx) { let _ = tab.session.lock().unwrap().write_str(&e); }
                }
            }
        }
    });

    let c_data = data.clone();
    panel.on_char(move |wd: wxdragon::event::WindowEventData| {
        if let wxdragon::event::WindowEventData::Keyboard(kb) = wd {
            if let Some(u) = kb.get_unicode_key() {
                if let Some(c) = char::from_u32(u as u32) {
                    if c.is_ascii_graphic() || c == ' ' || c == '\r' || c == '\n' {
                        let d = c_data.lock().unwrap();
                        if let Some(tab) = d.tabs.get(idx) { let _ = tab.session.lock().unwrap().write_str(&c.to_string()); }
                    }
                }
            }
        }
    });

    let t_data = data.clone();
    let timer = Timer::new(&frame);
    timer.on_tick(move |_| {
        let d = t_data.lock().unwrap();
        if let Some(tab) = d.tabs.get(idx) {
            let mut s = tab.session.lock().unwrap();
            while let Ok(b) = tab.rx.try_recv() { s.process_bytes(&b); }
            tab.panel.refresh(true, None); tab.panel.update();
        }
    });
    timer.start(30, false);
}

// ─── Project tree ───

fn populate_tree(tree: &TreeCtrl) {
    let root = match tree.add_root("Projects", None, None) { Some(r) => r, None => return };
    match paths::OrcaHome::resolve() {
        Ok(home) => {
            let _ = home.init();
            let mut pm = project::ProjectManager::new(home.projects_file());
            if pm.load().is_ok() {
                for p in pm.list() {
                    let proj = tree.append_item(&root, &p.name, None, None);
                    if let Some(ref pid) = proj {
                        tree.append_item(pid, &format!("terminal ({})", &p.cwd), None, None);
                    }
                }
            }
        }
        Err(_) => { tree.append_item(&root, "(set ORCA_HOME or run orca serve first)", None, None); }
    }
    tree.expand(&root);
}

fn repopulate_tree(tree: &TreeCtrl) {
    tree.delete_all_items();
    populate_tree(tree);
}

// ─── Rendering ───

fn render_grid(dc: &PaintDC, grid: &Grid, fs: i32) {
    let bg = Colour::rgb(30,30,30); dc.set_background(bg);
    if let Some(f) = Font::builder().with_family(FontFamily::Modern).with_point_size(fs).build() { dc.set_font(&f); }
    let cw = dc.get_char_width(); let ch = dc.get_char_height()+2;
    let (rows, cols) = grid.size();
    dc.set_pen(bg,1,PenStyle::Transparent); dc.set_brush(bg,BrushStyle::Solid);
    dc.draw_rectangle(0,0,(cols as i32)*cw,(rows as i32)*ch);
    for row in 0..rows { let y=(row as i32)*ch; for col in 0..cols { let x=(col as i32)*cw;
        if let Some(cell)=grid.get(row,col) {
            let (fg,bg2)=if cell.attrs.reverse{(cell.bg,cell.fg)}else{(cell.fg,cell.bg)};
            if bg2!=TermColor::DEFAULT{dc.set_pen(Colour::rgb(bg2.r,bg2.g,bg2.b),1,PenStyle::Transparent);dc.set_brush(Colour::rgb(bg2.r,bg2.g,bg2.b),BrushStyle::Solid);dc.draw_rectangle(x,y,cw,ch);}
            let c=if cell.attrs.hidden{' '}else{cell.ch};
            if c!=' '{dc.set_text_foreground(Colour::rgb(fg.r,fg.g,fg.b));dc.set_background_mode(BackgroundMode::Transparent);dc.draw_text(&c.to_string(),x,y);}
        }
    }}
}

fn encode(kc:i32,ctrl:bool)->String{if ctrl{match kc{67=>"\x03",68=>"\x04",90=>"\x1a",65=>"\x01",85=>"\x15",87=>"\x17",c if(65..=90).contains(&c)=>{return((c-64)as u8 as char).to_string();}_=>""}.into()}else{match kc{13=>"\r",8=>"\x7f",9=>"\t",27=>"\x1b",315=>"\x1b[A",317=>"\x1b[B",316=>"\x1b[C",314=>"\x1b[D",313=>"\x1b[H",312=>"\x1b[F",366=>"\x1b[5~",367=>"\x1b[6~",127=>"\x1b[3~",_=>""}.into()}}
