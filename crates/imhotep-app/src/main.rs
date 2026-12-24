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
    /// Inicia a ponte MCP HTTP local autenticada.
    Bridge,
    /// Abre Codex com o MCP desta instalação apenas nesta sessão.
    Codex {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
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
        Some(Command::Bridge) => {
            let exe = std::env::current_exe()?;
            let engine = exe.parent().ok_or("Diretório ausente")?.join("engine");
            let script = engine.join("scripts/studio-http.mjs");
            let (runtime, script) = if script.exists() {
                (
                    engine.join(if cfg!(windows) { "bun.exe" } else { "bun" }),
                    script,
                )
            } else {
                (
                    PathBuf::from("bun"),
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scripts/studio-http.mjs"),
                )
            };
            let mut cmd = std::process::Command::new(runtime);
            cmd.arg("--no-env-file")
                .arg(script)
                .arg(exe)
                .env("IMHOTEP_DATA_DIR", data_dir);
            #[cfg(unix)]
            {
                use std::os::unix::process::CommandExt;
                return Err(cmd.exec().into());
            }
            #[cfg(not(unix))]
            if !cmd.status()?.success() {
                return Err("A ponte HTTP foi encerrada com erro".into());
            }
        }
        Some(Command::Codex { args }) => {
            std::fs::create_dir_all(&data_dir)?;
            let exe = std::env::current_exe()?;
            let server_args = serde_json::json!(["--data-dir", data_dir.canonicalize()?, "mcp"]);
            let status = std::process::Command::new("codex")
                .arg("-c")
                .arg(format!(
                    "mcp_servers.imhotep.command={}",
                    serde_json::json!(exe)
                ))
                .arg("-c")
                .arg(format!("mcp_servers.imhotep.args={server_args}"))
                .arg("-c")
                .arg("mcp_servers.imhotep.enabled=true")
                .args(args)
                .status()?;
            if !status.success() {
                return Err("Falha ao executar Codex".into());
            }
        }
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
