use imhotep_core::Document;
use imhotep_export::{export_code, CodeFormat};
use std::{fs, path::Path};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input: serde_json::Value =
        serde_json::from_str(include_str!("../../../examples/fiscal/notas.imhotep"))?;
    let doc: Document = serde_json::from_value(input["document"].clone())?;
    let output = std::env::args().nth(1).ok_or("Informe a pasta de saída")?;
    let path = Path::new(&output);
    fs::create_dir_all(path)?;
    for (fmt, file) in [
        (CodeFormat::SwiftLayers, "Design.swift"),
        (CodeFormat::FlutterLayers, "design.dart"),
        (CodeFormat::VueLayers, "Design.vue"),
        (CodeFormat::SvelteLayers, "Design.svelte"),
        (CodeFormat::NativeLayers, "Design.tsx"),
    ] {
        let source = export_code(&doc, fmt, Some("fiscal"))?;
        assert!(source.contains("ContSantos"));
        fs::write(path.join(file), source)?;
    }
    Ok(())
}
