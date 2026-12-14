//! Funzioni di sistema su Windows: cartelle, apertura dei link, identità dell'app per le
//! notifiche (AppUserModelID registrato per l'utente, senza permessi di amministratore), notifiche
//! toast e lucchetto per una sola istanza del promemoria.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Identità dell'app per Windows: notifiche, barra delle applicazioni e collegamenti del menu Start
/// (lo stesso valore è nell'installatore, `windows/installer.nsi`).
pub const APP_ID: &str = "io.github.nernerone.TremendousPreparator";
pub const APP_NAME: &str = "Tremendous Preparator";

fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain(std::iter::once(0)).collect()
}

/// Cartella dei dati: `%APPDATA%\TremendousPreparator` (profilo dell'utente, la disinstallazione
/// chiede se cancellarla).
pub fn data_dir() -> PathBuf {
    std::env::var_os("APPDATA")
        .or_else(|| std::env::var_os("LOCALAPPDATA"))
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("AppData").join("Roaming")))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("TremendousPreparator")
}

/// Cartella Download dell'utente (anche se spostata altrove).
pub fn downloads_dir() -> Option<PathBuf> {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    let mut raw: windows_sys::core::PWSTR = std::ptr::null_mut();
    // SAFETY: SHGetKnownFolderPath scrive in `raw` una stringa da liberare con CoTaskMemFree
    let ok = unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT as _, std::ptr::null_mut(), &mut raw) };
    let out = if ok == 0 && !raw.is_null() {
        // SAFETY: stringa terminata da zero restituita dal sistema
        let len = (0..).take_while(|&i| unsafe { *raw.add(i) } != 0).count();
        let s = unsafe { std::slice::from_raw_parts(raw, len) };
        Some(PathBuf::from(String::from_utf16_lossy(s)))
    } else {
        None
    };
    if !raw.is_null() {
        // SAFETY: memoria allocata da SHGetKnownFolderPath
        unsafe { CoTaskMemFree(raw as _) };
    }
    out.or_else(|| std::env::var_os("USERPROFILE").map(|h| PathBuf::from(h).join("Downloads")))
}

/// Apre un indirizzo con il programma predefinito (nessuna shell di mezzo: `&` e `^` restano
/// nell'indirizzo).
pub fn open_url(url: &str) -> bool {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let op = wide("open");
    let file = wide(url);
    // SAFETY: stringhe terminate da zero che restano vive per tutta la chiamata
    let r = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    };
    // valori > 32: riuscita
    r as usize > 32
}

/// Scrive un valore stringa sotto `HKEY_CURRENT_USER\<key>`.
fn reg_set(key: &str, name: &str, value: &str) -> bool {
    use windows_sys::Win32::System::Registry::{RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    let k = wide(key);
    let n = wide(name);
    let v = wide(value);
    // SAFETY: stringhe terminate da zero; la lunghezza in byte comprende lo zero finale
    let r = unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, k.as_ptr(), n.as_ptr(), REG_SZ, v.as_ptr() as _, (v.len() * 2) as u32)
    };
    r == 0
}

/// Identità dell'app per il processo (barra delle applicazioni e notifiche) e registrazione per
/// l'utente del nome e dell'icona che Windows mostra sulle notifiche. `icon` è un PNG già su disco.
pub fn register_app(icon: Option<&Path>) {
    use windows_sys::Win32::UI::Shell::SetCurrentProcessExplicitAppUserModelID;
    let id = wide(APP_ID);
    // SAFETY: stringa terminata da zero
    unsafe { SetCurrentProcessExplicitAppUserModelID(id.as_ptr()) };
    let key = format!("Software\\Classes\\AppUserModelId\\{APP_ID}");
    reg_set(&key, "DisplayName", APP_NAME);
    if let Some(p) = icon {
        reg_set(&key, "IconUri", &p.to_string_lossy());
    }
}

/// Notifica toast; `on_click` parte se la si tocca mentre il processo è vivo.
pub fn notify(title: &str, body: &str, on_click: impl Fn() + Send + 'static) -> Result<(), String> {
    use tauri_winrt_notification::Toast;
    Toast::new(APP_ID)
        .title(title)
        .text1(body)
        .on_activated(move |_| {
            on_click();
            Ok(())
        })
        .show()
        .map_err(|e| e.to_string())
}

/// Lucchetto di sistema (mutex con nome): finché esiste, un secondo processo con lo stesso nome
/// non parte. Si libera da solo alla fine del processo.
pub struct NamedLock(windows_sys::Win32::Foundation::HANDLE);

impl Drop for NamedLock {
    fn drop(&mut self) {
        // SAFETY: handle ottenuto da CreateMutexW e non ancora chiuso
        unsafe { windows_sys::Win32::Foundation::CloseHandle(self.0) };
    }
}

pub fn named_lock(name: &str) -> Option<NamedLock> {
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    // «Local\»: vale per la sessione dell'utente
    let n = wide(format!("Local\\{name}"));
    // SAFETY: nome terminato da zero; attributi nulli = predefiniti
    let h = unsafe { CreateMutexW(std::ptr::null(), 0, n.as_ptr()) };
    if h.is_null() {
        return None;
    }
    // SAFETY: nessun'altra chiamata di sistema tra CreateMutexW e GetLastError
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        // SAFETY: handle appena aperto
        unsafe { CloseHandle(h) };
        return None;
    }
    Some(NamedLock(h))
}

/// Icona mostrata da Windows sulle notifiche (PNG nella cartella dei dati).
const ICON: &[u8] = include_bytes!("../../../flatpak/icon-128.png");

/// [`register_app`] con l'icona dell'app copiata nella cartella dei dati.
pub fn register_with_icon(data_dir: &Path) {
    let p = data_dir.join("appicon").join("windows-128.png");
    let ok = std::fs::metadata(&p).is_ok_and(|m| m.len() == ICON.len() as u64)
        || (std::fs::create_dir_all(data_dir.join("appicon")).is_ok() && std::fs::write(&p, ICON).is_ok());
    register_app(ok.then_some(p.as_path()));
}

/// Aggiornamento: avvia l'installatore scaricato (e verificato) in modo silenzioso, chiedendogli di
/// riaprire l'app alla fine, e ferma il promemoria; l'app poi si chiude, così l'eseguibile si può
/// sostituire. `Ok(true)`: installatore avviato.
pub fn run_setup(setup: &Path, data_dir: &Path) -> Result<bool, String> {
    crate::desktop_reminder::stop_daemon(data_dir);
    std::process::Command::new(setup)
        .args(["/S", "/RIAVVIA"])
        .spawn()
        .map(|_| true)
        .map_err(|e| format!("impossibile avviare l'installatore: {e}"))
}
