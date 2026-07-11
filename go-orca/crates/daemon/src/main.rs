mod cli;
mod browser_handler;
mod gui_handler;
mod handler;
mod lifecycle;
mod project_handler;
mod rpc;
mod status_handler;
mod terminal_handler;
mod tui;

use std::sync::Arc;

use clap::Parser;
use handler::{DaemonState, HandlerRegistry, PlaceholderHandler};
use paths::OrcaHome;
use project::ProjectManager;
use rpc::{RpcClientError, RpcRequest};
use tokio_util::sync::CancellationToken;

use crate::cli::{Cli, Commands, ProjectCmd, TerminalCmd};

#[allow(dead_code)]
const RPC_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

#[tokio::main]
async fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Serve { fork } => {
            run_daemon(fork).await;
        }
        Commands::Project(cmd) => {
            run_project_cli(cmd).await;
        }
        Commands::Status { json } => {
            run_status_cli(json).await;
        }
        Commands::Terminal(cmd) => {
            run_terminal_cli(cmd).await;
        }
        Commands::Tui { rows, cols, shell, cwd } => {
            tui::run_tui(rows, cols, shell, cwd)
                .unwrap_or_else(|e| {
                    eprintln!("tui error: {e}");
                    std::process::exit(1);
                });
        }
        Commands::Browser(_) | Commands::Desktop(_) | Commands::Computer(_) => {
            eprintln!("not implemented yet — planned for future change");
            std::process::exit(1);
        }
        Commands::Gui { rows, cols, shell, cwd } => {
            gui::run_gui(rows, cols, shell, cwd)
                .unwrap_or_else(|e| {
                    eprintln!("gui error: {e}");
                    std::process::exit(1);
                });
        }
    }
}

// ─── Daemon mode ───

async fn run_daemon(fork: bool) {
    let orca_home = match OrcaHome::resolve() {
        Ok(h) => h,
        Err(e) => {
            eprintln!("error: failed to resolve $ORCA_HOME: {e}");
            std::process::exit(1);
        }
    };

    if let Err(e) = orca_home.init() {
        eprintln!("error: failed to init $ORCA_HOME: {e}");
        std::process::exit(1);
    }

    let pid_file = lifecycle::PidFile::new(orca_home.pid_path());
    if let Ok(Some(existing_pid)) = pid_file.check_existing() {
        eprintln!("error: daemon already running (PID {existing_pid})");
        std::process::exit(1);
    }

    #[cfg(unix)]
    if fork {
        let daemonize = daemonize::Daemonize::new()
            .working_directory(orca_home.root())
            .pid_file(orca_home.pid_path());

        match daemonize.start() {
            Ok(_) => {}
            Err(e) => {
                eprintln!("error: failed to fork: {e}");
                std::process::exit(1);
            }
        }
    }

    #[cfg(windows)]
    if fork {
        let exe = std::env::current_exe().unwrap();
        match std::process::Command::new(exe).arg("serve").spawn() {
            Ok(child) => {
                eprintln!("daemon forked (PID {})", child.id());
                return;
            }
            Err(e) => {
                eprintln!("error: failed to fork: {e}");
                std::process::exit(1);
            }
        }
    }

    if !fork {
        if let Err(e) = pid_file.write() {
            eprintln!("error: failed to write PID file: {e}");
            std::process::exit(1);
        }
    }

    let _pid_guard = scopeguard::guard(pid_file, |pf| pf.remove());

    let mut projects = ProjectManager::new(orca_home.projects_file());
    if let Err(e) = projects.load() {
        eprintln!("warning: failed to load projects: {e} (starting with empty)");
    }

    let state = Arc::new(DaemonState::with_home(projects, orca_home.root().to_path_buf()));

    let mut registry = HandlerRegistry::new();
    registry.register_exact(
        "status",
        Arc::new(status_handler::StatusHandler::new(state.clone())),
    );
    registry.register_prefix(
        "project.",
        Arc::new(project_handler::ProjectHandler::new(state.clone())),
    );
    registry.register_prefix(
        "terminal.",
        Arc::new(terminal_handler::TerminalHandler::new(state.clone())),
    );
    registry.register_prefix(
        "browser.",
        Arc::new(browser_handler::BrowserHandler::new(state.clone())),
    );
    registry.register_prefix(
        "gui.",
        Arc::new(gui_handler::GuiHandler::new()),
    );
    registry.register_prefix(
        "desktop.",
        Arc::new(PlaceholderHandler {
            group: "C5 computer-use-windows".into(),
        }),
    );
    registry.register_prefix(
        "computer.",
        Arc::new(PlaceholderHandler {
            group: "C5 computer-use-windows".into(),
        }),
    );

    let registry = Arc::new(registry);
    let cancel = CancellationToken::new();

    // Spawn shutdown signal listener using lifecycle module
    tokio::spawn(lifecycle::shutdown_signal(cancel.clone()));

    #[cfg(unix)]
    {
        let socket_path = orca_home.socket_path();
        let _ = std::fs::remove_file(&socket_path);

        let listener = match tokio::net::UnixListener::bind(&socket_path) {
            Ok(l) => l,
            Err(e) => {
                eprintln!("error: failed to bind socket {}: {e}", socket_path.display());
                std::process::exit(1);
            }
        };

        eprintln!("go-orca daemon listening on {}", socket_path.display());

        loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    eprintln!("shutting down...");
                    break;
                }
                accept = listener.accept() => {
                    match accept {
                        Ok((stream, _)) => {
                            let reg = registry.clone();
                            let state = state.clone();
                            state.active_connections.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            tokio::spawn(async move {
                                let _conn_guard = scopeguard::guard((), |_| {
                                    state.active_connections.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
                                });
                                rpc::handle_connection(stream, move |req| {
                                    let reg = reg.clone();
                                    async move { reg.dispatch(req).await }
                                }).await;
                            });
                        }
                        Err(e) => {
                            eprintln!("accept error: {e}");
                        }
                    }
                }
            }
        }

        let remaining = lifecycle::graceful_shutdown(
            &state.active_connections,
            lifecycle::SHUTDOWN_TIMEOUT,
        ).await;
        if remaining > 0 {
            eprintln!("forced shutdown: {remaining} connections still active");
        }

        let _ = std::fs::remove_file(&socket_path);
    }

    #[cfg(windows)]
    {
        use tokio::net::windows::named_pipe::ServerOptions;
        let pipe_name = orca_home.socket_path();

        eprintln!("go-orca daemon listening on {pipe_name}");

        loop {
            let server = match ServerOptions::new()
                .create(&pipe_name)
            {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("error: failed to create named pipe: {e}");
                    break;
                }
            };

            tokio::select! {
                _ = cancel.cancelled() => {
                    eprintln!("shutting down...");
                    break;
                }
                result = server.connect() => {
                    match result {
                        Ok(()) => {
                            let reg = registry.clone();
                            let state = state.clone();
                            state.active_connections.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            tokio::spawn(async move {
                                let _conn_guard = scopeguard::guard((), |_| {
                                    state.active_connections.fetch_sub(1, std::sync::atomic::Ordering::Relaxed);
                                });
                                rpc::handle_connection(server, move |req| {
                                    let reg = reg.clone();
                                    async move { reg.dispatch(req).await }
                                }).await;
                            });
                        }
                        Err(e) => {
                            eprintln!("pipe connect error: {e}");
                        }
                    }
                }
            }
        }

        let remaining = lifecycle::graceful_shutdown(
            &state.active_connections,
            lifecycle::SHUTDOWN_TIMEOUT,
        ).await;
        if remaining > 0 {
            eprintln!("forced shutdown: {remaining} connections still active");
        }
    }

    eprintln!("go-orca daemon stopped");
}

// ─── CLI client mode ───

fn get_socket_path() -> Result<String, Box<dyn std::error::Error>> {
    let home = OrcaHome::resolve()?;
    home.init()?;

    #[cfg(unix)]
    {
        Ok(home.socket_path().to_string_lossy().into_owned())
    }
    #[cfg(windows)]
    {
        Ok(home.socket_path())
    }
}

async fn send_rpc(method: &str, params: serde_json::Value) -> Result<serde_json::Value, RpcClientError> {
    let socket = get_socket_path().map_err(|e| RpcClientError::Connect(std::io::Error::other(e.to_string())))?;

    let request = RpcRequest {
        id: serde_json::Value::from(1),
        method: method.to_string(),
        params,
    };

    #[cfg(unix)]
    {
        let response = RpcClient::send_unix(&socket, &request, RPC_TIMEOUT).await?;
        if let Some(err) = response.error {
            return Err(RpcClientError::Connect(std::io::Error::other(format!(
                "{}: {}",
                serde_json::to_string(&err.code).unwrap_or_default(),
                err.message
            ))));
        }
        Ok(response.result.unwrap_or(serde_json::Value::Null))
    }

    #[cfg(windows)]
    {
        use tokio::net::windows::named_pipe::ClientOptions;
        let stream = match ClientOptions::new().open(&socket) {
            Ok(s) => s,
            Err(e) => return Err(RpcClientError::Connect(e)),
        };

        use tokio::io::{AsyncWriteExt, AsyncBufReadExt, BufReader};
        let line = serde_json::to_string(&request)
            .map_err(|e| RpcClientError::Serialize(e.to_string()))?;
        let (reader, mut writer) = tokio::io::split(stream);
        writer.write_all(line.as_bytes()).await.map_err(RpcClientError::Io)?;
        writer.write_all(b"\n").await.map_err(RpcClientError::Io)?;
        writer.flush().await.map_err(RpcClientError::Io)?;

        let mut reader = BufReader::new(reader);
        let mut response_line = String::new();
        reader.read_line(&mut response_line).await.map_err(RpcClientError::Io)?;

        if response_line.is_empty() {
            return Err(RpcClientError::Closed);
        }

        let response: rpc::RpcResponse = serde_json::from_str(&response_line)
            .map_err(|e| RpcClientError::Deserialize(e.to_string()))?;

        if let Some(err) = response.error {
            return Err(RpcClientError::Connect(std::io::Error::other(format!(
                "{}: {}",
                serde_json::to_string(&err.code).unwrap_or_default(),
                err.message
            ))));
        }
        Ok(response.result.unwrap_or(serde_json::Value::Null))
    }
}

async fn run_project_cli(cmd: ProjectCmd) {
    match cmd {
        ProjectCmd::Create { name, cwd, headless, json } => {
            let params = serde_json::json!({"name": name, "cwd": cwd, "headless": headless});
            match send_rpc("project.create", params).await {
                Ok(result) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else {
                        println!("created project: {}", result["name"]);
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        ProjectCmd::List { json } => {
            match send_rpc("project.list", serde_json::json!({})).await {
                Ok(result) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else if let Some(arr) = result.as_array() {
                        if arr.is_empty() {
                            println!("no projects");
                        } else {
                            println!("{:<20} {:<40} {:<10} {}", "NAME", "CWD", "HEADLESS", "CREATED");
                            for p in arr {
                                println!("{:<20} {:<40} {:<10} {}",
                                    p["name"].as_str().unwrap_or(""),
                                    p["cwd"].as_str().unwrap_or(""),
                                    p["headless"].as_bool().unwrap_or(false),
                                    p["created_at"].as_str().unwrap_or(""),
                                );
                            }
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        ProjectCmd::Delete { name, json: _ } => {
            let params = serde_json::json!({"name": name});
            match send_rpc("project.delete", params).await {
                Ok(_) => println!("deleted project: {name}"),
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        ProjectCmd::Update { name, cwd, headless, json } => {
            let mut params = serde_json::json!({"name": name});
            if let Some(cwd) = cwd {
                params["cwd"] = serde_json::Value::String(cwd);
            }
            if let Some(headless) = headless {
                params["headless"] = serde_json::Value::Bool(headless);
            }
            match send_rpc("project.update", params).await {
                Ok(result) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else {
                        println!("updated project: {}", result["name"]);
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}

async fn run_status_cli(json: bool) {
    match send_rpc("status", serde_json::json!({})).await {
        Ok(result) => {
            if json {
                println!("{}", serde_json::to_string_pretty(&result).unwrap());
            } else {
                println!("version:  {}", result["version"].as_str().unwrap_or("?"));
                println!("pid:      {}", result["pid"]);
                println!("uptime:   {}s", result["uptime_secs"]);
                println!("conns:    {}", result["active_connections"]);
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

async fn run_terminal_cli(cmd: TerminalCmd) {
    match cmd {
        TerminalCmd::Create { rows, cols, json } => {
            let params = serde_json::json!({"rows": rows, "cols": cols});
            match send_rpc("terminal.create", params).await {
                Ok(result) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else {
                        println!("session_id: {}", result["session_id"].as_str().unwrap_or("?"));
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        TerminalCmd::Write { session_id, data, json } => {
            let params = serde_json::json!({"session_id": session_id, "data": data});
            match send_rpc("terminal.write", params).await {
                Ok(result) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else {
                        println!("bytes_written: {}", result["bytes_written"]);
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        TerminalCmd::Read { session_id, json } => {
            let params = serde_json::json!({"session_id": session_id});
            match send_rpc("terminal.read", params).await {
                Ok(result) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else {
                        let content = result["content"].as_str().unwrap_or("");
                        if !content.is_empty() {
                            println!("{content}");
                        }
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        TerminalCmd::Dump { session_id, json } => {
            let params = serde_json::json!({"session_id": session_id});
            match send_rpc("terminal.dump", params).await {
                Ok(result) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else {
                        let content = result["content"].as_str().unwrap_or("");
                        println!("{content}");
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
        TerminalCmd::Kill { session_id, json } => {
            let params = serde_json::json!({"session_id": session_id});
            match send_rpc("terminal.kill", params).await {
                Ok(result) => {
                    if json {
                        println!("{}", serde_json::to_string_pretty(&result).unwrap());
                    } else {
                        println!("killed session: {session_id}");
                    }
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    std::process::exit(1);
                }
            }
        }
    }
}
