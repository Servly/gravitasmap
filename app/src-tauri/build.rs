fn main() {
    sounds();
    tauri_build::build()
}

/// Local Instance's warning sounds (sounds/*.wav) become a table in the program (warnsound.rs). That folder is not in the public repository (the
/// sounds' licence does not let them be given away as files): without it the table is empty, the app builds all the same and has no sound.
fn sounds() {
    println!("cargo:rerun-if-changed=sounds");
    let dir = std::path::Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join("sounds");
    let mut files: Vec<std::path::PathBuf> = std::fs::read_dir(&dir).map(|d| d.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.extension().is_some_and(|x| x == "wav")).collect()).unwrap_or_default();
    files.sort();
    let mut out = String::from("/// (id, WAV file), in the files' order: the id is the file name after its number\npub static SOUNDS: &[(&str, &[u8])] = &[\n");
    for p in &files {
        let stem = p.file_stem().unwrap().to_string_lossy().to_string();
        let id = stem.split_once('_').map_or(stem.as_str(), |x| x.1);
        out += &format!("    ({:?}, include_bytes!({:?})),\n", id, p.display().to_string());
    }
    out += "];\n";
    std::fs::write(std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("sounds.rs"), out).unwrap();
}
