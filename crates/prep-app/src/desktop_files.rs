//! File sul computer: scelta di un file con la finestra di sistema (Linux: portale XDG, che
//! funziona anche nel Flatpak, altrimenti zenity o kdialog; Windows: la finestra «Apri» di
//! sistema) e salvataggio in Download.

#[cfg(not(windows))]
use std::collections::HashMap;
use std::path::PathBuf;

/// Esito della finestra di scelta file: distingue l'annullamento esplicito dell'utente dalla
/// reale assenza di un selettore (portale/zenity/kdialog).
pub enum PickOutcome {
    Picked(PathBuf),
    Cancelled,
    #[cfg_attr(windows, allow(dead_code))]
    Unavailable,
}

/// Finestra «Apri file» di sistema; `None` se annullata o non disponibile.
pub fn pick_file() -> Option<PathBuf> {
    pick_file_titled("Aggiungi un file ai contenuti")
}

/// Come [`pick_file`], ma distingue `Cancelled` da `Unavailable`.
#[cfg(windows)]
pub fn pick_file_outcome(title: &str) -> PickOutcome {
    match rfd::FileDialog::new().set_title(title).pick_file() {
        Some(p) => PickOutcome::Picked(p),
        None => PickOutcome::Cancelled,
    }
}

/// Come [`pick_file`], ma distingue `Cancelled` da `Unavailable`.
#[cfg(not(windows))]
pub fn pick_file_outcome(title: &str) -> PickOutcome {
    match portal_choose_outcome(title, false) {
        PickOutcome::Unavailable => match command_outcome("zenity", &["--file-selection", &format!("--title={title}")])
        {
            PickOutcome::Unavailable => command_outcome("kdialog", &["--getopenfilename", "."]),
            other => other,
        },
        other => other,
    }
}

/// Come [`pick_file`], con il titolo della finestra.
pub fn pick_file_titled(title: &str) -> Option<PathBuf> {
    match pick_file_outcome(title) {
        PickOutcome::Picked(p) => Some(p),
        PickOutcome::Cancelled | PickOutcome::Unavailable => None,
    }
}

#[cfg(not(windows))]
fn command_outcome(cmd: &str, args: &[&str]) -> PickOutcome {
    let out = match std::process::Command::new(cmd).args(args).output() {
        Ok(o) => o,
        Err(_) => return PickOutcome::Unavailable,
    };
    let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if out.status.success() && !p.is_empty() {
        PickOutcome::Picked(PathBuf::from(p))
    } else {
        PickOutcome::Cancelled
    }
}

#[cfg(not(windows))]
fn command(cmd: &str, args: &[&str]) -> Option<PathBuf> {
    match command_outcome(cmd, args) {
        PickOutcome::Picked(p) => Some(p),
        _ => None,
    }
}

/// Come [`portal_choose_outcome`], per scegliere una cartella.
#[cfg(not(windows))]
fn portal_folder(title: &str) -> Option<PathBuf> {
    match portal_choose_outcome(title, true) {
        PickOutcome::Picked(p) => Some(p),
        _ => None,
    }
}

#[cfg(not(windows))]
fn portal_choose_outcome(title: &str, directory: bool) -> PickOutcome {
    use zbus::zvariant::{OwnedValue, Value};
    let Ok(conn) = zbus::blocking::Connection::session() else { return PickOutcome::Unavailable };
    let token = format!("tp{}", prep_core::p2p::random_id());
    let Some(uname) = conn.unique_name() else { return PickOutcome::Unavailable };
    let sender = uname.trim_start_matches(':').replace('.', "_");
    let request = format!("/org/freedesktop/portal/desktop/request/{sender}/{token}");
    // ci si iscrive al segnale prima della chiamata, così la risposta non si perde
    let Ok(rule) = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.portal.Desktop")
        .and_then(|b| b.interface("org.freedesktop.portal.Request"))
        .and_then(|b| b.member("Response"))
        .and_then(|b| b.path(request.as_str()))
        .map(|b| b.build())
    else {
        return PickOutcome::Unavailable;
    };
    let Ok(it) = zbus::blocking::MessageIterator::for_match_rule(rule, &conn, Some(4)) else {
        return PickOutcome::Unavailable;
    };
    let mut opts: HashMap<&str, Value> =
        HashMap::from([("handle_token", Value::from(token.as_str())), ("modal", Value::from(true))]);
    if directory {
        opts.insert("directory", Value::from(true));
    }
    if conn
        .call_method(
            Some("org.freedesktop.portal.Desktop"),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.FileChooser"),
            "OpenFile",
            &("", title, opts),
        )
        .is_err()
    {
        return PickOutcome::Unavailable;
    }
    for msg in it.flatten() {
        let Ok((code, results)) = msg.body().deserialize::<(u32, HashMap<String, OwnedValue>)>() else {
            continue;
        };
        if code != 0 {
            return PickOutcome::Cancelled;
        }
        let Some(uris_val) = results.get("uris").and_then(|v| v.try_clone().ok()) else {
            return PickOutcome::Cancelled;
        };
        let Ok(uris) = Vec::<String>::try_from(uris_val) else {
            return PickOutcome::Cancelled;
        };
        let Some(uri) = uris.into_iter().next() else {
            return PickOutcome::Cancelled;
        };
        return match uri.strip_prefix("file://") {
            Some(raw) => PickOutcome::Picked(PathBuf::from(decode(raw))),
            None => PickOutcome::Cancelled,
        };
    }
    PickOutcome::Cancelled
}

/// Decodifica percentuale di un percorso `file://`.
#[cfg_attr(windows, allow(dead_code))]
fn decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(hex) = s.get(i + 1..i + 3) {
                if let Ok(v) = u8::from_str_radix(hex, 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Cartella Download dell'utente (anche se spostata altrove).
#[cfg(windows)]
pub fn downloads_dirs() -> Vec<PathBuf> {
    crate::win::downloads_dir().into_iter().collect()
}

/// Cartella Download dell'utente (XDG), anche se ha un nome tradotto.
#[cfg(not(windows))]
pub fn downloads_dirs() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else { return Vec::new() };
    let mut dirs: Vec<PathBuf> = Vec::new();
    if let Some(d) = std::env::var_os("XDG_DOWNLOAD_DIR") {
        dirs.push(d.into());
    }
    // ~/.config/user-dirs.dirs: XDG_DOWNLOAD_DIR="$HOME/Scaricati"
    if let Ok(t) = std::fs::read_to_string(home.join(".config/user-dirs.dirs")) {
        for l in t.lines() {
            if let Some(v) = l.strip_prefix("XDG_DOWNLOAD_DIR=") {
                let v = v.trim().trim_matches('"').replace("$HOME", &home.to_string_lossy());
                dirs.push(v.into());
            }
        }
    }
    dirs.push(home.join("Downloads"));
    dirs.push(home.join("Scaricati"));
    dirs
}

fn sanitize_filename(name: &str) -> String {
    let base = std::path::Path::new(name).file_name().and_then(|s| s.to_str()).unwrap_or("file");
    // anche i caratteri vietati nei nomi di Windows
    let mut clean: String = base
        .chars()
        .filter(|c| !c.is_control() && !matches!(c, '/' | '\\' | '<' | '>' | ':' | '"' | '|' | '?' | '*'))
        .collect();
    while clean.contains("..") {
        clean = clean.replace("..", "_");
    }
    let clean = clean.trim_matches('.');
    if clean.is_empty() || clean.chars().all(|c| c == '_') {
        "file".to_string()
    } else {
        clean.to_string()
    }
}

/// Salva `bytes` nella cartella Download (senza sovrascrivere: aggiunge un numero).
pub fn save_to_downloads(name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    save_files(&[(name.to_string(), bytes.to_vec())]).map(|mut v| v.remove(0))
}

/// Salva i file nella cartella Download. Se lì non si può scrivere (il Flatpak installato
/// prima di questa versione la vede in sola lettura) o non c'è, si sceglie una cartella con la
/// finestra di sistema, una volta per tutti i file.
pub fn save_files(files: &[(String, Vec<u8>)]) -> Result<Vec<PathBuf>, String> {
    let first = downloads_dirs().into_iter().find(|d| d.is_dir());
    let err = match &first {
        Some(dir) => match save_in(dir, files) {
            Ok(v) => return Ok(v),
            Err(e) => e,
        },
        None => std::io::Error::new(std::io::ErrorKind::NotFound, "cartella Download non trovata"),
    };
    let blocked = matches!(
        err.kind(),
        std::io::ErrorKind::ReadOnlyFilesystem | std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::NotFound
    );
    if !blocked {
        return Err(err.to_string());
    }
    let dir = pick_folder("Scegli dove salvare")
        .ok_or_else(|| format!("non posso scrivere in Download ({err}) e non è stata scelta un'altra cartella"))?;
    save_in(&dir, files).map_err(|e| e.to_string())
}

#[cfg(windows)]
fn pick_folder(title: &str) -> Option<PathBuf> {
    rfd::FileDialog::new().set_title(title).pick_folder()
}

#[cfg(not(windows))]
fn pick_folder(title: &str) -> Option<PathBuf> {
    portal_folder(title)
        .or_else(|| command("zenity", &["--file-selection", "--directory", &format!("--title={title}")]))
}

fn save_in(dir: &std::path::Path, files: &[(String, Vec<u8>)]) -> std::io::Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    for (name, bytes) in files {
        let safe = sanitize_filename(name);
        let (stem, ext) = safe.split_once('.').unwrap_or((&safe, ""));
        let mut p = dir.join(&safe);
        let mut n = 2;
        // create_new: non si sovrascrive nulla e non si seguono collegamenti già presenti
        let file = loop {
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&p) {
                Ok(f) => break f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1000 => {
                    p = if ext.is_empty() {
                        dir.join(format!("{stem}-{n}"))
                    } else {
                        dir.join(format!("{stem}-{n}.{ext}"))
                    };
                    n += 1;
                }
                Err(e) => return Err(e),
            }
        };
        std::io::Write::write_all(&mut &file, bytes)?;
        out.push(p);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn decodes_uri_paths() {
        assert_eq!(super::decode("/home/a/Quiz%20nuovi.json"), "/home/a/Quiz nuovi.json");
        assert_eq!(super::decode("/x/caff%C3%A8.md"), "/x/caffè.md");
        assert_eq!(super::decode("/x/100%"), "/x/100%");
        assert_eq!(super::decode("/x/100%€"), "/x/100%€");
        assert_eq!(super::decode("/x/%à"), "/x/%à");
    }

    #[test]
    fn sanitizes_filenames() {
        assert_eq!(super::sanitize_filename("../../.bashrc"), "bashrc");
        assert_eq!(super::sanitize_filename("a/b/..c.json"), "_c.json");
        assert_eq!(super::sanitize_filename("..."), "file");
        assert_eq!(super::sanitize_filename("esame.json.gz"), "esame.json.gz");
        assert_eq!(super::sanitize_filename("prova: 1° appello?.json"), "prova 1° appello.json");
    }
}
