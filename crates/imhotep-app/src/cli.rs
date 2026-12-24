use std::fs;
use std::path::{Path, PathBuf};

use clap::Subcommand;
use imhotep_core::{describe_document, lint_design};
use imhotep_export::{export_code, render_png_scaled, render_svg, CodeFormat};
use imhotep_storage::{
    import_figma_json, import_pen_json, import_svg, load_imhotep, save_imhotep, SqliteStore,
};

#[derive(Subcommand)]
pub enum CliAction {
    /// Lista projetos no banco SQLite
    Projects,
    /// Cria um novo projeto
    Create { name: String },
    /// Descreve um projeto em JSON compacto
    Describe { project_id: String },
    /// Roda lint de acessibilidade WCAG e layout
    Lint { project_id: String },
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
    /// Exporta código (html, react, tailwind)
    Export {
        project_id: String,
        #[arg(long, default_value = "react")]
        format: String,
        #[arg(long)]
        frame_id: Option<String>,
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Importa arquivo .svg, .fig/.json (Figma), .pen ou .imhotep como novo projeto
    Import {
        file: PathBuf,
        #[arg(long)]
        name: Option<String>,
    },
    /// Salva um projeto como arquivo portátil .imhotep
    Save { project_id: String, out: PathBuf },
    /// Faz backup online verificado do SQLite
    Backup { dest: PathBuf },
}

pub fn run(data_dir: &Path, action: CliAction) -> Result<(), Box<dyn std::error::Error>> {
    let store = SqliteStore::open(data_dir)?;
    match action {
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
            let fmt = match format.to_lowercase().as_str() {
                "html" => CodeFormat::Html,
                "tailwind" => CodeFormat::Tailwind,
                _ => CodeFormat::React,
            };
            let code = export_code(&rec.document, fmt, frame_id.as_deref())?;
            if let Some(path) = out {
                fs::write(&path, code)?;
                println!("Exportado para {}", path.display());
            } else {
                println!("{code}");
            }
        }
        CliAction::Import { file, name } => {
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
                "imhotep" => load_imhotep(&file)?,
                "svg" => import_svg(&stem, &fs::read_to_string(&file)?)?,
                "pen" => import_pen_json(&stem, &fs::read_to_string(&file)?)?,
                _ => import_figma_json(&fs::read_to_string(&file)?)?,
            };
            if let Some(title) = name {
                doc.name = title;
            }
            let rec = store.create(&stem, Some(doc))?;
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
    }
    Ok(())
}
