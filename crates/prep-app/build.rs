//! Compila la UI Slint (stile material). Se nella radice del progetto c'è una cartella
//! `content/` (e `books/`), la include nell'app come esame predefinito: serve a chi vuole
//! distribuire una build con contenuti propri; la build pubblica non ne ha.
use std::fmt::Write;
use std::path::{Path, PathBuf};

fn walk(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, exts, out);
            } else if p.extension().is_some_and(|x| exts.iter().any(|e| x == *e)) {
                out.push(p);
            }
        }
    }
}

fn main() {
    let config = slint_build::CompilerConfiguration::new()
        .with_style("material".into())
        .embed_resources(slint_build::EmbedResourcesKind::EmbedFiles);
    slint_build::compile_with_config("ui/app.slint", config).expect("compilazione UI");

    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let repo = manifest.parent().unwrap().parent().unwrap().to_path_buf();
    let content = repo.join("content");
    println!("cargo:rerun-if-changed={}", content.display());
    let mut files = Vec::new();
    walk(&content, &["json"], &mut files);
    files.sort();
    let mut src = String::from("pub static BUNDLED: &[(&str, &str)] = &[\n");
    for f in files {
        println!("cargo:rerun-if-changed={}", f.display());
        let rel = f.strip_prefix(&repo).unwrap().to_string_lossy().replace('\\', "/");
        writeln!(src, "    ({:?}, include_str!({:?})),", rel, f.display().to_string()).unwrap();
    }
    src.push_str("];\n");

    // libri (markdown + formule SVG): l'app funziona anche senza sincronizzazione
    let books = repo.join("books");
    println!("cargo:rerun-if-changed={}", books.display());
    let mut files = Vec::new();
    walk(&books, &["md", "svg"], &mut files);
    files.sort();
    src.push_str("pub static BUNDLED_BOOKS: &[(&str, &[u8])] = &[\n");
    for f in files {
        let rel = f.strip_prefix(&repo).unwrap().to_string_lossy().replace('\\', "/");
        writeln!(src, "    ({:?}, include_bytes!({:?})),", rel, f.display().to_string()).unwrap();
    }
    src.push_str("];\n");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap()).join("bundled.rs");
    std::fs::write(out, src).unwrap();

    // versione mostrata e scritta nelle sessioni: quella di Cargo.toml, più l'identificativo della
    // build se la CI lo passa (anteprime). Senza APP_BUILD la build è uguale da chiunque venga fatta.
    let pkg = std::env::var("CARGO_PKG_VERSION").unwrap_or_default();
    let version = match std::env::var("APP_BUILD") {
        Ok(b) if !b.trim().is_empty() => format!("{pkg}+{}", b.trim()),
        _ => pkg,
    };
    println!("cargo:rerun-if-env-changed=APP_BUILD");
    // aggiornamenti dall'app solo negli APK pubblicati su GitHub (non nelle build di F-Droid)
    println!("cargo:rerun-if-env-changed=TP_UPDATES");
    println!("cargo:rustc-env=TP_UPDATES={}", std::env::var("TP_UPDATES").unwrap_or_default());
    // chiave pubblica BIP-340 Schnorr (64 hex) per verificare UPDATE_MANIFEST.json/.sig
    println!("cargo:rerun-if-env-changed=TP_UPDATE_PUBKEY");
    println!("cargo:rustc-env=TP_UPDATE_PUBKEY={}", std::env::var("TP_UPDATE_PUBKEY").unwrap_or_default());
    println!("cargo:rustc-env=APP_VERSION={version}");

    // commit da cui viene la build e la sua data (per la diagnostica): uguali per chiunque
    // compili lo stesso commit; vuoti senza git (allora vale il SHA della CI, se c'è)
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&repo)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let commit = git(&["rev-parse", "--short=7", "HEAD"])
        .or_else(|| std::env::var("GITHUB_SHA").ok().map(|s| s.chars().take(7).collect()))
        .unwrap_or_default();
    let date = git(&["log", "-1", "--format=%cd", "--date=format:%d/%m/%Y %H:%M"]).unwrap_or_default();
    println!("cargo:rustc-env=APP_COMMIT={commit}");
    println!("cargo:rustc-env=APP_COMMIT_DATE={date}");
    println!("cargo:rerun-if-env-changed=GITHUB_SHA");
    let gitdir = repo.join(".git");
    for f in ["HEAD", "packed-refs"] {
        println!("cargo:rerun-if-changed={}", gitdir.join(f).display());
    }
    if let Some(r) = std::fs::read_to_string(gitdir.join("HEAD"))
        .ok()
        .and_then(|h| h.strip_prefix("ref: ").map(|r| r.trim().to_string()))
    {
        println!("cargo:rerun-if-changed={}", gitdir.join(r).display());
    }
}
