use clap::{Parser, Subcommand};

/// go-orca — terminal + browser + GUI automation testing workbench
#[derive(Parser, Debug)]
#[command(name = "go-orca", version, about)]
/// Top-level CLI arguments parsed via clap.
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand, Debug)]
/// Available top-level commands.
pub enum Commands {
    /// Start the daemon
    Serve {
        /// Fork into background
        #[arg(long)]
        fork: bool,
    },
    /// Manage projects
    #[command(subcommand)]
    Project(ProjectCmd),
    /// Query daemon status
    Status {
        /// Output as JSON
        #[arg(long)]
        json: bool,
    },
    /// Terminal commands (C2 placeholder)
    #[command(subcommand)]
    Terminal(TerminalCmd),
    /// Browser commands (C3 placeholder)
    #[command(subcommand)]
    Browser(BrowserCmd),
    /// Desktop commands (C5 placeholder)
    #[command(subcommand)]
    Desktop(DesktopCmd),
    /// Computer-use commands (C5 placeholder)
    #[command(subcommand)]
    Computer(ComputerCmd),
}

#[derive(Subcommand, Debug)]
/// Subcommands for project management.
pub enum ProjectCmd {
    /// Create a new project
    Create {
        #[arg(long)]
        name: String,
        #[arg(long)]
        cwd: String,
        #[arg(long)]
        headless: bool,
        #[arg(long)]
        json: bool,
    },
    /// List all projects
    List {
        #[arg(long)]
        json: bool,
    },
    /// Delete a project
    Delete {
        #[arg(long)]
        name: String,
        #[arg(long)]
        json: bool,
    },
    /// Update a project
    Update {
        #[arg(long)]
        name: String,
        #[arg(long)]
        cwd: Option<String>,
        #[arg(long)]
        headless: Option<bool>,
        #[arg(long)]
        json: bool,
    },
}

#[allow(dead_code)]
#[derive(Subcommand, Debug)]
/// Terminal subcommands (placeholder for future implementation).
pub enum TerminalCmd {
    /// Placeholder — not implemented in C1
    #[command(external_subcommand)]
    Other(Vec<String>),
}

#[allow(dead_code)]
#[derive(Subcommand, Debug)]
/// Browser subcommands (placeholder for future implementation).
pub enum BrowserCmd {
    #[command(external_subcommand)]
    Other(Vec<String>),
}

#[allow(dead_code)]
#[derive(Subcommand, Debug)]
/// Desktop subcommands (placeholder for future implementation).
pub enum DesktopCmd {
    #[command(external_subcommand)]
    Other(Vec<String>),
}

#[allow(dead_code)]
#[derive(Subcommand, Debug)]
/// Computer-use subcommands (placeholder for future implementation).
pub enum ComputerCmd {
    #[command(external_subcommand)]
    Other(Vec<String>),
}
