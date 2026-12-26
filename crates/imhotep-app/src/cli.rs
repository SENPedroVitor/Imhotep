use std::fs;
use std::path::{Path, PathBuf};

use clap::Subcommand;
use imhotep_core::{
    avatar_presets, describe_document, export_avatar_json, lint_design, mascot_node,
    render_avatar_svg, validate_avatar_json, Operation,
};
use imhotep_export::{export_code, render_png_scaled, render_svg, CodeFormat};
use imhotep_storage::{
    import_figma_json, import_pen_json, import_svg, load_imhotep, save_imhotep, MutateRequest,
    SqliteStore,
};

#[derive(Subcommand)]
pub enum CliAction {
    Design {
        project_id: String,
        #[arg(long)]
        preferences: Option<String>,
    },
    InstallExtension {
        file: PathBuf,
    },
    Extensions,
    Recover {
        project_id: String,
        backup: PathBuf,
    },
    Doctor,
    /// Inventário estático JSX, TSX e CSS. --apply importa cores e medidas CSS.
    Index {
        project_id: String,
        directory: PathBuf,
        #[arg(long)]
        apply: bool,
    },

    /// Exporta um módulo .ts novo ou aplica propriedades de um módulo exportado.
    Sync {
        project_id: String,
        file: PathBuf,
        #[arg(long)]
        apply: bool,
        /// Para .tsx, escreva uma nova cópia com as variantes do canvas.
        #[arg(long, conflicts_with = "apply")]
        out: Option<PathBuf>,
        #[arg(long,conflicts_with_all=["apply","out"])]
        diff: bool,
        #[arg(long,conflicts_with_all=["apply","out","diff"])]
        write: bool,
    },
    /// Compara dois PNGs com Desigma (RGB, antialiasing e SSIM)
    Diff {
        reference: PathBuf,
        actual: PathBuf,
    },
    /// Exporta contrato React, avatares e amostras de motion do Rust
    Semantic {
        file: PathBuf,
        #[arg(long)]
        width: Option<u32>,
    },
    /// Lista projetos no banco SQLite
    Projects,
    /// Cria um novo projeto
    Create {
        name: String,
    },
    /// Descreve um projeto em JSON compacto
    Describe {
        project_id: String,
    },
    /// Roda lint de acessibilidade WCAG e layout
    Lint {
        project_id: String,
    },
    /// Renderiza frame ou documento para PNG ou SVG
    Render {
        project_id: String,
        #[arg(long)]
        frame_id: Option<String>,
        #[arg(long, default_value = "png")]
        format: String,
        #[arg(long, default_value_t = 1.0)]
        scale: f32,
        #[arg(short, long)]
        out: PathBuf,
    },
    /// Exporta código (html, react, tailwind, flutter, react-native, swiftui, vue, svelte, tokens, prototype)
    Export {
        project_id: String,
        #[arg(long, default_value = "react")]
        format: String,
        #[arg(long)]
        frame_id: Option<String>,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Sessão persistente do agente. O prompt é lido de stdin.
    Harness {
        project_id: String,
        #[arg(long, default_value = "studio")]
        session: String,
        #[arg(long, default_value="codex",value_parser=["codex","claude","opencode"])]
        agent: String,
        #[arg(long)]
        forget: bool,
    },
    /// Importa arquivo .html, .svg, .fig/.json (Figma), .pen ou .imhotep como novo projeto
    Import {
        file: PathBuf,
        #[arg(long, default_value_t = 1280)]
        width: u32,
        #[arg(long, default_value_t = 900)]
        height: u32,
        #[arg(long)]
        name: Option<String>,
    },
    /// Salva um projeto como arquivo portátil .imhotep
    Save {
        project_id: String,
        out: PathBuf,
    },
    /// Faz backup online verificado do SQLite
    Backup {
        dest: PathBuf,
    },
    /// Cria, importa, exporta ou renderiza mascotes open-bot-avatar
    Avatar {
        #[command(subcommand)]
        action: AvatarAction,
    },
}

#[derive(Subcommand)]
pub enum AvatarAction {
    /// Lista presets JSON v1
    Presets,
    /// Cria um mascote a partir de preset
    Create {
        project_id: String,
        #[arg(long, default_value = "box")]
        preset: String,
        #[arg(long, default_value_t = 48.0)]
        x: f64,
        #[arg(long, default_value_t = 48.0)]
        y: f64,
        #[arg(long, default_value_t = 160.0)]
        size: f64,
    },
    /// Importa um JSON open-bot-avatar v1 para o projeto
    Import { project_id: String, file: PathBuf },
    /// Exporta a definição JSON v1 de um mascote
    Export {
        project_id: String,
        node_id: String,
        out: PathBuf,
    },
    /// Renderiza um mascote em SVG ou PNG
    Render {
        project_id: String,
        node_id: String,
        #[arg(long, default_value = "png")]
        format: String,
        #[arg(short, long)]
        out: PathBuf,
    },
}

pub fn run(data_dir: &Path, action: CliAction) -> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStore::open(data_dir)?;
    match action {
        CliAction::Index {
            project_id,
            directory,
            apply,
        } => crate::sync::index(&store, &project_id, &directory, apply)?,
        CliAction::Doctor => println!("{}", doctor(&store)),
        CliAction::Design {
            project_id,
            preferences,
        } => println!(
            "{}",
            imhotep_mcp::studio::design(&store, &project_id, preferences.as_deref())?
        ),
        CliAction::Extensions => println!(
            "{}",
            serde_json::json!(imhotep_mcp::studio::plugins(&store))
        ),
        CliAction::InstallExtension { file } => {
            println!("{}", imhotep_mcp::studio::install(&store, &file)?)
        }
        CliAction::Recover { project_id, backup } => {
            println!("{}", store.recover_copy(&backup, &project_id)?.id)
        }
        CliAction::Sync {
            project_id,
            file,
            apply,
            out,
            diff,
            write,
        } => crate::sync::sync(
            &store,
            &project_id,
            &file,
            apply,
            out.as_deref(),
            diff,
            write,
        )?,
        CliAction::Semantic { file, width } => {
            let doc = load_imhotep(file)?;
            let doc = match width {
                Some(0) => return Err("Largura inválida".into()),
                Some(w) => imhotep_layout::responsive::viewport(&doc, w as f64),
                None => doc,
            };
            println!("{}", imhotep_export::semantic::bundle(&doc)?);
        }
        CliAction::Diff { reference, actual } => {
            let report = imhotep_export::compare_png(&fs::read(reference)?, &fs::read(actual)?)?;
            println!("{report}");
        }
        CliAction::Projects => {
            println!("{}", serde_json::to_string_pretty(&store.list()?)?);
        }
        CliAction::Create { name } => {
            let rec = store.create(&name, None)?;
            println!("{}", serde_json::to_string_pretty(&rec)?);
        }
        CliAction::Describe { project_id } => {
            let rec = store.get(&project_id)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&describe_document(&rec.document))?
            );
        }
        CliAction::Lint { project_id } => {
            let rec = store.get(&project_id)?;
            println!(
                "{}",
                serde_json::to_string_pretty(&lint_design(&rec.document))?
            );
        }
        CliAction::Render {
            project_id,
            frame_id,
            format,
            scale,
            out,
        } => {
            let rec = store.get(&project_id)?;
            if format.eq_ignore_ascii_case("svg") {
                let svg = render_svg(&rec.document, frame_id.as_deref());
                fs::write(&out, svg)?;
            } else {
                let png = render_png_scaled(&rec.document, frame_id.as_deref(), scale)?;
                fs::write(&out, png)?;
            }
            println!("Renderizado em {}", out.display());
        }
        CliAction::Export {
            project_id,
            format,
            frame_id,
            out,
        } => {
            let rec = store.get(&project_id)?;
            let fmt = CodeFormat::parse(&format.to_lowercase()).ok_or("Formato inválido")?;
            let code = export_code(&rec.document, fmt, frame_id.as_deref())?;
            if let Some(path) = out {
                fs::write(&path, code)?;
                println!("Exportado para {}", path.display());
            } else {
                println!("{code}");
            }
        }
        CliAction::Harness {
            project_id,
            session,
            agent,
            forget,
        } => {
            store.get(&project_id)?;
            let mut prompt = String::new();
            if !forget {
                use std::io::Read;
                std::io::stdin().take(128001).read_to_string(&mut prompt)?;
                if prompt.trim().is_empty() || prompt.len() > 128000 {
                    return Err("Informe uma instrução de até 128000 bytes em stdin".into());
                }
            }
            imhotep_mcp::harness(
                &serde_json::json!({"server":{"command":std::env::current_exe()?,"args":["--data-dir",data_dir.canonicalize()?,"mcp"]},"agent":agent,"projectId":project_id,"session":session,"forget":forget,"prompt":prompt,"directory":data_dir.canonicalize()?}),
            )?;
        }
        CliAction::Import {
            file,
            name,
            width,
            height,
        } => {
            let rec = import_file(data_dir, file, name, width, height)?;
            println!("{}", serde_json::to_string_pretty(&rec)?);
        }
        CliAction::Save { project_id, out } => {
            let rec = store.get(&project_id)?;
            save_imhotep(&rec.document, &out)?;
            println!("Salvo em {}", out.display());
        }
        CliAction::Backup { dest } => {
            store.backup_to(&dest)?;
            println!("Backup verificado salvo em {}", dest.display());
        }
        CliAction::Avatar { action } => run_avatar(&store, action)?,
    }
    Ok(())
}

fn run_avatar(store: &SqliteStore, action: AvatarAction) -> Result<(), Box<dyn std::error::Error>> {
    match action {
        AvatarAction::Presets => {
            println!("{}", serde_json::to_string_pretty(&avatar_presets())?);
        }
        AvatarAction::Create {
            project_id,
            preset,
            x,
            y,
            size,
        } => {
            let def = imhotep_core::preset_by_id(&preset)
                .ok_or_else(|| format!("Preset desconhecido: {preset}"))?;
            let rec = store.get(&project_id)?;
            let node = mascot_node(&def, x, y, size, None, None);
            let id = node.id.clone();
            store.mutate(
                &project_id,
                &MutateRequest {
                    base_revision: rec.revision,
                    operation_id: imhotep_core::new_id(),
                    author: "cli".into(),
                    operations: Some(vec![Operation::CreateNode { node }]),
                    restore_revision: None,
                    spec: None,
                },
            )?;
            println!("{id}");
        }
        AvatarAction::Import { project_id, file } => {
            let text = fs::read_to_string(&file)?;
            let def = validate_avatar_json(&text).map_err(|e| e.join("; "))?;
            let rec = store.get(&project_id)?;
            let node = mascot_node(&def, 48.0, 48.0, 160.0, None, None);
            let id = node.id.clone();
            store.mutate(
                &project_id,
                &MutateRequest {
                    base_revision: rec.revision,
                    operation_id: imhotep_core::new_id(),
                    author: "cli".into(),
                    operations: Some(vec![Operation::CreateNode { node }]),
                    restore_revision: None,
                    spec: None,
                },
            )?;
            println!("{id}");
        }
        AvatarAction::Export {
            project_id,
            node_id,
            out,
        } => {
            let rec = store.get(&project_id)?;
            let node = rec.document.node(&node_id).ok_or("Nó não encontrado")?;
            let props = node.avatar.as_ref().ok_or("O nó não é um mascote")?;
            fs::write(&out, export_avatar_json(&props.definition(&node.name)))?;
            println!("Exportado em {}", out.display());
        }
        AvatarAction::Render {
            project_id,
            node_id,
            format,
            out,
        } => {
            let rec = store.get(&project_id)?;
            let node = rec.document.node(&node_id).ok_or("Nó não encontrado")?;
            let props = node.avatar.as_ref().ok_or("O nó não é um mascote")?;
            if format.eq_ignore_ascii_case("svg") {
                fs::write(&out, render_avatar_svg(&node.name, props, Some(256.0))?)?;
            } else {
                fs::write(&out, render_png_scaled(&rec.document, Some(&node_id), 1.0)?)?;
            }
            println!("Renderizado em {}", out.display());
        }
    }
    Ok(())
}

pub fn import_file(
    data_dir: &Path,
    file: PathBuf,
    name: Option<String>,
    width: u32,
    height: u32,
) -> Result<imhotep_storage::ProjectRecord, Box<dyn std::error::Error>> {
    let store = SqliteStore::open(data_dir)?;
    let stem = name.clone().unwrap_or_else(|| {
        file.file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Importado")
            .to_string()
    });
    let ext = file
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mut doc = match ext.as_str() {
        "html" | "htm" | "fig" | "jam" => {
            if fs::metadata(&file)?.len() > 32 * 1024 * 1024 {
                return Err("Máximo de 32 MiB".into());
            }
            let bytes = fs::read(&file)?;
            if ext == "fig" && bytes.iter().find(|c| !c.is_ascii_whitespace()) == Some(&b'{') {
                import_figma_json(std::str::from_utf8(&bytes)?)?
            } else {
                let format = if matches!(ext.as_str(), "fig" | "jam") {
                    "fig"
                } else {
                    "html"
                };
                imhotep_mcp::import_source(&bytes, format, width, height)?
            }
        }
        "imhotep" => load_imhotep(&file)?,
        "svg" => import_svg(&stem, &fs::read_to_string(&file)?)?,
        "pen" => import_pen_json(&stem, &fs::read_to_string(&file)?)?,
        _ => import_figma_json(&fs::read_to_string(&file)?)?,
    };
    if name.is_some() || matches!(ext.as_str(), "fig" | "jam" | "html" | "htm") {
        doc.name = stem.clone();
    }
    let rec = store.create(&stem, Some(doc))?;
    Ok(rec)
}

pub fn doctor(store: &SqliteStore) -> String {
    let engine = std::env::current_exe()
        .unwrap_or_default()
        .parent()
        .unwrap_or(Path::new("."))
        .join("engine");
    let runtime = engine.join(if cfg!(windows) { "bun.exe" } else { "bun" });
    let ok = |v| if v { "OK" } else { "ausente" };
    format!("Studio {} · SQLite {} · Bun incluído {} · navegador {} · React {} · {} ferramentas MCP · {} extensões",env!("CARGO_PKG_VERSION"),ok(store.list().is_ok()),ok(runtime.is_file()),ok(engine.join("scripts/native-browser.mjs").is_file()),ok(engine.join("scripts/visual-react.js").is_file()),imhotep_mcp::tool_definitions().as_array().map_or(0,Vec::len),imhotep_mcp::studio::plugins(store).len())
}
