//! Aggiornamenti dell'app dalle release del progetto su GitHub, solo negli APK e nel Flatpak
//! pubblicati lì (la CI compila con `TP_UPDATES=github`; le build di F-Droid ne restano senza).
//! Una beta controlla la release «beta» (numero di build più alto), una versione stabile l'ultima
//! release. Su Android l'APK va all'installatore di sistema; nel Flatpak il bundle si installa
//! con `flatpak` sull'host (vedi `crate::flatpak`); su Windows l'installatore parte in modo
//! silenzioso, l'app si chiude e la nuova versione si riapre da sola.
#![cfg_attr(target_arch = "wasm32", allow(dead_code))]

use super::*;

/// Canale di distribuzione scritto dalla CI («github»; vuoto altrove).
const BUILD: &str = env!("TP_UPDATES");
/// Chiave pubblica BIP-340 Schnorr (64 hex) pinnata in build per `UPDATE_MANIFEST.json`/`.sig`.
const UPDATE_PUBKEY: &str = env!("TP_UPDATE_PUBKEY");
const API: &str = "https://api.github.com/repos/NerNerone/tremendouspreparator";
const MAX_UPDATE_BYTES: u64 = 200_000_000;
const MAX_PREALLOC: usize = 4 * 1024 * 1024;
const MAX_RELEASE_JSON: u64 = 2 * 1024 * 1024;

/// Intervallo minimo tra due controlli automatici degli aggiornamenti (6 ore).
const UPDATE_RECHECK_SECS: i64 = 6 * 3600;
/// Attesa minima prima di riprovare se il controllo automatico fallisce (es. dispositivo offline).
const UPDATE_RETRY_SECS: i64 = 300;
/// Timestamp Unix dell'ultimo controllo automatico avviato (0 = mai).
static LAST_CHECK: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

pub(super) fn should_recheck_update(last: i64, now: i64) -> bool {
    last <= 0 || now < last || now - last >= UPDATE_RECHECK_SECS
}

/// Tipo di pacchetto che aggiorna questa installazione (ogni piattaforma ne usa uno: gli altri
/// restano per i test).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Pkg {
    /// Android
    Apk,
    /// computer Linux (Flatpak)
    Flatpak,
    /// Windows (installatore NSIS, `…-x86_64-setup.exe`)
    WinSetup,
    /// nessun aggiornamento dall'app (binario Linux compilato a mano, browser)
    None,
}

fn pkg() -> Pkg {
    if cfg!(target_os = "android") {
        return Pkg::Apk;
    }
    if cfg!(windows) {
        return Pkg::WinSetup;
    }
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32"), not(windows)))]
    if crate::flatpak::inside() {
        return Pkg::Flatpak;
    }
    Pkg::None
}

/// Aggiornamenti attivi in questa build.
pub(super) fn enabled() -> bool {
    BUILD.eq_ignore_ascii_case("github") && pkg() != Pkg::None
}

/// File con la versione dell'ultimo aggiornamento avviato su Windows (l'installatore lavora ad app
/// chiusa: se alla riapertura la versione è ancora quella vecchia, non è riuscito).
const ATTEMPT_FILE: &str = "updates/tentativo.txt";

/// Un aggiornamento a `version` è già stato provato senza successo: allora si mostra l'errore, con
/// «Più tardi», invece di richiederlo di nuovo all'infinito.
pub(super) fn failed_before(base: &std::path::Path, version: &str) -> bool {
    match std::fs::read_to_string(base.join(ATTEMPT_FILE)) {
        Ok(v) if v.trim() == crate::app::APP_VERSION => {
            // riuscito: la versione installata è quella provata
            let _ = std::fs::remove_file(base.join(ATTEMPT_FILE));
            false
        }
        Ok(v) => v.trim() == version,
        Err(_) => false,
    }
}

/// Numero di build di una versione beta: «0.2.0+123-abc1234» → 123.
pub(super) fn build_number(v: &str) -> Option<u64> {
    v.split_once('+')?.1.split('-').next()?.trim().parse().ok()
}

pub(super) use prep_core::github::version_code;

const RELEASE_DL_PREFIX: &str = "https://github.com/NerNerone/tremendouspreparator/releases/download/";

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct UpdateInfo {
    pub version: String,
    pub url: String,
    pub asset_name: String,
    pub sha256: Option<String>,
    pub sums_url: String,
    pub manifest_url: String,
    pub manifest_sig_url: String,
}

pub(super) fn allowed_download_url(url: &str) -> bool {
    url.starts_with(RELEASE_DL_PREFIX)
        && !url.chars().any(|c| c.is_whitespace() || c.is_control())
        && !url.contains("..")
        && !url.contains('@')
}

fn valid_sha256_hex(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub(super) fn safe_update_filename(asset_name: &str, pkg: Pkg) -> String {
    let (ext, fallback) = match pkg {
        Pkg::Flatpak => (".flatpak", "TremendousPreparator.flatpak"),
        Pkg::WinSetup => ("-setup.exe", "TremendousPreparator-setup.exe"),
        Pkg::Apk | Pkg::None => return "aggiornamento.apk".into(),
    };
    let ok = !asset_name.is_empty()
        && asset_name.ends_with(ext)
        && !asset_name.contains(['/', '\\', '\0', ':'])
        && !asset_name.contains("..")
        && asset_name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'));
    if ok {
        asset_name.to_string()
    } else {
        fallback.into()
    }
}

pub(super) fn check_content_length(total: u64) -> Result<usize, String> {
    if total > MAX_UPDATE_BYTES {
        return Err("pacchetto di aggiornamento troppo grande".into());
    }
    Ok((total as usize).min(MAX_PREALLOC))
}

/// Verifica la firma BIP-340 Schnorr di `UPDATE_MANIFEST.json`, il canale, la monotonicità della
/// versione rispetto a `mine` e restituisce lo SHA-256 firmato dell'asset richiesto.
pub(super) fn verify_signed_manifest(
    manifest_bytes: &[u8],
    sig_txt: &str,
    pk_hex: &str,
    mine: &str,
    expected_version: &str,
    asset_name: &str,
) -> Result<String, String> {
    let m = prep_core::github::verify_release_manifest(manifest_bytes, sig_txt, pk_hex)?;
    let want_channel = if build_number(mine).is_some() { "beta" } else { "stable" };
    if m.channel != want_channel {
        return Err(format!("canale manifest non corrispondente (atteso {want_channel})"));
    }
    if !expected_version.is_empty() && m.version != expected_version {
        return Err("versione del manifest diversa da quella annunciata".into());
    }
    fn base(v: &str) -> &str {
        v.split('+').next().unwrap_or(v)
    }
    let newer_ok = match build_number(mine) {
        Some(my_build) => match (build_number(&m.version), version_code(base(&m.version)), version_code(base(mine))) {
            (Some(rb), Some(rv), Some(mv)) => rb > my_build && rv >= mv,
            _ => false,
        },
        None => match (version_code(&m.version), version_code(mine)) {
            (Some(rv), Some(mv)) => rv > mv,
            _ => false,
        },
    };
    if !newer_ok {
        return Err("aggiornamento rifiutato: versione firmata non più recente di quella installata".into());
    }
    let sum = m
        .assets
        .get(asset_name)
        .filter(|h| valid_sha256_hex(h))
        .ok_or_else(|| "asset assente dal manifest firmato".to_string())?;
    Ok(sum.to_ascii_lowercase())
}

fn parse_asset_digest(a: &serde_json::Value) -> Option<String> {
    let d = a["digest"].as_str()?;
    let hex = d.strip_prefix("sha256:").unwrap_or(d).trim();
    valid_sha256_hex(hex).then(|| hex.to_ascii_lowercase())
}

pub(super) fn parse_sha256sums(body: &str, asset_name: &str) -> Option<String> {
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(sum) = parts.next() else { continue };
        let Some(file) = parts.next() else { continue };
        let clean = file.trim_start_matches('*');
        if clean == asset_name && valid_sha256_hex(sum) {
            return Some(sum.to_ascii_lowercase());
        }
    }
    None
}

/// Versione più nuova di quella installata (`mine`) nella release `r` (JSON di GitHub), con
/// l'indirizzo verificato del pacchetto adatto e il digest atteso.
pub(super) fn newer(r: &serde_json::Value, mine: &str, arch: &str, pkg: Pkg) -> Option<UpdateInfo> {
    let assets = r["assets"].as_array()?;
    let asset_of = |ext: &str, want: &str| {
        assets.iter().find_map(|a| {
            let n = a["name"].as_str()?;
            let url = a["browser_download_url"].as_str()?;
            (n.ends_with(ext) && n.contains(want) && allowed_download_url(url))
                .then(|| (n.to_string(), url.to_string(), parse_asset_digest(a)))
        })
    };
    let abi = match arch {
        "aarch64" => "arm64-v8a",
        "arm" => "armeabi-v7a",
        _ => "",
    };
    let (asset_name, url, sha256) = match pkg {
        Pkg::Flatpak => asset_of(".flatpak", arch)?,
        Pkg::WinSetup => asset_of("-setup.exe", arch)?,
        Pkg::Apk => (if abi.is_empty() { None } else { asset_of(".apk", abi) })
            .or_else(|| asset_of(".apk", "TremendousPreparator.apk"))?,
        Pkg::None => return None,
    };
    let find_named = |target: &str| {
        assets
            .iter()
            .find_map(|a| {
                let n = a["name"].as_str()?;
                let url = a["browser_download_url"].as_str()?;
                (n == target && allowed_download_url(url)).then(|| url.to_string())
            })
            .unwrap_or_default()
    };
    let sums_url = find_named("SHA256SUMS");
    let manifest_url = find_named("UPDATE_MANIFEST.json");
    let manifest_sig_url = find_named("UPDATE_MANIFEST.sig");
    let base = |v: &str| v.split('+').next().unwrap_or(v).to_string();
    let version = match build_number(mine) {
        // beta: titolo «Beta 0.2.0+123-abc1234»
        Some(my_build) => {
            let remote = r["name"].as_str()?.trim_start_matches("Beta").trim().to_string();
            let rb = build_number(&remote)?;
            (rb > my_build && version_code(&base(&remote))? >= version_code(&base(mine))?).then_some(remote)?
        }
        None => {
            let tag = r["tag_name"].as_str()?.trim_start_matches('v').to_string();
            (version_code(&tag)? > version_code(mine)?).then_some(tag)?
        }
    };
    Some(UpdateInfo { version, url, asset_name, sha256, sums_url, manifest_url, manifest_sig_url })
}

#[cfg(not(target_arch = "wasm32"))]
fn update_agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .https_only(true)
        .timeout_global(Some(std::time::Duration::from_secs(120)))
        .user_agent("TremendousPreparator")
        .build()
        .into()
}

#[cfg(not(target_arch = "wasm32"))]
fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    update_agent().get(url).header("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())
}

#[cfg(not(target_arch = "wasm32"))]
fn latest() -> Result<Option<UpdateInfo>, String> {
    let mine = crate::app::APP_VERSION;
    let url = if build_number(mine).is_some() {
        format!("{API}/releases/tags/beta")
    } else {
        format!("{API}/releases/latest")
    };
    // nessuna release (stabile o beta) pubblicata: niente da aggiornare
    let mut resp = match update_agent().get(&url).header("Accept", "application/vnd.github+json").call() {
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        r => r.map_err(|e| e.to_string())?,
    };
    let body = resp.body_mut().with_config().limit(MAX_RELEASE_JSON).read_to_string().map_err(|e| e.to_string())?;
    let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
    Ok(newer(&v, mine, std::env::consts::ARCH, pkg()))
}

impl Ctrl {
    /// All'avvio, alla ripresa e periodicamente (ogni 6 ore; retry dopo 5 min se fallisce):
    /// c'è una versione più nuova? (la si propone, non si installa da sola)
    pub(super) fn updates_check(&mut self) {
        use std::sync::atomic::Ordering;
        if !enabled() {
            return;
        }
        let now = Self::now_secs();
        // mai durante lo studio: l'aggiornamento è obbligatorio e riavvierebbe la sessione
        if self.study_state != prep_core::group::State::Idle || self.focus_on {
            return;
        }
        if !should_recheck_update(LAST_CHECK.load(Ordering::Relaxed), now) {
            return;
        }
        {
            let ui = self.ui();
            let st = ui.global::<AppState>();
            if st.get_update_required() || st.get_update_busy() {
                return;
            }
        }
        if LAST_CHECK
            .try_update(Ordering::SeqCst, Ordering::SeqCst, |prev| should_recheck_update(prev, now).then_some(now))
            .is_err()
        {
            return;
        }
        #[cfg(not(target_arch = "wasm32"))]
        spawn_background(move || match latest() {
            Ok(Some(info)) => {
                let _ = slint::invoke_from_event_loop(move || {
                    with_ctrl(|c| {
                        c.update_version = info.version.clone();
                        c.update_url = info.url;
                        c.update_asset = info.asset_name;
                        c.update_sha256 = info.sha256;
                        c.update_sums_url = info.sums_url;
                        c.update_manifest_url = info.manifest_url;
                        c.update_manifest_sig_url = info.manifest_sig_url;
                        c.ui().global::<AppState>().set_update_version(ss(&info.version));
                        // l'aggiornamento è obbligatorio: tutti sulla stessa versione (regole dei
                        // gruppi e formati restano compatibili)
                        c.ui().global::<AppState>().set_update_required(true);
                        c.update_mark_failed();
                    })
                });
            }
            Ok(None) => {}
            Err(_) => {
                let _ = LAST_CHECK.compare_exchange(
                    now,
                    now.saturating_sub(UPDATE_RECHECK_SECS - UPDATE_RETRY_SECS),
                    Ordering::SeqCst,
                    Ordering::Relaxed,
                );
            }
        });
        #[cfg(target_arch = "wasm32")]
        let _ = self;
    }

    /// «Cerca aggiornamenti» nelle Opzioni: come all'avvio, ma subito e con l'esito a schermo.
    pub(super) fn updates_check_now(&mut self) {
        if !enabled() {
            return;
        }
        self.ui().global::<AppState>().set_update_checking(true);
        #[cfg(not(target_arch = "wasm32"))]
        spawn_background(move || {
            let r = latest();
            let _ = slint::invoke_from_event_loop(move || {
                with_ctrl(|c| {
                    c.ui().global::<AppState>().set_update_checking(false);
                    match r {
                        Ok(Some(info)) => {
                            c.update_version = info.version.clone();
                            c.update_url = info.url;
                            c.update_asset = info.asset_name;
                            c.update_sha256 = info.sha256;
                            c.update_sums_url = info.sums_url;
                            c.update_manifest_url = info.manifest_url;
                            c.update_manifest_sig_url = info.manifest_sig_url;
                            c.ui().global::<AppState>().set_update_version(ss(&info.version));
                            c.ui().global::<AppState>().set_update_required(true);
                            c.update_mark_failed();
                        }
                        Ok(None) => c.toast(format!("Hai già l'ultima versione ({})", crate::app::APP_VERSION)),
                        Err(e) => c.toast(format!("Controllo non riuscito: {e}")),
                    }
                })
            });
        });
    }

    /// Se l'ultimo tentativo verso questa versione non è riuscito, lo si dice (e compare «Più tardi»).
    fn update_mark_failed(&mut self) {
        if failed_before(&self.store.base, &self.update_version) {
            self.ui().global::<AppState>().set_update_error(ss(
                "L'ultimo aggiornamento non è riuscito. Riprova, oppure scarica l'installatore dalle release",
            ));
        }
    }

    fn update_progress(&mut self, got: u64, total: u64) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let mb = |b: u64| format!("{:.1}", b as f64 / 1_048_576.0).replace('.', ",");
        if total > 0 {
            st.set_update_frac((got as f64 / total as f64).clamp(0.0, 1.0) as f32);
            st.set_update_phase(ss(format!("Scarico la nuova versione… {} di {} MB", mb(got), mb(total))));
        } else {
            st.set_update_phase(ss(format!("Scarico la nuova versione… {} MB", mb(got))));
        }
    }

    /// «Aggiorna»: scarica l'APK (o il bundle Flatpak), ne verifica lo SHA-256 e lo installa.
    pub(super) fn updates_install(&mut self) {
        // l'aggiornamento riavvia l'app: il quiz resta in pausa, la sessione di studio si chiude
        if self.quiz.is_some() {
            self.autosave_quiz();
        }
        if self.study_state != prep_core::group::State::Idle {
            // la chiude l'aggiornamento, non chi studia: niente bandiera gialla
            self.study_set_by(prep_core::group::State::Idle, false);
        }
        {
            let ui = self.ui();
            let st = ui.global::<AppState>();
            st.set_update_error(ss(""));
            st.set_update_frac(0.0);
            st.set_update_phase(ss("Scarico la nuova versione…"));
        }
        let url = self.update_url.clone();
        if url.is_empty() || !allowed_download_url(&url) {
            return;
        }
        let version = self.update_version.clone();
        let asset_name = self.update_asset.clone();
        let expected_sha = self.update_sha256.clone();
        let sums_url = self.update_sums_url.clone();
        let manifest_url = self.update_manifest_url.clone();
        let manifest_sig_url = self.update_manifest_sig_url.clone();
        let pkg = pkg();
        self.ui().global::<AppState>().set_update_busy(true);
        let dest = self.store.base.join("updates").join(safe_update_filename(&asset_name, pkg));
        #[cfg(windows)]
        let (data_dir, version_w) = (self.store.base.clone(), version.clone());
        #[cfg(not(target_arch = "wasm32"))]
        spawn_background(move || {
            let r = (|| -> Result<std::path::PathBuf, String> {
                if !allowed_download_url(&url) {
                    return Err("indirizzo di aggiornamento non consentito".into());
                }
                let pk = UPDATE_PUBKEY.trim();
                // computer: sempre con il manifest firmato (l'installatore gira con i permessi
                // dell'utente, non c'è un controllo di firma del sistema come per gli APK)
                let require_signed = matches!(pkg, Pkg::Flatpak | Pkg::WinSetup) || !pk.is_empty();
                if require_signed {
                    if !valid_sha256_hex(pk) {
                        return Err(
                            "aggiornamento rifiutato: chiave pubblica di rilascio non configurata (TP_UPDATE_PUBKEY)"
                                .into(),
                        );
                    }
                    if manifest_url.is_empty()
                        || manifest_sig_url.is_empty()
                        || !allowed_download_url(&manifest_url)
                        || !allowed_download_url(&manifest_sig_url)
                    {
                        return Err("aggiornamento rifiutato: manifest firmato assente dalla release".into());
                    }
                }
                // verifica prima manifest/firma/digest (pochi kB) così non si scaricano 200 MB
                // se l'aggiornamento non è autentico o il canale non corrisponde
                let exp = if require_signed {
                    let mut mresp = get(&manifest_url)?;
                    let mbytes =
                        mresp.body_mut().with_config().limit(262_144).read_to_vec().map_err(|e| e.to_string())?;
                    let mut sresp = get(&manifest_sig_url)?;
                    let sbytes = sresp.body_mut().with_config().limit(1024).read_to_vec().map_err(|e| e.to_string())?;
                    let stxt = String::from_utf8_lossy(&sbytes);
                    verify_signed_manifest(&mbytes, &stxt, pk, crate::app::APP_VERSION, &version, &asset_name)?
                } else {
                    let expected = if let Some(h) = expected_sha {
                        Some(h)
                    } else if !sums_url.is_empty() && allowed_download_url(&sums_url) {
                        let mut sresp = get(&sums_url)?;
                        let body =
                            sresp.body_mut().with_config().limit(262_144).read_to_vec().map_err(|e| e.to_string())?;
                        let txt = String::from_utf8_lossy(&body);
                        parse_sha256sums(&txt, &asset_name)
                    } else {
                        None
                    };
                    expected.ok_or_else(|| "verifica SHA-256 non riuscita: digest di rilascio assente".to_string())?
                };
                let mut resp = get(&url)?;
                let total: u64 = resp
                    .headers()
                    .get("content-length")
                    .and_then(|v| v.to_str().ok())
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(0);
                let _ = check_content_length(total)?;
                let parent = dest.parent().ok_or_else(|| "cartella aggiornamento non valida".to_string())?;
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                let tmp = dest.with_file_name(format!(
                    ".{}.{}.tmp",
                    dest.file_name().and_then(|n| n.to_str()).unwrap_or("update"),
                    prep_core::p2p::random_id()
                ));
                let mut file = {
                    let mut opts = std::fs::OpenOptions::new();
                    opts.write(true).create_new(true);
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::OpenOptionsExt;
                        opts.mode(0o600);
                    }
                    opts.open(&tmp).map_err(|e| e.to_string())?
                };
                use sha2::{Digest, Sha256};
                let stream_res: Result<String, String> = (|| {
                    use std::io::{Read, Write};
                    let mut rd = resp.body_mut().with_config().limit(MAX_UPDATE_BYTES + 1).reader();
                    let mut buf = vec![0u8; 64 * 1024];
                    let mut hasher = Sha256::new();
                    let mut got = 0u64;
                    let mut last = std::time::Instant::now();
                    loop {
                        let n = rd.read(&mut buf).map_err(|e| e.to_string())?;
                        if n == 0 {
                            break;
                        }
                        got = got.saturating_add(n as u64);
                        if got > MAX_UPDATE_BYTES {
                            return Err("pacchetto di aggiornamento troppo grande".into());
                        }
                        hasher.update(&buf[..n]);
                        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
                        if last.elapsed() > std::time::Duration::from_millis(120) {
                            last = std::time::Instant::now();
                            let tot = total;
                            let _ = slint::invoke_from_event_loop(move || {
                                with_ctrl(|c| c.update_progress(got, tot));
                            });
                        }
                    }
                    file.sync_all().map_err(|e| e.to_string())?;
                    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
                })();
                drop(file);
                let actual = match stream_res {
                    Ok(h) => h,
                    Err(e) => {
                        let _ = std::fs::remove_file(&tmp);
                        return Err(e);
                    }
                };
                let _ = slint::invoke_from_event_loop(move || {
                    with_ctrl(|c| {
                        let ui = c.ui();
                        let st = ui.global::<AppState>();
                        st.set_update_frac(1.0);
                        st.set_update_phase(ss("Verifico e installo…"));
                    });
                });
                if !exp.eq_ignore_ascii_case(&actual) {
                    let _ = std::fs::remove_file(&tmp);
                    return Err("verifica SHA-256 non riuscita: pacchetto alterato".into());
                }
                if let Err(e) = std::fs::rename(&tmp, &dest) {
                    let _ = std::fs::remove_file(&tmp);
                    return Err(e.to_string());
                }
                Ok(dest)
            })();
            // Android: l'APK passa all'installatore di sistema dal thread dell'interfaccia
            #[cfg(target_os = "android")]
            let _ = slint::invoke_from_event_loop(move || {
                with_ctrl(|c| {
                    c.ui().global::<AppState>().set_update_busy(false);
                    match r.and_then(|p| crate::install_apk(&p)) {
                        Ok(_) => c
                            .ui()
                            .global::<AppState>()
                            .set_update_phase(ss("Conferma l'installazione nella finestra di Android")),
                        Err(e) => {
                            c.ui().global::<AppState>().set_update_error(ss(format!("Aggiornamento non riuscito: {e}")))
                        }
                    }
                })
            });
            // Flatpak: l'installazione può durare, resta qui; se riesce l'app si riavvia.
            // Windows: l'installatore parte in silenzio e riapre l'app quando ha finito.
            #[cfg(not(target_os = "android"))]
            {
                #[cfg(windows)]
                let r = r.and_then(|p| {
                    let _ = std::fs::write(data_dir.join(ATTEMPT_FILE), &version_w);
                    crate::win::run_setup(&p, &data_dir)
                });
                #[cfg(not(windows))]
                let r = r.and_then(|p| crate::flatpak::install_and_restart(&p));
                let _ = slint::invoke_from_event_loop(move || {
                    with_ctrl(|c| {
                        c.ui().global::<AppState>().set_update_busy(false);
                        match r {
                            // installato (Windows: installatore avviato): l'app si chiude e la
                            // nuova versione parte da sola
                            Ok(true) => {
                                let msg = if cfg!(windows) {
                                    "Installo la nuova versione: l'app si riapre da sola…"
                                } else {
                                    "Installato: riavvio…"
                                };
                                c.ui().global::<AppState>().set_update_phase(ss(msg));
                                slint::Timer::single_shot(std::time::Duration::from_millis(400), || {
                                    std::process::exit(0);
                                });
                            }
                            Ok(false) => c
                                .ui()
                                .global::<AppState>()
                                .set_update_phase(ss("Conferma l'aggiornamento nel gestore di software")),
                            Err(e) => c
                                .ui()
                                .global::<AppState>()
                                .set_update_error(ss(format!("Aggiornamento non riuscito: {e}"))),
                        }
                    })
                });
            }
        });
        #[cfg(target_arch = "wasm32")]
        let _ = (url, version, asset_name, expected_sha, sums_url, manifest_url, manifest_sig_url, pkg, dest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: &str = "https://github.com/NerNerone/tremendouspreparator/releases/download/";

    #[test]
    fn picks_newer_builds_and_the_right_apk() {
        let rel = serde_json::json!({
            "name": "Beta 0.2.0+130-abc1234",
            "tag_name": "beta",
            "assets": [
                {"name": "TremendousPreparator.apk", "browser_download_url": format!("{BASE}beta/TremendousPreparator.apk")},
                {"name": "TremendousPreparator-arm64-v8a.apk", "browser_download_url": format!("{BASE}beta/TremendousPreparator-arm64-v8a.apk"), "digest": format!("sha256:{}", "a".repeat(64))},
                {"name": "TremendousPreparator-armeabi-v7a.apk", "browser_download_url": format!("{BASE}beta/TremendousPreparator-armeabi-v7a.apk")}
            ]
        });
        let got = newer(&rel, "0.2.0+120-fff0000", "aarch64", Pkg::Apk).unwrap();
        assert_eq!(got.version, "0.2.0+130-abc1234");
        assert_eq!(got.url, format!("{BASE}beta/TremendousPreparator-arm64-v8a.apk"));
        assert_eq!(got.sha256.as_deref(), Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"));
        assert_eq!(
            newer(&rel, "0.2.0+120-fff0000", "arm", Pkg::Apk).unwrap().url,
            format!("{BASE}beta/TremendousPreparator-armeabi-v7a.apk")
        );
        assert_eq!(
            newer(&rel, "0.2.0+120-fff0000", "x86_64", Pkg::Apk).unwrap().url,
            format!("{BASE}beta/TremendousPreparator.apk")
        );
        assert_eq!(newer(&rel, "0.2.0+130-abc1234", "aarch64", Pkg::Apk), None);
        let stable = serde_json::json!({
            "tag_name": "v0.3.0",
            "assets": [{"name": "TremendousPreparator.apk", "browser_download_url": format!("{BASE}v0.3.0/TremendousPreparator.apk")}]
        });
        assert_eq!(
            newer(&stable, "0.2.0", "aarch64", Pkg::Apk).unwrap().url,
            format!("{BASE}v0.3.0/TremendousPreparator.apk")
        );
        assert_eq!(newer(&stable, "0.3.0", "aarch64", Pkg::Apk), None);
        assert_eq!(build_number("0.2.0"), None);
        // Flatpak: il bundle x86_64, solo se c'è nella release
        let fp = serde_json::json!({"tag_name": "v0.3.0", "assets": [
            {"name": "TremendousPreparator.apk", "browser_download_url": format!("{BASE}v0.3.0/TremendousPreparator.apk")},
            {"name": "TremendousPreparator-x86_64.flatpak", "browser_download_url": format!("{BASE}v0.3.0/TremendousPreparator-x86_64.flatpak")}]});
        assert_eq!(
            newer(&fp, "0.2.0", "x86_64", Pkg::Flatpak).unwrap().url,
            format!("{BASE}v0.3.0/TremendousPreparator-x86_64.flatpak")
        );
        assert_eq!(newer(&stable, "0.2.0", "x86_64", Pkg::Flatpak), None);
        // su ARM a 64 bit il suo, mai quello x86_64
        assert_eq!(newer(&fp, "0.2.0", "aarch64", Pkg::Flatpak), None);
        let arm = serde_json::json!({"tag_name": "v0.3.0", "assets": [
            {"name": "TremendousPreparator-x86_64.flatpak", "browser_download_url": format!("{BASE}v0.3.0/TremendousPreparator-x86_64.flatpak")},
            {"name": "TremendousPreparator-aarch64.flatpak", "browser_download_url": format!("{BASE}v0.3.0/TremendousPreparator-aarch64.flatpak")}]});
        for a in ["x86_64", "aarch64"] {
            let u = newer(&arm, "0.2.0", a, Pkg::Flatpak).unwrap();
            assert_eq!(u.asset_name, format!("TremendousPreparator-{a}.flatpak"));
        }
        // Windows: l'installatore x86_64, mai il Flatpak o l'APK
        let all = serde_json::json!({"tag_name": "v0.3.0", "assets": [
            {"name": "TremendousPreparator.apk", "browser_download_url": format!("{BASE}v0.3.0/TremendousPreparator.apk")},
            {"name": "TremendousPreparator-x86_64.flatpak", "browser_download_url": format!("{BASE}v0.3.0/TremendousPreparator-x86_64.flatpak")},
            {"name": "TremendousPreparator-x86_64-setup.exe", "browser_download_url": format!("{BASE}v0.3.0/TremendousPreparator-x86_64-setup.exe")}]});
        let w = newer(&all, "0.2.0", "x86_64", Pkg::WinSetup).unwrap();
        assert_eq!(w.asset_name, "TremendousPreparator-x86_64-setup.exe");
        assert_eq!(
            newer(&all, "0.2.0", "x86_64", Pkg::Flatpak).unwrap().asset_name,
            "TremendousPreparator-x86_64.flatpak"
        );
        assert_eq!(newer(&fp, "0.2.0", "x86_64", Pkg::WinSetup), None);
        assert_eq!(newer(&all, "0.2.0", "aarch64", Pkg::WinSetup), None);
        assert_eq!(newer(&all, "0.2.0", "x86_64", Pkg::None), None);
        // URL fuori allowlist o con traversal sono rifiutati
        assert!(!allowed_download_url("https://evil.example/TremendousPreparator.apk"));
        assert!(!allowed_download_url("https://github.com/NerNerone/tremendouspreparator/releases/download/../x"));
        assert!(!allowed_download_url("http://github.com/NerNerone/tremendouspreparator/releases/download/v1/a.apk"));
        let evil = serde_json::json!({"tag_name": "v0.3.0", "assets": [
            {"name": "TremendousPreparator.apk", "browser_download_url": "https://evil.example/app.apk"}
        ]});
        assert!(newer(&evil, "0.2.0", "aarch64", Pkg::Apk).is_none());
        let sums =
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  TremendousPreparator-x86_64.flatpak\n";
        assert_eq!(
            parse_sha256sums(sums, "TremendousPreparator-x86_64.flatpak").as_deref(),
            Some("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        );
    }

    #[test]
    fn signed_manifest_checks_signature_channel_and_downgrade() {
        let (sk, pk) = prep_core::github::keygen_release();
        let (_, wrong_pk) = prep_core::github::keygen_release();
        let mut assets = std::collections::BTreeMap::new();
        let digest = "b".repeat(64);
        assets.insert("TremendousPreparator-x86_64.flatpak".into(), digest.clone());
        let m = prep_core::github::ReleaseManifest { version: "0.3.0".into(), channel: "stable".into(), assets };
        let bytes = serde_json::to_vec(&m).unwrap();
        let sig = prep_core::github::sign_release_manifest(&bytes, &sk).unwrap();
        // aggiornamento stabile valido
        assert_eq!(
            verify_signed_manifest(&bytes, &sig, &pk, "0.2.0", "0.3.0", "TremendousPreparator-x86_64.flatpak").unwrap(),
            digest
        );
        // chiave pubblica sbagliata
        assert!(verify_signed_manifest(
            &bytes,
            &sig,
            &wrong_pk,
            "0.2.0",
            "0.3.0",
            "TremendousPreparator-x86_64.flatpak"
        )
        .is_err());
        // downgrade / stessa versione
        assert!(
            verify_signed_manifest(&bytes, &sig, &pk, "0.3.0", "0.3.0", "TremendousPreparator-x86_64.flatpak").is_err()
        );
        assert!(
            verify_signed_manifest(&bytes, &sig, &pk, "0.4.0", "0.3.0", "TremendousPreparator-x86_64.flatpak").is_err()
        );
        // canale incrociato (manifest stabile su build beta)
        assert!(verify_signed_manifest(
            &bytes,
            &sig,
            &pk,
            "0.2.0+10-abc",
            "0.3.0",
            "TremendousPreparator-x86_64.flatpak"
        )
        .is_err());
        // asset mancante
        assert!(verify_signed_manifest(&bytes, &sig, &pk, "0.2.0", "0.3.0", "altro.flatpak").is_err());
    }

    #[test]
    fn a_failed_windows_update_is_not_asked_again_without_a_way_out() {
        let dir = std::env::temp_dir().join(format!("tp-upd-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("updates")).unwrap();
        assert!(!failed_before(&dir, "9.9.9"));
        std::fs::write(dir.join(ATTEMPT_FILE), "9.9.9").unwrap();
        // ancora la versione vecchia: il tentativo verso 9.9.9 non è riuscito
        assert!(failed_before(&dir, "9.9.9"));
        // una versione più nuova ancora: si prova di nuovo senza errore
        assert!(!failed_before(&dir, "9.9.10"));
        // riuscito: la versione installata è quella provata, il file sparisce
        std::fs::write(dir.join(ATTEMPT_FILE), crate::app::APP_VERSION).unwrap();
        assert!(!failed_before(&dir, "9.9.9"));
        assert!(!dir.join(ATTEMPT_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn content_length_and_filename_are_bounded() {
        assert_eq!(check_content_length(1024).unwrap(), 1024);
        assert_eq!(check_content_length(150_000_000).unwrap(), MAX_PREALLOC);
        assert!(check_content_length(MAX_UPDATE_BYTES + 1).is_err());
        assert!(check_content_length(u64::MAX).is_err());
        assert_eq!(
            safe_update_filename("TremendousPreparator-aarch64.flatpak", Pkg::Flatpak),
            "TremendousPreparator-aarch64.flatpak"
        );
        assert_eq!(safe_update_filename("../evil.flatpak", Pkg::Flatpak), "TremendousPreparator.flatpak");
        assert_eq!(safe_update_filename("a/b.flatpak", Pkg::Flatpak), "TremendousPreparator.flatpak");
        assert_eq!(safe_update_filename("anything.apk", Pkg::Apk), "aggiornamento.apk");
        assert_eq!(
            safe_update_filename("TremendousPreparator-x86_64-setup.exe", Pkg::WinSetup),
            "TremendousPreparator-x86_64-setup.exe"
        );
        assert_eq!(safe_update_filename("..\\evil-setup.exe", Pkg::WinSetup), "TremendousPreparator-setup.exe");
        assert_eq!(safe_update_filename("evil.exe", Pkg::WinSetup), "TremendousPreparator-setup.exe");
        assert_eq!(safe_update_filename("a.flatpak", Pkg::WinSetup), "TremendousPreparator-setup.exe");
    }

    #[test]
    fn recheck_update_interval_rollback_and_retry() {
        let now = 1_800_000_000i64;
        assert!(should_recheck_update(0, now));
        assert!(!should_recheck_update(now, now + UPDATE_RECHECK_SECS - 1));
        assert!(should_recheck_update(now, now + UPDATE_RECHECK_SECS));
        assert!(should_recheck_update(now + 100, now));
        let retry_mark = now.saturating_sub(UPDATE_RECHECK_SECS - UPDATE_RETRY_SECS);
        assert!(!should_recheck_update(retry_mark, now + 240));
        assert!(should_recheck_update(retry_mark, now + 300));
    }
}
