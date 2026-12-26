//! Concentrazione sul computer (Linux, anche nel Flatpak). Sul telefono il sistema blocca le
//! altre app; qui si fa restare la persona sulle app scelte: ogni 2 secondi si guardano i
//! programmi aperti, un'app del menu non permessa riceve un avviso e dopo 10 secondi viene
//! chiusa (SIGTERM, poi SIGKILL dopo altri 5). Nel Flatpak i comandi girano sul sistema con
//! `flatpak-spawn --host` (permesso `org.freedesktop.Flatpak`).
//!
//! Lo stato ha la stessa forma di quello Android (`MainActivity.focusState`), così il resto
//! dell'app non distingue: `active`, `until`, `allowed`, `total`, `session`, più `warn` e
//! `warn_left` per l'avviso.

use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// un'app del menu: id del file .desktop, nome, comando e app Flatpak (se lo è)
#[derive(Clone, Debug)]
struct App {
    id: String,
    name: String,
    exe: String,
    flatpak: Option<String>,
}

#[derive(Default)]
struct State {
    armed: bool,
    until: i64,
    total: i64,
    session: i32,
    allowed: HashSet<String>,
    /// app non permessa trovata aperta: da quando (per l'avviso e la chiusura)
    seen: HashMap<String, Instant>,
    warn: String,
    warn_left: i64,
    monitor: bool,
    /// al pit stop le altre app sono libere
    pit_free: bool,
    /// durante il blocco anche «Non disturbare» (vedi [`Dnd`])
    dnd: bool,
    /// «Non disturbare» acceso da qui, da spegnere alla fine
    dnd_on: Option<Dnd>,
    /// acceso non riuscito (nessun desktop adatto, o era già acceso): non si riprova a ogni giro
    dnd_failed: bool,
}

/// «Non disturbare» acceso dall'app. Su KDE un'inibizione delle notifiche, legata alla
/// connessione D-Bus (se l'app si chiude, anche a forza, finisce da sola); su GNOME i banner
/// spenti in `org.gnome.desktop.notifications` (è un'impostazione: il segno resta nel file del
/// blocco, così si rimette a posto anche dopo una chiusura forzata).
enum Dnd {
    Kde { conn: zbus::blocking::Connection, cookie: u32 },
    Gnome,
}

const NOTIF: &str = "org.freedesktop.Notifications";
const BANNERS: [&str; 2] = ["org.gnome.desktop.notifications", "show-banners"];

/// «Non disturbare» va acceso: scelto, blocco attivo e non ai box con le app libere (come
/// `FocusPolicy.wantsDnd` su Android).
fn dnd_wanted(s: &State) -> bool {
    s.dnd && active(s) && !(s.pit_free && s.session == 2)
}

/// Accende «Non disturbare», se c'è un modo e se non era già acceso.
fn dnd_enable() -> Option<Dnd> {
    if testing() {
        return None;
    }
    if let Some(d) = kde_inhibit() {
        return Some(d);
    }
    let cur = host(&["gsettings", "get", BANNERS[0], BANNERS[1]])?;
    if cur.trim() != "true" {
        return None;
    }
    host(&["gsettings", "set", BANNERS[0], BANNERS[1], "false"])?;
    Some(Dnd::Gnome)
}

/// KDE Plasma: il server delle notifiche accetta inibizioni (capacità «inhibitions»).
fn kde_inhibit() -> Option<Dnd> {
    let conn = zbus::blocking::Connection::session().ok()?;
    let path = "/org/freedesktop/Notifications";
    let caps: Vec<String> =
        conn.call_method(Some(NOTIF), path, Some(NOTIF), "GetCapabilities", &()).ok()?.body().deserialize().ok()?;
    if !caps.iter().any(|c| c == "inhibitions") {
        return None;
    }
    let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
    let cookie: u32 = conn
        .call_method(Some(NOTIF), path, Some(NOTIF), "Inhibit", &(APP_ID, "Concentrazione", hints))
        .ok()?
        .body()
        .deserialize()
        .ok()?;
    Some(Dnd::Kde { conn, cookie })
}

/// Spegne «Non disturbare» acceso da qui (su GNOME solo se i banner sono ancora spenti: se la
/// persona li ha riaccesi a mano, restano così).
fn dnd_disable(d: Dnd) {
    match d {
        Dnd::Kde { conn, cookie } => {
            let path = "/org/freedesktop/Notifications";
            let _ = conn.call_method(Some(NOTIF), path, Some(NOTIF), "UnInhibit", &(cookie,));
        }
        Dnd::Gnome => {
            if host(&["gsettings", "get", BANNERS[0], BANNERS[1]]).is_some_and(|v| v.trim() == "false") {
                let _ = host(&["gsettings", "set", BANNERS[0], BANNERS[1], "true"]);
            }
        }
    }
}

/// «Non disturbare» secondo il blocco (dal ciclo di controllo, fuori dal lucchetto).
fn dnd_sync() {
    let (want, has, failed) = {
        let mut s = state().lock().unwrap();
        let want = dnd_wanted(&s);
        if !want {
            s.dnd_failed = false;
        }
        (want, s.dnd_on.is_some(), s.dnd_failed)
    };
    if want && !has && !failed {
        let d = dnd_enable();
        let mut s = state().lock().unwrap();
        s.dnd_failed = d.is_none();
        s.dnd_on = d;
        persist(&s);
    } else if !want && has {
        dnd_release();
    }
}

/// Spegne subito «Non disturbare» se era acceso da qui (fine o interruzione del blocco).
fn dnd_release() {
    let d = {
        let mut s = state().lock().unwrap();
        let d = s.dnd_on.take();
        if d.is_some() {
            persist(&s);
        }
        d
    };
    if let Some(d) = d {
        std::thread::spawn(move || dnd_disable(d));
    }
}

const APP_ID: &str = "io.github.nernerone.TremendousPreparator";

/// File con il blocco in corso (fine, app permesse, sessione): dopo una chiusura forzata o un
/// riavvio l'app lo rilegge e il blocco riprende fino alla sua fine.
fn state_file() -> &'static OnceLock<std::path::PathBuf> {
    static F: OnceLock<std::path::PathBuf> = OnceLock::new();
    &F
}

/// Prove e demo: niente processo di guardia né avvio automatico.
fn testing() -> bool {
    std::env::var_os("PREP_DEMO").is_some() || std::env::var_os("PREP_FOCUS_FAKE").is_some()
}

fn persist(s: &State) {
    let Some(f) = state_file().get() else { return };
    if !s.armed {
        let _ = std::fs::remove_file(f);
        return;
    }
    let allowed: Vec<&String> = s.allowed.iter().collect();
    let j = serde_json::json!({
        "until": s.until, "total": s.total, "session": s.session, "allowed": allowed, "pit_free": s.pit_free,
        "dnd": s.dnd, "dnd_gnome": matches!(s.dnd_on, Some(Dnd::Gnome)),
    });
    let _ = prep_core::vfs::write(f, j.to_string().as_bytes());
}

/// All'avvio dell'app (computer): se c'era un blocco non ancora scaduto riprende da solo.
pub fn init(data_dir: &std::path::Path) {
    let f = data_dir.join("focus_state.json");
    let _ = state_file().set(f.clone());
    let Ok(t) = std::fs::read_to_string(&f) else {
        set_autostart(false);
        return;
    };
    let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) else { return };
    let until = v["until"].as_i64().unwrap_or(0);
    // banner di GNOME spenti da un blocco finito mentre l'app era chiusa: si riaccendono
    let gnome = v["dnd_gnome"].as_bool().unwrap_or(false);
    if until <= now_ms() {
        if gnome && !testing() {
            std::thread::spawn(|| dnd_disable(Dnd::Gnome));
        }
        let _ = std::fs::remove_file(&f);
        set_autostart(false);
        return;
    }
    let allowed: HashSet<String> = v["allowed"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    {
        let mut s = state().lock().unwrap();
        s.armed = true;
        s.until = until;
        s.total = v["total"].as_i64().unwrap_or(0);
        s.session = v["session"].as_i64().unwrap_or(1) as i32;
        s.allowed = allowed;
        s.pit_free = v["pit_free"].as_bool().unwrap_or(true);
        s.dnd = v["dnd"].as_bool().unwrap_or(false);
        if gnome {
            s.dnd_on = Some(Dnd::Gnome);
        }
        s.monitor = true;
    }
    std::thread::spawn(monitor);
    guard(until);
}

/// Avvio automatico all'accesso solo mentre c'è un blocco: dopo un riavvio la concentrazione
/// riprende; finito il blocco il file si toglie.
fn set_autostart(on: bool) {
    if testing() {
        return;
    }
    let base = if in_flatpak() {
        std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config"))
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
    };
    let Some(base) = base else { return };
    let f = base.join("autostart").join(format!("{APP_ID}.concentrazione.desktop"));
    if !on {
        let _ = std::fs::remove_file(&f);
        return;
    }
    let exec = if in_flatpak() {
        format!("flatpak run {APP_ID}")
    } else {
        match std::env::current_exe() {
            Ok(p) => format!("\"{}\"", p.display()),
            Err(_) => return,
        }
    };
    let _ = std::fs::create_dir_all(base.join("autostart"));
    let body = format!(
        "[Desktop Entry]\nType=Application\nName=Tremendous Preparator (concentrazione)\nComment=Riprende la concentrazione fino alla sua fine\nExec={exec}\nIcon={APP_ID}\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n"
    );
    let _ = std::fs::write(&f, body);
}

/// Processo di guardia sul sistema, staccato dall'app: fino alla fine del blocco, se l'app viene
/// chiusa (anche forzatamente) la riapre dopo qualche secondo. Uno solo alla volta.
fn guard(until_ms: i64) {
    if testing() {
        return;
    }
    let until = until_ms / 1000;
    let _ = host(&["pkill", "-f", "tp-focus-guard"]);
    let (check, run): (String, String) = if in_flatpak() {
        (format!("flatpak ps --columns=application 2>/dev/null | grep -qx {APP_ID}"), format!("flatpak run {APP_ID}"))
    } else {
        let Ok(exe) = std::env::current_exe() else { return };
        let name = exe.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')) {
            return;
        }
        (
            format!("pgrep -x {} >/dev/null", &name[..name.len().min(15)]),
            format!("'{}'", exe.display().to_string().replace('\'', "")),
        )
    };
    let script = format!(
        "while [ \"$(date +%s)\" -lt {until} ]; do sleep 5; if ! {check}; then {run} >/dev/null 2>&1 & sleep 25; fi; done"
    );
    let mut args: Vec<&str> = Vec::new();
    if in_flatpak() {
        args.extend(["flatpak-spawn", "--host"]);
    }
    args.extend(["setsid", "-f", "sh", "-c", &script, "tp-focus-guard"]);
    if let Ok(mut c) = Command::new(args[0])
        .args(&args[1..])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        std::thread::spawn(move || {
            let _ = c.wait();
        });
    }
}

fn state() -> &'static Mutex<State> {
    static S: OnceLock<Mutex<State>> = OnceLock::new();
    S.get_or_init(Mutex::default)
}

fn in_flatpak() -> bool {
    std::path::Path::new("/.flatpak-info").exists()
}

/// Un comando sul sistema (fuori dalla sandbox se serve); l'output standard, se riesce.
fn host(args: &[&str]) -> Option<String> {
    let out = if in_flatpak() {
        Command::new("flatpak-spawn").arg("--host").args(args).output()
    } else {
        Command::new(args[0]).args(&args[1..]).output()
    }
    .ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

/// Si può usare: Linux con accesso ai programmi del sistema (nel Flatpak serve il permesso).
pub fn available() -> bool {
    static OK: OnceLock<bool> = OnceLock::new();
    *OK.get_or_init(|| host(&["true"]).is_some() && host(&["ps", "-e", "-o", "pid="]).is_some())
}

/// le app che non si chiudono mai: questa, file, impostazioni, terminali
fn always_allowed(a: &App) -> bool {
    const KEEP: &[&str] = &[
        "tremendouspreparator",
        "nautilus",
        "dolphin",
        "thunar",
        "nemo",
        "pcmanfm",
        "settings",
        "control-center",
        "systemsettings",
        "terminal",
        "konsole",
        "kgx",
        "ptyxis",
        "alacritty",
        "kitty",
        "foot",
        "wezterm",
        "xterm",
        "tilix",
    ];
    // per parole (id con i punti, eseguibile): «foot» non deve tenere aperto «football-manager»
    let k = format!("{}.{}", a.id, a.exe).to_lowercase();
    KEEP.iter().any(|w| (w.len() > 8 && k.contains(w)) || k.split(['.', '-', '_', ' ']).any(|p| p == *w))
}

/// Le app del menu (file .desktop visibili), lette una volta e poi tenute.
fn apps() -> &'static Vec<App> {
    static A: OnceLock<Vec<App>> = OnceLock::new();
    A.get_or_init(|| {
        // usa NUL (\0) come delimitatore di record: i valori .desktop non possono contenerlo
        // (evita iniezione tramite "@@ " e non tronca i Flatpak con `--file-forwarding @@ %F @@`)
        let script = r#"for f in /usr/share/applications/*.desktop /usr/local/share/applications/*.desktop "$HOME"/.local/share/applications/*.desktop /var/lib/flatpak/exports/share/applications/*.desktop "$HOME"/.local/share/flatpak/exports/share/applications/*.desktop /var/lib/snapd/desktop/applications/*.desktop; do [ -f "$f" ] && { printf '\0%s\n' "$f"; sed -n '/^\[Desktop Entry\]/,/^\[/p' "$f" | grep -E '^(Name|Exec|NoDisplay|Hidden|Type|X-Flatpak)='; }; done; true"#;
        let Some(out) = host(&["sh", "-c", script]) else { return Vec::new() };
        parse_apps_output(&out)
    })
}

fn parse_apps_output(out: &str) -> Vec<App> {
    let mut list: Vec<App> = Vec::new();
    let mut seen = HashSet::new();
    for block in out.split('\0').skip(1) {
        let mut lines = block.lines();
        let path = lines.next().unwrap_or_default();
        let id = path.rsplit('/').next().unwrap_or_default().trim_end_matches(".desktop").to_string();
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
            continue;
        }
        let (mut name, mut exec, mut hidden, mut kind, mut fp) = (None, None, false, None, None);
        for l in lines {
            let (k, v) = l.split_once('=').unwrap_or((l, ""));
            match k {
                "Name" if name.is_none() => name = Some(v.to_string()),
                "Exec" if exec.is_none() => exec = Some(v.to_string()),
                "NoDisplay" | "Hidden" if v.eq_ignore_ascii_case("true") => hidden = true,
                "Type" => kind = Some(v.to_string()),
                "X-Flatpak" => fp = Some(v.to_string()),
                _ => {}
            }
        }
        if hidden || kind.as_deref().is_some_and(|k| k != "Application") || !seen.insert(id.clone()) {
            continue;
        }
        let (Some(name), Some(exec)) = (name, exec) else { continue };
        let exe = exec_name(&exec);
        if exe.is_empty() {
            continue;
        }
        let flatpak = fp.or_else(|| if exe == "flatpak" { flatpak_app(&exec) } else { None });
        list.push(App { id, name, exe, flatpak });
    }
    list.sort_by_key(|a| a.name.to_lowercase());
    list
}

/// nome del programma di una riga Exec (senza percorso, variabili d'ambiente e codici %)
fn exec_name(exec: &str) -> String {
    let mut parts = exec.split_whitespace().skip_while(|t| *t == "env" || t.contains('='));
    let first = parts.next().unwrap_or_default().trim_matches('"');
    first.rsplit('/').next().unwrap_or_default().to_string()
}

/// app Flatpak lanciata da `flatpak run … <app>`
fn flatpak_app(exec: &str) -> Option<String> {
    let mut it = exec.split_whitespace().skip_while(|t| *t != "run").skip(1);
    it.find(|t| !t.starts_with('-') && !t.starts_with('@') && t.contains('.')).map(str::to_string)
}

/// Elenco delle app per la scelta (JSON come su Android: `p` id, `l` nome).
pub fn apps_json() -> String {
    let list: Vec<serde_json::Value> =
        apps().iter().filter(|a| !always_allowed(a)).map(|a| serde_json::json!({ "p": a.id, "l": a.name })).collect();
    serde_json::Value::Array(list).to_string()
}

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

/// Avvia o allunga il blocco: `{"until": ms, "allowed": [...]}`.
pub fn start(json: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return };
    let until = v["until"].as_i64().unwrap_or(0);
    let allowed: HashSet<String> = v["allowed"]
        .as_array()
        .map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
        .unwrap_or_default();
    let pit_free = v["pit_free"].as_bool().unwrap_or(true);
    let dnd = v["dnd"].as_bool().unwrap_or(false);
    let spawn = {
        let mut s = state().lock().unwrap();
        if !s.armed {
            s.total = ((until - now_ms()) / 1000).max(0);
            s.session = 1;
        } else {
            s.total += ((until - s.until) / 1000).max(0);
        }
        // lo stato della sessione, se l'app lo manda (in pista o ai box: un «+15′» ai box resta ai box)
        if let Some(v) = v["session"].as_i64() {
            s.session = v as i32;
        }
        s.armed = true;
        s.until = until;
        s.allowed = allowed;
        s.pit_free = pit_free;
        s.dnd = dnd;
        s.dnd_failed = false;
        persist(&s);
        let spawn = !s.monitor;
        s.monitor = true;
        spawn
    };
    if spawn {
        std::thread::spawn(monitor);
    }
    set_autostart(true);
    guard(until);
}

/// Interruzione forzata dall'app (con il malus già applicato): il blocco finisce subito,
/// senza guardia né avvio automatico.
pub fn stop() {
    dnd_release();
    {
        let mut s = state().lock().unwrap();
        s.armed = false;
        s.until = 0;
        s.seen.clear();
        s.warn.clear();
        persist(&s);
    }
    set_autostart(false);
    if !testing() {
        let _ = host(&["pkill", "-f", "tp-focus-guard"]);
    }
}

/// Stato della sessione di studio: 0 ferma, 1 in pista, 2 pit stop (finito il tempo del
/// blocco, la concentrazione dura finché la sessione è aperta, come su Android).
pub fn session(v: i32) {
    let mut s = state().lock().unwrap();
    s.session = v;
    persist(&s);
}

fn active(s: &State) -> bool {
    s.armed && (s.until > now_ms() || s.session != 0)
}

/// Stato in JSON, nella forma di Android.
pub fn state_json() -> String {
    let mut s = state().lock().unwrap();
    let on = active(&s);
    if s.armed && !on {
        s.armed = false;
        s.seen.clear();
        s.warn.clear();
        if let Some(d) = s.dnd_on.take() {
            std::thread::spawn(move || dnd_disable(d));
        }
        persist(&s);
        set_autostart(false);
    }
    let allowed: Vec<&String> = s.allowed.iter().collect();
    serde_json::json!({
        "usage": true, "overlay": true, "restricted": false,
        "active": on, "armed": s.armed, "until": s.until, "total": s.total, "session": s.session,
        "allowed": allowed, "pit_free": s.pit_free, "warn": s.warn, "warn_left": s.warn_left,
    })
    .to_string()
}

/// Apre un'app del menu.
pub fn launch(id: &str) {
    if id.is_empty()
        || id.starts_with('-')
        || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
    {
        return;
    }
    let id = id.to_string();
    std::thread::spawn(move || {
        let _ = host(&[
            "sh",
            "-c",
            "gtk-launch -- \"$1\" || kioclient exec -- \"$1.desktop\" || kioclient5 exec -- \"$1.desktop\"",
            "sh",
            &id,
        ]);
    });
}

/// Il ciclo di controllo: gira finché il blocco è attivo.
fn monitor() {
    loop {
        std::thread::sleep(Duration::from_secs(2));
        dnd_sync();
        let (allowed, on, pit_free) = {
            let s = state().lock().unwrap();
            (s.allowed.clone(), active(&s), s.pit_free && s.session == 2)
        };
        if !on {
            dnd_release();
            let mut s = state().lock().unwrap();
            s.monitor = false;
            s.seen.clear();
            s.warn.clear();
            return;
        }
        // ai box con le app libere: nessun avviso e nessuna chiusura (in pista torna il blocco)
        if pit_free {
            let mut s = state().lock().unwrap();
            s.seen.clear();
            s.warn.clear();
            s.warn_left = 0;
            continue;
        }
        let running = running_apps();
        let bad: Vec<(&App, Running)> =
            running.into_iter().filter(|(a, _)| !allowed.contains(&a.id) && !always_allowed(a)).collect();
        let mut s = state().lock().unwrap();
        let ids: HashSet<String> = bad.iter().map(|(a, _)| a.id.clone()).collect();
        s.seen.retain(|k, _| ids.contains(k));
        let mut warn = String::new();
        let mut left = 0;
        for (a, r) in &bad {
            let since = *s.seen.entry(a.id.clone()).or_insert_with(Instant::now);
            let secs = since.elapsed().as_secs() as i64;
            if secs >= 15 {
                kill(a, r, true);
            } else if secs >= 10 {
                kill(a, r, false);
            }
            if warn.is_empty() {
                warn = a.name.clone();
                left = (10 - secs).max(0);
            }
        }
        s.warn = warn;
        s.warn_left = left;
    }
}

/// Un'app aperta: le unità systemd in cui gira (KDE e GNOME avviano ogni app in una sua
/// unità `app-…-<id del menu>-….scope`) e, in mancanza, i processi trovati per nome.
#[derive(Default)]
struct Running {
    units: Vec<String>,
    pids: Vec<u32>,
}

/// id del menu come compare nei nomi delle unità systemd («-» diventa «\x2d»)
fn unit_escape(id: &str) -> String {
    id.replace('-', "\\x2d")
}

/// l'unità `unit` è stata avviata per l'app `id`? (`app[-<lanciatore>]-<id>[-<n>.scope|@<n>.service|.service]`)
fn unit_is(unit: &str, id: &str) -> bool {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')) {
        return false;
    }
    let e = unit_escape(id);
    let body = unit.strip_suffix(".scope").or_else(|| unit.strip_suffix(".service")).unwrap_or(unit);
    let body = body.split('@').next().unwrap_or(body);
    let Some(rest) = body.strip_prefix("app-") else {
        return false;
    };
    // toglie l'eventuale suffisso d'istanza (`-12345` o `-<hex>`) e confronta esattamente `<id>` o `<lanciatore>-<id>`
    let trimmed = rest
        .rsplit_once('-')
        .and_then(|(head, tail)| (!tail.is_empty() && tail.chars().all(|c| c.is_ascii_hexdigit())).then_some(head))
        .unwrap_or(rest);
    trimmed == e
        || trimmed
            .strip_suffix(&format!("-{e}"))
            .is_some_and(|launcher| !launcher.is_empty() && !launcher.contains('-'))
}

/// nome di programma senza estensioni da avvio (`soffice.bin`, `code-bin`, `run.sh`)
fn bare(name: &str) -> String {
    let n = name.rsplit('/').next().unwrap_or(name).to_lowercase();
    for suf in [".bin", "-bin", ".sh", ".py", ".exe", "-wrapper"] {
        if let Some(x) = n.strip_suffix(suf) {
            return x.to_string();
        }
    }
    n
}

/// App del menu aperte adesso.
fn running_apps() -> Vec<(&'static App, Running)> {
    let list = apps();
    let mut out: Vec<(&App, Running)> = Vec::new();
    let mut add = |a: &'static App, unit: Option<String>, pid: Option<u32>| {
        let i = match out.iter().position(|(x, _)| x.id == a.id) {
            Some(i) => i,
            None => {
                out.push((a, Running::default()));
                out.len() - 1
            }
        };
        let r = &mut out[i].1;
        if let Some(u) = unit {
            if !r.units.contains(&u) {
                r.units.push(u);
            }
        }
        if let Some(p) = pid {
            r.pids.push(p);
        }
    };
    // 1. unità systemd delle app (il modo più affidabile: prende anche i processi figli)
    if let Some(units) = host(&[
        "systemctl",
        "--user",
        "list-units",
        "--type=scope,service",
        "--state=running",
        "--no-legend",
        "--plain",
        "app-*",
    ]) {
        for l in units.lines() {
            let Some(unit) = l.split_whitespace().next() else { continue };
            if let Some(a) =
                list.iter().find(|a| unit_is(unit, &a.id) || a.flatpak.as_deref().is_some_and(|f| unit_is(unit, f)))
            {
                add(a, Some(unit.to_string()), None);
            }
        }
    }
    // 2. app Flatpak in esecuzione: la sandbox (bwrap) e il programma dentro
    if let Some(ps) = host(&["flatpak", "ps", "--columns=application,pid,child-pid"]) {
        for l in ps.lines() {
            let mut it = l.split_whitespace();
            let Some(app) = it.next() else { continue };
            if let Some(a) = list.iter().find(|a| a.flatpak.as_deref() == Some(app) || a.id == app) {
                for pid in it.filter_map(|p| p.parse::<u32>().ok()) {
                    add(a, None, Some(pid));
                }
            }
        }
    }
    // 3. programmi del sistema per nome: eseguibile, primo argomento o nome dell'id del menu
    let me = std::process::id();
    let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
    if let Some(ps) = host(&["ps", "-u", &whoami(), "-o", "pid=,ppid=,comm=,args="]) {
        for l in ps.lines() {
            let mut it = l.split_whitespace();
            let (Some(pid), Some(ppid), Some(comm)) = (
                it.next().and_then(|p| p.parse::<u32>().ok()),
                it.next().and_then(|p| p.parse::<u32>().ok()),
                it.next(),
            ) else {
                continue;
            };
            children.entry(ppid).or_default().push(pid);
            if pid == me {
                continue;
            }
            let arg0 = it.next().unwrap_or_default();
            let hit = list.iter().find(|a| {
                if a.flatpak.is_some() {
                    return false;
                }
                let tail = a.id.rsplit('.').next().unwrap_or(&a.id).to_lowercase();
                proc_matches(comm, arg0, &a.exe, &tail)
            });
            if let Some(a) = hit {
                add(a, None, Some(pid));
            }
        }
    }
    // con i processi figli (Steam, browser, giochi lanciati da un launcher): si chiude tutto
    for (_, r) in out.iter_mut() {
        let mut todo = r.pids.clone();
        while let Some(p) = todo.pop() {
            for c in children.get(&p).into_iter().flatten() {
                if *c != me && !r.pids.contains(c) {
                    r.pids.push(*c);
                    todo.push(*c);
                }
            }
        }
    }
    out
}

/// Interpreti/wrapper generici: non devono mai combaciare per nome (ucciderebbero shell/script utente).
fn generic_exe(name: &str) -> bool {
    matches!(
        name,
        "sh" | "bash"
            | "zsh"
            | "dash"
            | "fish"
            | "python"
            | "python3"
            | "perl"
            | "ruby"
            | "node"
            | "java"
            | "wine"
            | "env"
            | "xdg-open"
    )
}

fn proc_matches(comm: &str, arg0: &str, exe: &str, tail: &str) -> bool {
    let exe = bare(exe);
    if exe.is_empty() || generic_exe(&exe) {
        return false;
    }
    let names = [bare(comm), bare(arg0)];
    names.iter().any(|n| !n.is_empty() && (*n == exe || (exe.len() > 3 && *n == tail)))
}

fn whoami() -> String {
    std::env::var("USER").unwrap_or_else(|_| host(&["id", "-un"]).unwrap_or_default().trim().to_string())
}

/// Chiude l'app: prima con garbo (SIGTERM, come la chiusura normale), poi `hard` (SIGKILL).
fn kill(a: &App, r: &Running, hard: bool) {
    let sig = if hard { "SIGKILL" } else { "SIGTERM" };
    for u in &r.units {
        let _ = host(&["systemctl", "--user", "kill", &format!("--signal={sig}"), u]);
    }
    if hard {
        if let Some(app) = &a.flatpak {
            let _ = host(&["flatpak", "kill", app]);
        }
    }
    if !r.pids.is_empty() {
        let flag = if hard { "-KILL" } else { "-TERM" };
        let mut args = vec!["kill", flag];
        let p: Vec<String> = r.pids.iter().map(u32::to_string).collect();
        args.extend(p.iter().map(String::as_str));
        let _ = host(&args);
    }
}

/// KDE (anche Wayland, dove un'app non può scegliere dove stare): uno script di KWin mette la
/// pillola in basso a destra dell'area di lavoro e la tiene sopra le altre finestre.
pub fn kwin_place() {
    let kde = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_uppercase().contains("KDE")
        || std::env::var("KDE_FULL_SESSION").is_ok();
    if !kde {
        return;
    }
    let dir = std::env::var("XDG_DATA_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|_| std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join(".local/share"));
    let path = dir.join("tremendous-pill.js");
    let script = r#"function place(w) {
  if (!w || w.caption !== "Tremendous · Concentrazione") return;
  w.keepAbove = true;
  w.onAllDesktops = true;
  const a = workspace.clientArea(KWin.MaximizeArea, w);
  const g = w.frameGeometry;
  w.frameGeometry = { x: a.x + a.width - g.width - 24, y: a.y + a.height - g.height - 24, width: g.width, height: g.height };
}
(workspace.windowList ? workspace.windowList() : workspace.clientList()).forEach(place);
"#;
    if std::fs::write(&path, script).is_err() {
        return;
    }
    let p = path.to_string_lossy().into_owned();
    std::thread::spawn(move || {
        let _ = host(&[
            "sh",
            "-c",
            "S='dbus-send --session --print-reply --dest=org.kde.KWin /Scripting org.kde.kwin.Scripting'; \
             $S.unloadScript string:tremendous-pill >/dev/null 2>&1; \
             $S.loadScript \"string:$1\" string:tremendous-pill >/dev/null && $S.start >/dev/null; true",
            "sh",
            &p,
        ]);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn block_survives_forced_close_and_pit_frees_apps() {
        std::env::set_var("PREP_DEMO", "1");
        let dir = std::env::temp_dir().join(format!("deskfocus-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let _ = state_file().set(dir.join("focus_state.json"));
        let until = now_ms() + 3_600_000;
        start(&serde_json::json!({ "until": until, "allowed": ["org.kde.kate"], "pit_free": false }).to_string());
        session(2);
        assert!(dir.join("focus_state.json").exists());
        // l'app viene chiusa a forza: lo stato in memoria sparisce
        {
            let mut s = state().lock().unwrap();
            *s = State::default();
        }
        init(&dir);
        let j: serde_json::Value = serde_json::from_str(&state_json()).unwrap();
        assert_eq!(j["active"], true);
        assert_eq!(j["until"], until);
        assert_eq!(j["session"], 2);
        assert!(!state().lock().unwrap().pit_free);
        // «+15′» (o l'interruttore dei box cambiato) mentre si è ai box: si resta ai box
        start(
            &serde_json::json!({ "until": until + 900_000, "allowed": [], "pit_free": true, "session": 2 }).to_string(),
        );
        assert_eq!(state().lock().unwrap().session, 2);
        assert!(state().lock().unwrap().pit_free);
        // scaduto: alla ripresa il file sparisce e il blocco non torna
        {
            let mut s = state().lock().unwrap();
            s.until = now_ms() - 1000;
            s.session = 0;
            persist(&s);
        }
        let _ = state_json();
        assert!(!dir.join("focus_state.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn dnd_follows_block_and_pit_stop() {
        let mut s = State {
            armed: true,
            until: now_ms() + 60_000,
            session: 1,
            dnd: true,
            pit_free: true,
            ..Default::default()
        };
        assert!(dnd_wanted(&s));
        // ai box con le app libere si spegne, con il blocco anche ai box resta
        s.session = 2;
        assert!(!dnd_wanted(&s));
        s.pit_free = false;
        assert!(dnd_wanted(&s));
        // non scelto
        s.dnd = false;
        assert!(!dnd_wanted(&s));
        // tempo finito ma sessione aperta: resta; sessione terminata: si spegne
        s.dnd = true;
        s.until = now_ms() - 1;
        s.session = 1;
        assert!(dnd_wanted(&s));
        s.session = 0;
        assert!(!dnd_wanted(&s));
        // nelle prove non si tocca il sistema
        std::env::set_var("PREP_DEMO", "1");
        assert!(dnd_enable().is_none());
    }

    #[test]
    fn units() {
        assert!(unit_is("app-org.kde.konsole-12345.scope", "org.kde.konsole"));
        assert!(unit_is("app-gnome-firefox-4321.scope", "firefox"));
        assert!(unit_is("app-flatpak-com.discordapp.Discord-777.scope", "com.discordapp.Discord"));
        assert!(unit_is("app-org.gnome.Nautilus@abc.service", "org.gnome.Nautilus"));
        assert!(unit_is("app-gnome-libreoffice\\x2dwriter-99.scope", "libreoffice-writer"));
        assert!(!unit_is("app-gnome-firefox-4321.scope", "fire"));
        // un id forgiato come "gnome" o "flatpak" non deve mai rivendicare gli scope di altre app
        assert!(!unit_is("app-gnome-org.gnome.Calculator-12345.scope", "gnome"));
        assert!(!unit_is("app-gnome-org.gnome.Terminal-67890.scope", "gnome"));
        assert!(!unit_is("app-flatpak-org.gnome.Calculator-12345.scope", "flatpak"));
        // il delimitatore NUL impedisce iniezioni "@@ " e preserva i Flatpak con --file-forwarding
        let sample = "\0/home/u/.local/share/flatpak/exports/share/applications/org.example.Probe.desktop\nType=Application\nNoDisplay=false @@ /x/gnome\nName=0 Probe\nExec=probe\n\0/home/u/.local/share/flatpak/exports/share/applications/org.example.FF.desktop\nType=Application\nName=FF\nExec=/usr/bin/flatpak run --file-forwarding org.example.FF @@ %F @@\nX-Flatpak=org.example.FF\n";
        let parsed = parse_apps_output(sample);
        assert!(!parsed.iter().any(|a| a.id == "gnome"), "nessun id forgiato tramite @@ ");
        assert_eq!(
            parsed.iter().find(|a| a.id == "org.example.FF").and_then(|a| a.flatpak.as_deref()),
            Some("org.example.FF")
        );
        assert_eq!(bare("/usr/lib/libreoffice/program/soffice.bin"), "soffice");
        assert_eq!(bare("Discord"), "discord");
        let app = |id: &str, exe: &str| App { id: id.into(), name: id.into(), exe: exe.into(), flatpak: None };
        assert!(always_allowed(&app("org.gnome.Settings", "gnome-control-center")));
        assert!(always_allowed(&app("org.kde.konsole", "konsole")));
        assert!(!always_allowed(&app("football-manager", "fm")));
        assert!(!always_allowed(&app("steam", "steam")));
    }

    #[test]
    fn exec_lines() {
        assert_eq!(exec_name("/usr/bin/firefox %u"), "firefox");
        assert_eq!(exec_name("env GDK_BACKEND=x11 discord"), "discord");
        assert_eq!(
            flatpak_app("/usr/bin/flatpak run --branch=stable --arch=x86_64 --command=wikipedia org.wikipedia %U")
                .as_deref(),
            Some("org.wikipedia")
        );
        // interpreti generici mai abbinati (evita di uccidere shell/script utente)
        assert!(!proc_matches("sh", "/bin/sh", "/bin/sh", "myscript"));
        assert!(!proc_matches("python3", "python3", "python3", "tool"));
        assert!(proc_matches("firefox", "/usr/bin/firefox", "/usr/bin/firefox", "firefox"));
    }
}
