//! TUI terminal — real interactive terminal using ratatui + crossterm.
//!
//! Architecture (fixed: no deadlock):
//! - Pump thread: owns PTY reader, reads bytes, sends via mpsc channel (NO lock)
//! - Main thread: crossterm event loop
//!   - Receives PTY bytes from channel → locks session briefly → process_bytes()
//!   - Keyboard input → locks session briefly → write_str()
//!   - Renders grid

use std::io::Read;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crossterm::{
    event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::Rect,
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders},
    Terminal,
};

use terminal::session::TerminalSession;
use terminal::grid::Color as TermColor;
use terminal::pty::PtySize;

/// Entry point: create session, spawn pump thread, run event loop.
pub fn run_tui(rows: u16, cols: u16, _shell: Option<String>, _cwd: Option<String>) -> Result<(), Box<dyn std::error::Error>> {
    let size = PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    };

    // Create session and extract the PTY reader (so pump thread can read without lock)
    let mut session = TerminalSession::new(size)?;
    let reader = session.take_reader()
        .ok_or("PTY has no reader — cannot start pump thread")?;

    let session = Arc::new(Mutex::new(session));

    // Channel: pump thread → main thread (PTY output bytes)
    let (pty_tx, pty_rx) = mpsc::channel::<Vec<u8>>();

    // Spawn pump thread: owns reader, reads PTY output, sends bytes via channel (NO lock)
    let _pump = std::thread::spawn(move || {
        let mut reader = reader;
        let mut buf = [0u8; 4096];
        loop {
            match reader.read(&mut buf) {
                Ok(0) => {
                    // EOF — PTY closed
                    break;
                }
                Ok(n) => {
                    if pty_tx.send(buf[..n].to_vec()).is_err() {
                        // Receiver dropped — main thread exited
                        break;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    // No data available, yield and retry
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(_) => {
                    // Read error — PTY likely dead
                    break;
                }
            }
        }
    });

    // --- Run the TUI event loop ---
    run_event_loop(&session, &pty_rx, rows, cols)
}

fn run_event_loop(
    session: &Arc<Mutex<TerminalSession>>,
    pty_rx: &mpsc::Receiver<Vec<u8>>,
    rows: u16,
    cols: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    // Setup terminal
    enable_raw_mode()?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;
    terminal.clear()?;

    let result = event_loop_inner(&mut terminal, session, pty_rx, rows, cols);

    // Restore terminal
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen
    )?;
    terminal.show_cursor()?;

    result
}

fn event_loop_inner(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    session: &Arc<Mutex<TerminalSession>>,
    pty_rx: &mpsc::Receiver<Vec<u8>>,
    rows: u16,
    cols: u16,
) -> Result<(), Box<dyn std::error::Error>> {
    loop {
        // 1. Drain PTY output from channel → process_bytes (brief lock)
        while let Ok(data) = pty_rx.try_recv() {
            let mut s = session.lock().unwrap();
            s.process_bytes(&data);
        }

        // 2. Render (brief lock to read grid)
        {
            let s = session.lock().unwrap();
            terminal.draw(|frame| {
                let grid = s.grid();
                let (grid_rows, grid_cols) = grid.size();
                let area = Rect::new(0, 0, cols, rows);

                let mut lines: Vec<Line> = Vec::with_capacity(grid_rows);
                for row in 0..grid_rows {
                    let mut spans: Vec<ratatui::text::Span> = Vec::with_capacity(grid_cols);
                    for col in 0..grid_cols {
                        let cell = grid.get(row, col);
                        let (ch, fg, bg, style) = if let Some(c) = cell {
                            (c.ch, c.fg, c.bg, c.attrs)
                        } else {
                            (' ', TermColor::DEFAULT, TermColor::DEFAULT, terminal::grid::AttrFlags::default())
                        };

                        let fg_color = term_color_to_ratatui(fg);
                        let bg_color = term_color_to_ratatui(bg);
                        let mut modifier = Modifier::empty();
                        if style.bold { modifier |= Modifier::BOLD; }
                        if style.italic { modifier |= Modifier::ITALIC; }
                        if style.underline { modifier |= Modifier::UNDERLINED; }
                        if style.reverse { modifier |= Modifier::REVERSED; }
                        if style.hidden { modifier |= Modifier::HIDDEN; }
                        if style.strikethrough { modifier |= Modifier::CROSSED_OUT; }

                        spans.push(ratatui::text::Span::styled(
                            ch.to_string(),
                            Style::default().fg(fg_color).bg(bg_color).add_modifier(modifier),
                        ));
                    }
                    lines.push(Line::from(spans));
                }

                frame.render_widget(
                    ratatui::widgets::Paragraph::new(lines).block(Block::default().borders(Borders::NONE)),
                    area,
                );
            })?;
        }

        // 3. Poll for keyboard events (30ms timeout)
        if event::poll(Duration::from_millis(30))? {
            match event::read()? {
                Event::Key(key) => {
                    if key.kind != KeyEventKind::Press {
                        continue;
                    }
                    handle_key(key, session)?;
                }
                Event::Resize(new_cols, new_rows) => {
                    let mut s = session.lock().unwrap();
                    let new_size = PtySize {
                        rows: new_rows,
                        cols: new_cols,
                        pixel_width: 0,
                        pixel_height: 0,
                    };
                    let _ = s.resize(new_size);
                }
                _ => {}
            }
        }

        // 4. Check if PTY is still alive
        {
            let mut s = session.lock().unwrap();
            if !s.is_alive() {
                return Ok(());
            }
        }
    }
}

/// Handle a key press: encode for terminal and write to PTY.
fn handle_key(key: KeyEvent, session: &Arc<Mutex<TerminalSession>>) -> Result<(), Box<dyn std::error::Error>> {
    let input = encode_key(key);
    if !input.is_empty() {
        let mut s = session.lock().unwrap();
        let _ = s.write_str(&input);
    }
    Ok(())
}

/// Encode a crossterm KeyEvent as a terminal escape sequence or character.
fn encode_key(key: KeyEvent) -> String {
    let KeyEvent { code, modifiers, .. } = key;

    // Ctrl+ combinations
    if modifiers.contains(KeyModifiers::CONTROL) {
        match code {
            KeyCode::Char('c') => "\x03".to_string(),   // Ctrl-C: ETX
            KeyCode::Char('d') => "\x04".to_string(),   // Ctrl-D: EOT
            KeyCode::Char('z') => "\x1a".to_string(),   // Ctrl-Z: SUB
            KeyCode::Char('l') => "\x0c".to_string(),   // Ctrl-L: FF
            KeyCode::Char('a') => "\x01".to_string(),   // Ctrl-A: SOH
            KeyCode::Char('e') => "\x05".to_string(),   // Ctrl-E: ENQ
            KeyCode::Char('u') => "\x15".to_string(),   // Ctrl-U: NAK
            KeyCode::Char('k') => "\x0b".to_string(),   // Ctrl-K: VT
            KeyCode::Char('w') => "\x17".to_string(),   // Ctrl-W: ETB
            KeyCode::Char('r') => "\x12".to_string(),   // Ctrl-R: DC2
            KeyCode::Char('p') => "\x10".to_string(),   // Ctrl-P: DLE
            KeyCode::Char('n') => "\x0e".to_string(),   // Ctrl-N: SO
            KeyCode::Char('b') => "\x02".to_string(),   // Ctrl-B: STX
            KeyCode::Char('f') => "\x06".to_string(),   // Ctrl-F: ACK
            KeyCode::Char('h') | KeyCode::Backspace => "\x7f".to_string(), // Backspace
            KeyCode::Char(c) if c.is_ascii_lowercase() => {
                let byte = (c as u8) - b'a' + 1;
                vec![byte as char].into_iter().collect()
            }
            _ => return String::new(),
        }
    } else if modifiers.contains(KeyModifiers::ALT) {
        match code {
            KeyCode::Char(c) => format!("\x1b{}", c),
            _ => return String::new(),
        }
    } else {
        match code {
            KeyCode::Enter => "\r".to_string(),
            KeyCode::Backspace => "\x7f".to_string(),
            KeyCode::Tab => "\t".to_string(),
            KeyCode::Esc => "\x1b".to_string(),
            KeyCode::Up => "\x1b[A".to_string(),
            KeyCode::Down => "\x1b[B".to_string(),
            KeyCode::Right => "\x1b[C".to_string(),
            KeyCode::Left => "\x1b[D".to_string(),
            KeyCode::Home => "\x1b[H".to_string(),
            KeyCode::End => "\x1b[F".to_string(),
            KeyCode::PageUp => "\x1b[5~".to_string(),
            KeyCode::PageDown => "\x1b[6~".to_string(),
            KeyCode::Delete => "\x1b[3~".to_string(),
            KeyCode::Insert => "\x1b[2~".to_string(),
            KeyCode::F(n) => match n {
                1 => "\x1bOP".to_string(),
                2 => "\x1bOQ".to_string(),
                3 => "\x1bOR".to_string(),
                4 => "\x1bOS".to_string(),
                n if n >= 5 && n <= 12 => format!("\x1b[{}~", n + 12),
                _ => String::new(),
            },
            KeyCode::Char(c) => c.to_string(),
            _ => String::new(),
        }
    }
}

/// Convert terminal Color to ratatui Color.
fn term_color_to_ratatui(c: TermColor) -> Color {
    // Check for common defaults
    if c == TermColor::DEFAULT || c == TermColor::BLACK {
        return Color::Reset;
    }
    Color::Rgb(c.r, c.g, c.b)
}
