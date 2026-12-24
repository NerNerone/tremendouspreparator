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
    // i font si incorporano nella UI solo per il browser: altrove li porta già lib.rs (SLINT_FONT_PATH)
    let web = std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() == Ok("wasm32");
    let caratteri = if web { "ui/caratteri/web" } else { "ui/caratteri/nativi" };
    let config = slint_build::CompilerConfiguration::new()
        .with_include_paths(vec![Path::new(&std::env::var("CARGO_MANIFEST_DIR").unwrap()).join(caratteri)])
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
    // formulari per unità (markdown, letti come i libri)
    walk(&content.join("formulari"), &["md"], &mut files);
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

    windows_resource(&repo, &version);
}

/// Windows: icona e informazioni di versione dell'eseguibile (Proprietà › Dettagli), con il
/// compilatore di risorse di MinGW (`x86_64-w64-mingw32-windres`, o quello in `WINDRES`). Senza,
/// l'eseguibile resta senza icona ma si compila lo stesso.
fn windows_resource(repo: &Path, version: &str) {
    println!("cargo:rerun-if-env-changed=WINDRES");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || std::env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu")
    {
        return;
    }
    let ico = repo.join("windows").join("app.ico");
    println!("cargo:rerun-if-changed={}", ico.display());
    let nums: Vec<u16> = std::env::var("CARGO_PKG_VERSION")
        .unwrap_or_default()
        .split(['.', '-', '+'])
        .take(3)
        .map(|p| p.parse().unwrap_or(0))
        .collect();
    let (a, b, c) =
        (nums.first().copied().unwrap_or(0), nums.get(1).copied().unwrap_or(0), nums.get(2).copied().unwrap_or(0));
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\"\"");
    let rc = format!(
        r#"1 ICON "{ico}"
1 VERSIONINFO
FILEVERSION {a},{b},{c},0
PRODUCTVERSION {a},{b},{c},0
FILEOS 0x40004
FILETYPE 0x1
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "041004B0"
    BEGIN
      VALUE "CompanyName", "NerNerone"
      VALUE "FileDescription", "Tremendous Preparator"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "TremendousPreparator"
      VALUE "OriginalFilename", "TremendousPreparator.exe"
      VALUE "ProductName", "Tremendous Preparator"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x410, 1200
  END
END
"#,
        ico = esc(&ico.to_string_lossy()),
        version = esc(version),
    );
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let rc_path = out.join("app.rc");
    let obj = out.join("app-res.o");
    std::fs::write(&rc_path, rc).unwrap();
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
    let ok = std::process::Command::new(&windres)
        .args(["-O", "coff", "-c", "65001", "-i"])
        .arg(&rc_path)
        .arg("-o")
        .arg(&obj)
        .status()
        .is_ok_and(|s| s.success());
    if ok {
        println!("cargo:rustc-link-arg-bin=prepapp-desktop={}", obj.display());
    } else {
        println!("cargo:warning=risorse Windows non compilate ({windres} mancante): eseguibile senza icona");
    }
}
