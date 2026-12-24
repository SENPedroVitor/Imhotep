mod cli;
mod icons;
mod theme;
mod ui;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "imhotep",
    version,
    about = "Imhotep Studio — Editor de design nativo estilo Figma em Rust (iced + Vello + MCP)"
)]
struct Args {
    /// Diretório de dados SQLite (padrão: $IMHOTEP_DATA_DIR ou ./data)
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Inicia o servidor MCP stdio nativo em Rust (compatível com Claude Code, Codex, Antigravity)
    Mcp,
    /// Comandos headless de linha de comando (projects, describe, lint, render, export, import, backup)
    Cli {
        #[command(subcommand)]
        action: cli::CliAction,
    },
}

fn resolve_data_dir(arg: Option<PathBuf>) -> PathBuf {
    if let Some(p) = arg {
        return p;
    }
    if let Ok(env_dir) = std::env::var("IMHOTEP_DATA_DIR") {
        if !env_dir.trim().is_empty() {
            return PathBuf::from(env_dir);
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe
            .parent()
            .filter(|dir| dir.join("engine/scripts/native-browser.mjs").is_file())
        {
            return dir.join("data");
        }
    }
    PathBuf::from("./data")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let data_dir = resolve_data_dir(args.data_dir);

    match args.command {
        Some(Command::Mcp) => {
            imhotep_mcp::run_stdio_server(&data_dir)?;
        }
        Some(Command::Cli { action }) => {
            cli::run(&data_dir, action)?;
        }
        None => {
            ui::run_studio(data_dir)?;
        }
    }

    Ok(())
}
