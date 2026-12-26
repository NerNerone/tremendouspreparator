//! Aggiornamento della versione Flatpak: dopo la verifica della firma crittografica e dello
//! SHA-256 del bundle scaricato, ne verifica l'intestazione GVariant (`app-id`, architettura e
//! permessi nella allowlist) e poi lo installa con `flatpak install --bundle` (tramite
//! `flatpak-spawn --host`, permesso `org.freedesktop.Flatpak`) riavviando l'app. Senza quel
//! permesso il bundle si apre con il gestore di software di sistema e si conferma lì.

use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::process::Command;

const APP_ID: &str = "io.github.nernerone.TremendousPreparator";
const BUNDLE_MAGIC: u32 = 0xe589_0001;
const ALLOWED_RUNTIME_REPO: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";
const MAX_SMALL_ENTRY: u64 = 256 * 1024;
const MAX_HEADER_ENTRIES: usize = 4096;

/// L'app gira dentro un Flatpak?
pub fn inside() -> bool {
    std::env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists()
}

fn off_size(len: u64) -> usize {
    if len <= 0xff {
        1
    } else if len <= 0xffff {
        2
    } else if len <= 0xffff_ffff {
        4
    } else {
        8
    }
}

fn read_le_off(bytes: &[u8]) -> u64 {
    let mut v = 0u64;
    for (i, &b) in bytes.iter().enumerate() {
        v |= (b as u64) << (i * 8);
    }
    v
}

fn align8(x: u64) -> u64 {
    (x + 7) & !7
}

fn read_exact_at<R: Read + Seek>(r: &mut R, pos: u64, len: usize) -> Result<Vec<u8>, String> {
    r.seek(SeekFrom::Start(pos)).map_err(|e| format!("lettura bundle non riuscita: {e}"))?;
    let mut buf = vec![0u8; len];
    r.read_exact(&mut buf).map_err(|e| format!("bundle troncato: {e}"))?;
    Ok(buf)
}

/// Verifica l'intestazione GVariant del bundle `.flatpak` (superblocco static-delta OSTree)
/// senza caricarne in RAM il payload: controlla magic, `ref`, `metadata` (app-id e permessi)
/// e `runtime-repo`.
pub(crate) fn verify_bundle_reader<R: Read + Seek>(
    r: &mut R,
    file_len: u64,
    expected_arch: &str,
) -> Result<(), String> {
    if file_len < 16 {
        return Err("bundle Flatpak non valido (troppo corto)".into());
    }
    let w = off_size(file_len);
    let tail = read_exact_at(r, file_len - w as u64, w)?;
    let hdr_end = read_le_off(&tail);
    if hdr_end < 16 || hdr_end > file_len.saturating_sub(w as u64) {
        return Err("intestazione GVariant del bundle Flatpak non valida".into());
    }
    let hw = off_size(hdr_end);
    let last_bytes = read_exact_at(r, hdr_end - hw as u64, hw)?;
    let last_end = read_le_off(&last_bytes);
    if last_end == 0 || last_end > hdr_end || !(hdr_end - last_end).is_multiple_of(hw as u64) {
        return Err("tabella offset del bundle Flatpak non valida".into());
    }
    let n = ((hdr_end - last_end) / hw as u64) as usize;
    if n == 0 || n > MAX_HEADER_ENTRIES {
        return Err("numero di voci nell'intestazione Flatpak fuori limite".into());
    }
    let off_table = read_exact_at(r, last_end, n * hw)?;
    let mut magic_ok = false;
    let mut bundle_ref: Option<String> = None;
    let mut metadata: Option<String> = None;
    let mut pos = 0u64;
    for i in 0..n {
        let end = read_le_off(&off_table[i * hw..(i + 1) * hw]);
        if end < pos || end > last_end {
            return Err("offset GVariant fuori intervallo nel bundle Flatpak".into());
        }
        let elen = end - pos;
        if elen > MAX_SMALL_ENTRY {
            // Voce grande (es. delta payload): controlla comunque che la chiave non sia una di quelle sensibili
            let probe = read_exact_at(r, pos, 16)?;
            if probe.starts_with(b"metadata\0")
                || probe.starts_with(b"ref\0")
                || probe.starts_with(b"flatpak\0")
                || probe.starts_with(b"runtime-repo\0")
                || probe.starts_with(b"origin\0")
                || probe.starts_with(b"repo-url\0")
            {
                return Err("voce di intestazione Flatpak troppo grande".into());
            }
            pos = align8(end);
            continue;
        }
        let entry = read_exact_at(r, pos, elen as usize)?;
        pos = align8(end);
        let ew = off_size(elen);
        if entry.len() <= ew {
            return Err("voce GVariant malformata nel bundle Flatpak".into());
        }
        let key_end = read_le_off(&entry[entry.len() - ew..]) as usize;
        if key_end == 0 || key_end > entry.len() - ew || entry[key_end - 1] != 0 {
            return Err("chiave GVariant non valida nel bundle Flatpak".into());
        }
        let key = std::str::from_utf8(&entry[..key_end - 1])
            .map_err(|_| "chiave GVariant non UTF-8 nel bundle Flatpak".to_string())?;
        let val_start = align8(key_end as u64) as usize;
        if val_start >= entry.len() - ew {
            return Err("valore GVariant mancante nel bundle Flatpak".into());
        }
        let val_bytes = &entry[val_start..entry.len() - ew];
        let Some(nul) = val_bytes.iter().rposition(|&b| b == 0) else {
            return Err("variante GVariant priva di firma di tipo".into());
        };
        let sig = &val_bytes[nul + 1..];
        let payload = &val_bytes[..nul];
        let as_str = || -> Result<String, String> {
            if sig != b"s" || payload.last() != Some(&0) {
                return Err(format!("tipo GVariant inatteso per {key}"));
            }
            std::str::from_utf8(&payload[..payload.len() - 1])
                .map(str::to_string)
                .map_err(|_| format!("stringa non UTF-8 per {key}"))
        };
        match key {
            "flatpak" => {
                if sig != b"u" || payload.len() != 4 {
                    return Err("magic Flatpak non valido".into());
                }
                let v = u32::from_le_bytes([payload[0], payload[1], payload[2], payload[3]]);
                if v != BUNDLE_MAGIC {
                    return Err("magic Flatpak non riconosciuto".into());
                }
                magic_ok = true;
            }
            "ref" => {
                if bundle_ref.replace(as_str()?).is_some() {
                    return Err("voce ref duplicata nel bundle Flatpak".into());
                }
            }
            "metadata" => {
                if metadata.replace(as_str()?).is_some() {
                    return Err("voce metadata duplicata nel bundle Flatpak".into());
                }
            }
            "runtime-repo" => {
                let rr = as_str()?;
                if !rr.is_empty() && rr != ALLOWED_RUNTIME_REPO {
                    return Err(format!("runtime-repo non consentito nel bundle: {rr}"));
                }
            }
            "origin" | "repo-url" => {
                let u = as_str()?;
                if !u.is_empty() {
                    return Err(format!("remote esterno non consentito nel bundle ({key})"));
                }
            }
            _ => {}
        }
    }
    if !magic_ok {
        return Err("file non riconosciuto come bundle Flatpak".into());
    }
    let rref = bundle_ref.ok_or_else(|| "ref assente nel bundle Flatpak".to_string())?;
    let parts: Vec<&str> = rref.split('/').collect();
    if parts.len() != 4 || parts[0] != "app" || parts[1] != APP_ID || parts[2] != expected_arch {
        return Err(format!("bundle Flatpak non corrispondente a questa app/architettura ({rref})"));
    }
    let meta = metadata.ok_or_else(|| "metadata assente nel bundle Flatpak".to_string())?;
    verify_metadata_ini(&meta)
}

pub(crate) fn verify_metadata_ini(meta: &str) -> Result<(), String> {
    let mut section = String::new();
    let mut app_name: Option<String> = None;
    for raw in meta.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_string();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match section.as_str() {
            "Application" => {
                if k == "name" {
                    app_name = Some(v.to_string());
                }
            }
            "Context" => match k {
                "filesystems" => {
                    for item in v.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                        let ok = matches!(
                            item,
                            "xdg-download"
                                | "xdg-download:ro"
                                | "xdg-download:rw"
                                | "xdg-config/autostart:create"
                                | "xdg-config/autostart"
                        );
                        if !ok {
                            return Err(format!("permesso filesystem non autorizzato nel bundle: {item}"));
                        }
                    }
                }
                "sockets" => {
                    for item in v.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                        if !matches!(item, "wayland" | "fallback-x11" | "x11") {
                            return Err(format!("permesso socket non autorizzato nel bundle: {item}"));
                        }
                    }
                }
                "devices" => {
                    for item in v.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                        if item != "dri" {
                            return Err(format!("permesso device non autorizzato nel bundle: {item}"));
                        }
                    }
                }
                "shared" => {
                    for item in v.split(';').map(str::trim).filter(|s| !s.is_empty()) {
                        if !matches!(item, "network" | "ipc") {
                            return Err(format!("permesso shared non autorizzato nel bundle: {item}"));
                        }
                    }
                }
                other => {
                    return Err(format!("chiave Context non autorizzata nel bundle: {other}={v}"));
                }
            },
            "Environment" => {
                return Err(format!("variabile d'ambiente non autorizzata nel bundle: {k}={v}"));
            }
            "Session Bus Policy" => {
                let ok =
                    matches!((k, v), ("org.freedesktop.Notifications", "talk") | ("org.freedesktop.Flatpak", "talk"));
                if !ok {
                    return Err(format!("permesso Session Bus non autorizzato nel bundle: {k}={v}"));
                }
            }
            "System Bus Policy" => {
                return Err(format!("permesso System Bus non autorizzato nel bundle: {k}={v}"));
            }
            _ => {}
        }
    }
    if app_name.as_deref() != Some(APP_ID) {
        return Err(format!("app-id nei metadata non corrispondente ({:?})", app_name));
    }
    Ok(())
}

pub fn verify_bundle(bundle: &Path) -> Result<(), String> {
    let mut f = std::fs::File::open(bundle).map_err(|e| format!("apertura bundle non riuscita: {e}"))?;
    let len = f.metadata().map_err(|e| format!("lettura dimensione bundle non riuscita: {e}"))?.len();
    verify_bundle_reader(&mut f, len, std::env::consts::ARCH)
}

fn host(args: &[&str]) -> Result<String, String> {
    let out = Command::new("flatpak-spawn")
        .arg("--host")
        .args(args)
        .output()
        .map_err(|e| format!("flatpak-spawn non disponibile: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// Installa il bundle e riavvia l'app: `Ok(true)` se l'app sta per riavviarsi (il chiamante
/// esce), `Ok(false)` se il bundle è stato aperto nel gestore di software (conferma lì).
pub fn install_and_restart(bundle: &Path) -> Result<bool, String> {
    if let Ok(fid) = std::env::var("FLATPAK_ID") {
        if !fid.is_empty() && fid != APP_ID {
            return Err("FLATPAK_ID non corrisponde a questa app".into());
        }
    }
    // verifica app-id, architettura e permessi del bundle prima di invocarne l'installazione
    verify_bundle(bundle)?;
    let path = bundle.to_string_lossy();
    if path.starts_with('-') {
        return Err("percorso bundle non valido".into());
    }
    // senza accesso al sistema: il gestore di software
    if host(&["true"]).is_err() {
        Command::new("xdg-open").arg(bundle).spawn().map_err(|e| format!("impossibile aprire l'aggiornamento: {e}"))?;
        return Ok(false);
    }
    // stessa installazione di adesso: per utente o di sistema
    let loc = host(&["flatpak", "info", "--show-location", APP_ID]).unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let user = !home.is_empty() && loc.trim().starts_with(&home);
    // Di sistema serve la password (polkit): niente --noninteractive, che la vieterebbe e
    // farebbe fallire l'installazione («not allowed for user»); -y risponde sì al resto.
    let mut args = vec!["flatpak", "install", if user { "--user" } else { "--system" }, "-y"];
    if user {
        args.push("--noninteractive");
    }
    args.extend(["--bundle", &path]);
    if let Err(e) = host(&args) {
        // stesso commit già installato (aggiornamento ripetuto): non è un errore
        if !e.contains("already installed") {
            let refused = e.contains("not allowed") || e.contains("Not authorized") || e.contains("authentication");
            if user || !refused {
                return Err(install_error(&e, user));
            }
            // installazione di sistema rifiutata (dalla sandbox polkit spesso non può chiedere la
            // password): l'aggiornamento va nell'installazione dell'utente, che non la chiede e che
            // `flatpak run` preferisce; da lì in poi gli aggiornamenti vanno sempre lì. Il runtime,
            // se manca, arriva da Flathub (il bundle porta --runtime-repo)
            let retry = ["flatpak", "install", "--user", "-y", "--noninteractive", "--bundle", &path];
            if let Err(e2) = host(&retry) {
                if !e2.contains("already installed") {
                    return Err(install_error(&e2, true));
                }
            }
        }
    }
    // riavvio: la nuova versione parte un attimo dopo che questa si è chiusa
    Command::new("flatpak-spawn")
        .args(["--host", "sh", "-c", "sleep 1; exec flatpak run \"$1\"", "sh", APP_ID])
        .spawn()
        .map_err(|e| format!("riavvio non riuscito: {e}"))?;
    Ok(true)
}

/// Messaggio comprensibile per un'installazione non riuscita, con il testo di flatpak.
fn install_error(e: &str, user: bool) -> String {
    let e = e.lines().rfind(|l| !l.trim().is_empty()).unwrap_or(e).trim();
    if !user && (e.contains("not allowed") || e.contains("Not authorized") || e.contains("authentication")) {
        format!(
            "installazione non autorizzata: l'app è installata per tutto il sistema e serve la password \
             di amministratore ({e}). In alternativa, da terminale: flatpak install --system --bundle \
             con il file scaricato"
        )
    } else {
        format!("installazione non riuscita: {e}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn build_gvariant_dict(entries: &[(&str, &[u8], &str)]) -> Vec<u8> {
        let mut dict = Vec::new();
        let mut ends = Vec::new();
        for (k, val, sig) in entries {
            while dict.len() % 8 != 0 {
                dict.push(0);
            }
            let start = dict.len();
            let mut e = Vec::new();
            e.extend_from_slice(k.as_bytes());
            e.push(0);
            let key_end = e.len();
            while e.len() % 8 != 0 {
                e.push(0);
            }
            e.extend_from_slice(val);
            e.push(0);
            e.extend_from_slice(sig.as_bytes());
            let w = off_size((e.len() + 1) as u64);
            let w = off_size((e.len() + w) as u64);
            e.extend_from_slice(&(key_end as u64).to_le_bytes()[..w]);
            dict.extend_from_slice(&e);
            ends.push(start + e.len());
        }
        let w = off_size((dict.len() + ends.len() * 4) as u64);
        let w = off_size((dict.len() + ends.len() * w) as u64);
        for end in ends {
            dict.extend_from_slice(&(end as u64).to_le_bytes()[..w]);
        }
        dict
    }

    fn build_test_bundle(rref: &str, meta: &str) -> Vec<u8> {
        let mut rref_z = rref.as_bytes().to_vec();
        rref_z.push(0);
        let mut meta_z = meta.as_bytes().to_vec();
        meta_z.push(0);
        let magic = BUNDLE_MAGIC.to_le_bytes();
        let hdr = build_gvariant_dict(&[("flatpak", &magic, "u"), ("ref", &rref_z, "s"), ("metadata", &meta_z, "s")]);
        let mut file = hdr.clone();
        file.extend_from_slice(&[0u8; 32]); // payload fittizio
        let w = off_size((file.len() + 4) as u64);
        let w = off_size((file.len() + w) as u64);
        file.extend_from_slice(&(hdr.len() as u64).to_le_bytes()[..w]);
        file
    }

    const GOOD_META: &str = "\
[Application]
name=io.github.nernerone.TremendousPreparator
runtime=org.freedesktop.Platform/x86_64/25.08
command=tremendous-preparator

[Context]
shared=network;ipc;
sockets=wayland;fallback-x11;
devices=dri;
filesystems=xdg-download;xdg-config/autostart:create;

[Session Bus Policy]
org.freedesktop.Notifications=talk
org.freedesktop.Flatpak=talk
";

    #[test]
    fn bundle_verifier_accepts_valid_and_rejects_foreign_or_escalated() {
        let good = build_test_bundle("app/io.github.nernerone.TremendousPreparator/x86_64/master", GOOD_META);
        verify_bundle_reader(&mut Cursor::new(&good), good.len() as u64, "x86_64").unwrap();

        // architettura diversa rifiutata
        assert!(verify_bundle_reader(&mut Cursor::new(&good), good.len() as u64, "aarch64").is_err());

        // app-id estraneo rifiutato
        let foreign =
            build_test_bundle("app/com.evil.Spyware/x86_64/master", &GOOD_META.replace(APP_ID, "com.evil.Spyware"));
        assert!(verify_bundle_reader(&mut Cursor::new(&foreign), foreign.len() as u64, "x86_64").is_err());

        // escalation filesystem=host rifiutata
        let host_fs = GOOD_META.replace("xdg-download;", "host;xdg-download;");
        let esc = build_test_bundle("app/io.github.nernerone.TremendousPreparator/x86_64/master", &host_fs);
        assert!(verify_bundle_reader(&mut Cursor::new(&esc), esc.len() as u64, "x86_64").is_err());

        // escalation D-Bus system bus rifiutata
        let sys_bus = format!("{GOOD_META}\n[System Bus Policy]\norg.freedesktop.Accounts=talk\n");
        let esc2 = build_test_bundle("app/io.github.nernerone.TremendousPreparator/x86_64/master", &sys_bus);
        assert!(verify_bundle_reader(&mut Cursor::new(&esc2), esc2.len() as u64, "x86_64").is_err());

        // chiavi Context non autorizzate (features=devel) ed Environment (LD_PRELOAD) rifiutate
        let feat = GOOD_META.replace("shared=network;ipc;\n", "shared=network;ipc;\nfeatures=devel;\n");
        let esc3 = build_test_bundle("app/io.github.nernerone.TremendousPreparator/x86_64/master", &feat);
        assert!(verify_bundle_reader(&mut Cursor::new(&esc3), esc3.len() as u64, "x86_64").is_err());
        let env_meta = format!("{GOOD_META}\n[Environment]\nLD_PRELOAD=/tmp/x.so\n");
        let esc4 = build_test_bundle("app/io.github.nernerone.TremendousPreparator/x86_64/master", &env_meta);
        assert!(verify_bundle_reader(&mut Cursor::new(&esc4), esc4.len() as u64, "x86_64").is_err());
    }
}
