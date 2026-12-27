use std::{
    path::{Path, PathBuf},
    process::Command,
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn root() -> Result<PathBuf> {
    Ok(std::env::current_exe()?
        .parent()
        .ok_or("Pasta ausente")?
        .to_owned())
}
fn version(root: &Path) -> Result<Option<String>> {
    let marker = root.join("versions/current");
    if !marker.exists() {
        return Ok(None);
    }
    let tag = std::fs::read_to_string(marker)?;
    let parts: Vec<_> = tag
        .strip_prefix('v')
        .unwrap_or_default()
        .split('.')
        .collect();
    if parts.len() != 3 || parts.iter().any(|n| n.parse::<u32>().is_err()) {
        return Err("Versão inválida. Execute rollback.".into());
    }
    Ok(Some(tag))
}
pub fn install(data: &Path, rollback: bool) -> Result<()> {
    let mut root = root()?;
    if let Some(versions) = root
        .parent()
        .filter(|p| p.file_name().is_some_and(|s| s == "versions"))
    {
        if let Some(base) = versions.parent() {
            if version(base)?.as_deref() == root.file_name().and_then(|s| s.to_str()) {
                root = base.to_owned()
            }
        }
    }
    let engine = root.join("engine");
    if rollback {
        let marker = root.join("versions/current");
        if marker.is_file() {
            std::fs::remove_file(marker)?
        }
        println!("Instalação base ativa. Os projetos foram preservados.");
        return Ok(());
    }
    if engine.join("installed").exists() {
        return Err("Atualize este pacote pelo gerenciador do sistema.".into());
    }
    let tag = version(&root)?.unwrap_or_else(|| format!("v{}", env!("CARGO_PKG_VERSION")));
    let status = Command::new(engine.join(if cfg!(windows) { "bun.exe" } else { "bun" }))
        .arg("--no-env-file")
        .arg(engine.join("scripts/update.mjs"))
        .arg(data)
        .arg(&tag[1..])
        .arg("--install")
        .status()?;
    if !status.success() {
        return Err("Atualização não aplicada".into());
    }
    Ok(())
}
pub fn launch(data: &Path) -> Result<()> {
    let root = root()?;
    let tag = match version(&root) {
        Ok(Some(tag)) => tag,
        Ok(None) => return Ok(()),
        Err(e) => {
            eprintln!("Atualização ignorada, iniciando a versão base: {e}");
            return Ok(());
        }
    };
    let folder = root.join("versions").join(tag);
    let exe = folder.join(if cfg!(windows) {
        "Imhotep.exe"
    } else {
        "imhotep"
    });
    if !exe.is_file()
        || !folder.join("engine/scripts/studio-http.mjs").is_file()
        || !folder
            .join(if cfg!(windows) {
                "engine/bun.exe"
            } else {
                "engine/bun"
            })
            .is_file()
    {
        eprintln!(
            "Pacote incompleto. Iniciando versão base. Use rollback para desativar a atualização."
        );
        return Ok(());
    }
    let mut command = Command::new(exe);
    command
        .args(std::env::args_os().skip(1))
        .env("IMHOTEP_DATA_DIR", data);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        Err(command.exec().into())
    }
    #[cfg(not(unix))]
    {
        std::process::exit(command.status()?.code().unwrap_or(1))
    }
}
