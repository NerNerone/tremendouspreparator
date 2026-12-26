//! Promemoria giornaliero sul computer (Linux, Flatpak o binario; Windows).
//!
//! `tremendous-preparator --promemoria` è un processo leggero senza finestra: ogni minuto rilegge
//! `reminder.json` (scritto dall'app) e all'orario scelto invia una notifica (Linux:
//! `org.freedesktop.Notifications`; Windows: notifica toast); cliccandola si apre l'app. Lo avvia
//! l'app e resta attivo fino alla fine della sessione (nessun avvio automatico all'accesso: sul
//! computer non serve). Una sola istanza alla volta (Linux: socket come lucchetto; Windows: mutex
//! con nome).

use chrono::Local;
use prep_core::reminder::ReminderState;
#[cfg(not(windows))]
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

#[cfg(not(windows))]
const APP_ID: &str = "io.github.nernerone.TremendousPreparator";

#[cfg(not(windows))]
fn in_flatpak() -> bool {
    std::env::var_os("FLATPAK_ID").is_some()
}

#[cfg(windows)]
fn autostart_file() -> Option<PathBuf> {
    None
}

#[cfg(not(windows))]
fn autostart_file() -> Option<PathBuf> {
    // in Flatpak XDG_CONFIG_HOME punta dentro ~/.var/app: serve la cartella reale dell'host
    let base = if in_flatpak() {
        PathBuf::from(std::env::var_os("HOME")?).join(".config")
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?
    };
    Some(base.join("autostart").join(format!("{APP_ID}.promemoria.desktop")))
}

/// Avvia il processo degli avvisi (se la lista è vuota non mostra niente) e toglie l'avvio
/// automatico all'accesso delle versioni precedenti.
pub fn start() {
    if std::env::var_os("PREP_DEMO").is_some() {
        return;
    }
    if let Some(f) = autostart_file() {
        let _ = std::fs::remove_file(&f);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Ok(mut child) = Command::new(exe).arg("--promemoria").stdin(Stdio::null()).stdout(Stdio::null()).spawn()
        {
            // se un'altra istanza è già attiva il figlio esce subito: evita lo zombie
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}

fn lock_name(data_dir: &Path) -> String {
    use sha2::{Digest, Sha256};
    #[cfg(unix)]
    let uid = {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0)
    };
    // Windows: il mutex «Local\» vale già solo per la sessione dell'utente
    #[cfg(not(unix))]
    let uid = 0u32;
    let mut h = Sha256::new();
    h.update(b"tp-promemoria-lock\0");
    h.update(uid.to_le_bytes());
    h.update(b"\0");
    h.update(data_dir.as_os_str().as_encoded_bytes());
    let sum: String = h.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("tremendous-preparator-promemoria-{uid}-{sum}")
}

#[cfg(windows)]
fn single_instance(data_dir: &Path) -> Option<crate::win::NamedLock> {
    crate::win::named_lock(&lock_name(data_dir))
}

#[cfg(unix)]
struct InstanceLock {
    _listener: std::os::unix::net::UnixListener,
    path: PathBuf,
}

#[cfg(unix)]
impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

#[cfg(unix)]
fn single_instance(data_dir: &Path) -> Option<InstanceLock> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(|d| PathBuf::from(d).join("tremendouspreparator"))
        .unwrap_or_else(|| data_dir.to_path_buf());
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    let sock = dir.join(format!("{}.sock", lock_name(data_dir)));
    if sock.exists() {
        if UnixStream::connect(&sock).is_ok() {
            // un altro nostro demone è davvero attivo
            return None;
        }
        let _ = std::fs::remove_file(&sock);
    }
    let listener = UnixListener::bind(&sock).ok()?;
    let _ = std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600));
    Some(InstanceLock { _listener: listener, path: sock })
}

/// Corpo del processo `--promemoria`: ogni minuto controlla se è l'ora di un avviso della lista e
/// lo mostra una volta sola.
pub fn run_daemon(data_dir: &Path) {
    let Some(_lock) = single_instance(data_dir) else {
        return;
    };
    // l'app chiusa lascia questo file: il promemoria esce con lei (chiudere la finestra termina
    // tutto, niente processo che resta in background)
    let quit_file = data_dir.join("reminder_quit");
    let _ = std::fs::remove_file(&quit_file);
    // avvisi già mostrati ("AAAA-MM-GG HH:MM"), salvate: un nuovo accesso non ripete
    let fired_file = data_dir.join("reminder_fired.txt");
    let mut fired: Vec<String> = std::fs::read_to_string(&fired_file)
        .map(|s| s.lines().map(|l| l.trim().to_string()).filter(|l| l.len() > 10).collect())
        .unwrap_or_default();
    loop {
        let now = Local::now().naive_local();
        let st = ReminderState::load(data_dir).unwrap_or_default();
        if let Some(c) = prep_core::recall::due(&st.calls, now) {
            let key = format!("{} {:02}:{:02}", c.date, c.hour, c.minute);
            if !fired.contains(&key) {
                fired.retain(|k| k.starts_with(&c.date));
                fired.push(key);
                let _ = std::fs::write(&fired_file, fired.join("\n"));
                if let Err(e) = notify(&c.title, &c.text) {
                    eprintln!("promemoria: notifica non inviata: {e}");
                }
            }
        }
        for _ in 0..60 {
            if quit_file.exists() {
                let _ = std::fs::remove_file(&quit_file);
                return;
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    }
}

/// Chiusura dell'app: anche il processo dei promemoria termina.
pub fn stop_daemon(data_dir: &Path) {
    let _ = std::fs::write(data_dir.join("reminder_quit"), b"1");
}

fn open_app() {
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("tremendous-preparator"));
    if let Ok(mut c) = Command::new(exe).stdin(Stdio::null()).spawn() {
        std::thread::spawn(move || {
            let _ = c.wait();
        });
    }
}

#[cfg(windows)]
fn notify(title: &str, body: &str) -> Result<(), String> {
    crate::win::notify(title, body, open_app)
}

#[cfg(not(windows))]
#[derive(Debug, PartialEq, Eq)]
enum NotifAction {
    Open,
    Close,
    Ignore,
}

#[cfg(not(windows))]
fn notification_rule() -> zbus::Result<zbus::MatchRule<'static>> {
    Ok(zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender("org.freedesktop.Notifications")?
        .interface("org.freedesktop.Notifications")?
        .build())
}

#[cfg(not(windows))]
fn handle_notification_signal(msg: &zbus::Message, id: u32) -> NotifAction {
    match msg.header().member().map(|m| m.as_str()) {
        Some("ActionInvoked") => match msg.body().deserialize::<(u32, String)>() {
            Ok((nid, _)) if nid == id => NotifAction::Open,
            _ => NotifAction::Ignore,
        },
        Some("NotificationClosed") => match msg.body().deserialize::<(u32, u32)>() {
            Ok((nid, _)) if nid == id => NotifAction::Close,
            _ => NotifAction::Ignore,
        },
        _ => NotifAction::Ignore,
    }
}

#[cfg(not(windows))]
fn notify(title: &str, body: &str) -> zbus::Result<()> {
    use zbus::zvariant::Value;
    let conn = zbus::blocking::Connection::session()?;
    let hints: HashMap<&str, Value> = HashMap::from([("desktop-entry", Value::from(APP_ID))]);
    let reply = conn.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.Notifications"),
        "Notify",
        &("Tremendous Preparator", 0u32, APP_ID, title, body, vec!["default", "Apri"], hints, -1i32),
    )?;
    let id: u32 = reply.body().deserialize()?;
    // clic sulla notifica → apri l'app (in ascolto finché non viene chiusa o per qualche ora al massimo)
    std::thread::spawn(move || {
        let Ok(rule) = notification_rule() else { return };
        let Ok(it) = zbus::blocking::MessageIterator::for_match_rule(rule, &conn, Some(8)) else {
            return;
        };
        let start = std::time::Instant::now();
        for msg in it.flatten() {
            match handle_notification_signal(&msg, id) {
                NotifAction::Open => {
                    open_app();
                    return;
                }
                NotifAction::Close => return,
                NotifAction::Ignore => {}
            }
            if start.elapsed() > Duration::from_secs(4 * 3600) {
                return;
            }
        }
    });
    Ok(())
}

#[cfg(all(test, not(windows)))]
mod tests {
    use super::{handle_notification_signal, notification_rule, NotifAction};

    #[test]
    fn match_rule_accepts_both_signals() {
        let rule = notification_rule().unwrap();
        assert_eq!(rule.msg_type(), Some(zbus::message::Type::Signal));
        assert_eq!(rule.sender().map(|s| s.as_str()), Some("org.freedesktop.Notifications"));
        assert_eq!(rule.interface().map(|i| i.as_str()), Some("org.freedesktop.Notifications"));
        assert_eq!(rule.member(), None);
    }

    #[test]
    fn dispatch_action_invoked_and_closed() {
        let signal = |member: &str, body: &(u32, &str)| {
            zbus::Message::signal("/org/freedesktop/Notifications", "org.freedesktop.Notifications", member)
                .unwrap()
                .build(body)
                .unwrap()
        };
        let closed = |nid: u32, reason: u32| {
            zbus::Message::signal(
                "/org/freedesktop/Notifications",
                "org.freedesktop.Notifications",
                "NotificationClosed",
            )
            .unwrap()
            .build(&(nid, reason))
            .unwrap()
        };

        assert_eq!(handle_notification_signal(&signal("ActionInvoked", &(7, "default")), 7), NotifAction::Open);
        assert_eq!(handle_notification_signal(&signal("ActionInvoked", &(8, "default")), 7), NotifAction::Ignore);
        assert_eq!(handle_notification_signal(&closed(7, 2), 7), NotifAction::Close);
        assert_eq!(handle_notification_signal(&closed(8, 2), 7), NotifAction::Ignore);
        assert_eq!(handle_notification_signal(&signal("UnknownSignal", &(7, "x")), 7), NotifAction::Ignore);
    }
}
