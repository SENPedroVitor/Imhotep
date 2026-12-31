mod cli;
mod icons;
mod sync;
mod theme;
mod ui;
mod updates;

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

    /// Arquivo a importar ao abrir o editor
    #[arg(long,num_args=0..=1)]
    open: Option<PathBuf>,
    /// Use o canvas por software sem aceleração gráfica.
    #[arg(long)]
    software: bool,
    /// Abra uma referência HTTP(S) no painel WebView privado.
    #[arg(long, conflicts_with = "open")]
    web: Option<String>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Inicia o servidor MCP stdio nativo em Rust (compatível com Claude Code, Codex, Antigravity)
    Mcp,
    /// Encaminha MCP para um host já configurado no OpenSSH.
    McpSsh {
        /// Alias do ~/.ssh/config com autenticação não interativa.
        host: String,
        /// Caminho remoto sem espaços, ou nome no PATH.
        #[arg(long, default_value = "imhotep")]
        binary: String,
        #[arg(long)]
        remote_data: Option<String>,
    },
    /// Inicia a ponte MCP HTTP local autenticada.
    Bridge,
    /// Instala a última release verificada em paralelo na distribuição portátil.
    Update,
    /// Volta ao executável original sem modificar os projetos.
    Rollback,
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
            if dir.join("engine/installed").exists() {
                if let Some(home) = std::env::var_os("XDG_DATA_HOME")
                    .filter(|s| !s.is_empty())
                    .map(PathBuf::from)
                    .or_else(|| {
                        std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))
                    })
                {
                    return home.join("imhotep");
                }
            }
            return dir.join("data");
        }
    }
    PathBuf::from("./data")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    let data_dir = resolve_data_dir(args.data_dir);

    if !matches!(args.command, Some(Command::Update | Command::Rollback)) {
        updates::launch(&data_dir)?;
    }
    match args.command {
        Some(Command::Update) => updates::install(&data_dir, false)?,
        Some(Command::Rollback) => updates::install(&data_dir, true)?,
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
        Some(Command::McpSsh {
            host,
            binary,
            remote_data,
        }) => {
            let cmd = remote_args(&host, &binary, remote_data.as_deref())?;
            let status = std::process::Command::new("ssh").args(cmd).status()?;
            if !status.success() {
                return Err("A sessão SSH do Imhotep foi encerrada com erro".into());
            }
        }
        Some(Command::Mcp) => {
            imhotep_mcp::run_stdio_server(&data_dir)?;
        }
        Some(Command::Cli { action }) => {
            cli::run(&data_dir, action)?;
        }
        None => {
            if data_dir.join("imhotep.sqlite").exists() {
                if let Err(e) = backup_session(&data_dir) {
                    eprintln!("Falha no backup de início: {e}");
                }
            }
            use imhotep_canvas::GraphicsMode;
            let mode = if args.software {
                GraphicsMode::Software
            } else if cfg!(windows) && std::env::var_os("ICED_BACKEND").is_none() {
                imhotep_canvas::graphics_mode()
            } else {
                GraphicsMode::Hardware
            };
            match mode {
                GraphicsMode::Software => std::env::set_var("ICED_BACKEND", "tiny-skia"),
                GraphicsMode::CpuStages if std::env::var_os("IMHOTEP_VELLO_CPU").is_none() => {
                    std::env::set_var("IMHOTEP_VELLO_CPU", "1")
                }
                _ => {}
            }
            ui::run_studio(data_dir, args.open, args.web)?;
        }
    }

    Ok(())
}

// Keep three complete, integrity-checked snapshots, never copying a live WAL by hand.
fn backup_session(data: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let dir = data.join("recovery");
    std::fs::create_dir_all(&dir)?;
    let id = imhotep_core::new_id();
    let tmp = dir.join(format!("{id}.partial"));
    let store = imhotep_storage::SqliteStore::open(data)?;
    if let Err(e) = store.backup_to(&tmp) {
        let _ = std::fs::remove_file(tmp);
        return Err(e.into());
    }
    std::fs::rename(tmp, dir.join(format!("startup-{id}.sqlite")))?;
    let mut backups: Vec<_> = std::fs::read_dir(dir)?
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            let n = name.to_string_lossy();
            n.starts_with("startup-")
                && n.len() == 51
                && n.ends_with(".sqlite")
                && n.bytes()
                    .skip(8)
                    .take(36)
                    .all(|c| c.is_ascii_hexdigit() || c == b'-')
        })
        .collect();
    backups.sort_by_key(|e| std::cmp::Reverse(e.metadata().and_then(|m| m.modified()).ok()));
    for old in backups.into_iter().skip(3) {
        std::fs::remove_file(old.path())?
    }
    Ok(())
}

fn remote_args(host: &str, binary: &str, data: Option<&str>) -> Result<Vec<String>, String> {
    let safe = |s: &str, extra: &str| {
        !s.is_empty()
            && !s.starts_with('-')
            && s.bytes()
                .all(|c| c.is_ascii_alphanumeric() || extra.as_bytes().contains(&c))
    };
    if !safe(host, "._-") || !safe(binary, "._-/:") || data.is_some_and(|d| !safe(d, "._-/:")) {
        return Err("Use um alias SSH salvo e caminhos sem espaços ou caracteres de shell.".into());
    }
    let mut args = [
        "-T",
        "-o",
        "BatchMode=yes",
        "-o",
        "StrictHostKeyChecking=yes",
        "-o",
        "ConnectTimeout=10",
        "-o",
        "ServerAliveInterval=15",
        "-o",
        "ServerAliveCountMax=3",
        host,
        binary,
    ]
    .map(String::from)
    .to_vec();
    if let Some(data) = data {
        args.extend(["--data-dir".into(), data.into()]);
    }
    args.push("mcp".into());
    Ok(args)
}
#[test]
fn remote_transport_accepts_only_configured_alias_syntax() {
    assert!(remote_args("-V", "imhotep", None).is_err());
    assert!(remote_args("vm", "imhotep", Some("/bad;path")).is_err());
    let args = remote_args("studio-vm", "/opt/imhotep", Some("/tmp/data")).unwrap();
    assert_eq!(
        &args[args.len() - 5..],
        [
            "studio-vm",
            "/opt/imhotep",
            "--data-dir",
            "/tmp/data",
            "mcp"
        ]
    );
}
