//! Aggiornamento della versione Flatpak: dopo la verifica SHA-256 del bundle scaricato lo si
//! installa sul sistema con `flatpak install --bundle` (tramite `flatpak-spawn --host`, permesso
//! `org.freedesktop.Flatpak`) e l'app si riavvia da sola. Senza quel permesso (installazioni
//! vecchie) il bundle si apre con il gestore di software di sistema e si conferma lì.

use std::path::Path;
use std::process::Command;

/// L'app gira dentro un Flatpak?
pub fn inside() -> bool {
    std::env::var_os("FLATPAK_ID").is_some() || Path::new("/.flatpak-info").exists()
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
    let id = std::env::var("FLATPAK_ID").unwrap_or_else(|_| "io.github.nernerone.TremendousPreparator".into());
    // senza accesso al sistema: il gestore di software
    if host(&["true"]).is_err() {
        Command::new("xdg-open").arg(bundle).spawn().map_err(|e| format!("impossibile aprire l'aggiornamento: {e}"))?;
        return Ok(false);
    }
    // stessa installazione di adesso: per utente o di sistema
    let loc = host(&["flatpak", "info", "--show-location", &id]).unwrap_or_default();
    let home = std::env::var("HOME").unwrap_or_default();
    let user = !home.is_empty() && loc.trim().starts_with(&home);
    let path = bundle.to_string_lossy();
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
            return Err(install_error(&e, user));
        }
    }
    // riavvio: la nuova versione parte un attimo dopo che questa si è chiusa
    Command::new("flatpak-spawn")
        .args(["--host", "sh", "-c", "sleep 1; exec flatpak run \"$1\"", "sh", &id])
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
