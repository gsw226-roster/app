use std::path::Path;

/// Embeds `../crew/*.md` (crew definitions) as `(file stem, bytes)` pairs. A missing or empty
/// folder embeds nothing, so the app still builds before the definitions exist.
fn embed_crew() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../crew");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map(|rd| rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "md")).collect())
        .unwrap_or_default();
    files.sort();
    let mut out = String::from("pub const FILES: &[(&str, &[u8])] = &[\n");
    for p in files {
        let Some(stem) = p.file_stem().and_then(|s| s.to_str()) else { continue };
        out.push_str(&format!("    ({stem:?}, include_bytes!({:?})),\n", p.display().to_string()));
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").unwrap()).join("crew_files.rs");
    std::fs::write(dest, out).unwrap();
}

fn main() {
    embed_crew();
    // The icons are compiled into the binary (tray icon, Windows exe resource); without this a
    // changed icon file alone does not rebuild them.
    println!("cargo:rerun-if-changed=icons");
    tauri_build::build()
}
