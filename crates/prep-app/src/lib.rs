//! Tremendous Preparator — interfaccia Slint (Material 3) sul nucleo `prep-core`.
//! Stessa base per Android, desktop (Linux, Windows) e browser (WebAssembly).

pub mod bundled {
    include!(concat!(env!("OUT_DIR"), "/bundled.rs"));
}

slint::include_modules!();

mod app;
#[cfg(all(target_os = "linux", not(target_arch = "wasm32")))]
mod appicon;
mod crash;
mod demo;
#[cfg(target_os = "linux")]
mod deskfocus;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
mod desktop_files;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
pub mod desktop_reminder;
mod direct;
#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32"), not(windows)))]
mod flatpak;
mod net;
#[cfg(not(target_arch = "wasm32"))]
mod ocr;
mod palette;
mod periodic;
mod photo;
mod strade;
#[cfg(target_arch = "wasm32")]
mod web;
#[cfg(windows)]
pub mod win;
#[cfg(target_os = "linux")]
mod wl_clipboard;

pub use app::{run, APP_VERSION};

/// Font incorporati: Roboto (stile Material) come principale e DejaVu Sans come fallback
/// per simboli che Roboto o i font di sistema non hanno (⇌ ∝ ≃, pedici e apici, …).
/// Vanno scritti su disco e indicati in SLINT_FONT_PATH prima che Slint carichi i font.
#[cfg(not(target_arch = "wasm32"))]
const FONTS: &[(&str, &[u8])] = &[
    ("Roboto-Regular.ttf", include_bytes!("../fonts/Roboto-Regular.ttf")),
    ("Roboto-Medium.ttf", include_bytes!("../fonts/Roboto-Medium.ttf")),
    ("Roboto-SemiBold.ttf", include_bytes!("../fonts/Roboto-SemiBold.ttf")),
    ("Roboto-Bold.ttf", include_bytes!("../fonts/Roboto-Bold.ttf")),
    ("DejaVuSans.ttf", include_bytes!("../fonts/DejaVuSans.ttf")),
    ("DejaVuSans-Bold.ttf", include_bytes!("../fonts/DejaVuSans-Bold.ttf")),
];

#[cfg(not(target_arch = "wasm32"))]
pub fn install_fonts(data_dir: &std::path::Path) {
    if std::env::var_os("SLINT_FONT_PATH").is_some() {
        return;
    }
    let dir = data_dir.join("fonts");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let mut paths = Vec::new();
    for (name, bytes) in FONTS {
        let p = dir.join(name);
        let same = std::fs::metadata(&p).map(|m| m.len() == bytes.len() as u64).unwrap_or(false);
        if same || std::fs::write(&p, bytes).is_ok() {
            paths.push(p);
        }
    }
    // l'ordine conta: il primo è il font principale, gli altri fanno da fallback
    if let Ok(v) = std::env::join_paths(paths) {
        std::env::set_var("SLINT_FONT_PATH", v);
    }
}

#[cfg(target_os = "android")]
static ANDROID_APP: std::sync::OnceLock<slint::android::AndroidApp> = std::sync::OnceLock::new();

#[cfg(target_os = "android")]
fn with_android_jni<T>(
    f: impl FnOnce(&mut jni::JNIEnv<'_>, &jni::objects::JObject<'_>) -> Result<T, jni::errors::Error>,
) -> Result<T, String> {
    let app = ANDROID_APP.get().ok_or("attività non pronta")?;
    // SAFETY: puntatori validi per tutta la vita del processo, forniti da android-activity
    let vm = unsafe { jni::JavaVM::from_raw(app.vm_as_ptr() as *mut jni::sys::JavaVM) }.map_err(|e| e.to_string())?;
    let mut env = vm.attach_current_thread().map_err(|e| e.to_string())?;
    // with_local_frame rilascia tutti i riferimenti locali anche sul thread android_main permanentemente allegato
    let res = env.with_local_frame(16, |env| {
        let activity = unsafe { jni::objects::JObject::from_raw(app.activity_as_ptr() as jni::sys::jobject) };
        let r = f(env, &activity);
        // non lasciare mai l'oggetto Activity nel local frame da distruggere: dimenticalo dopo l'uso
        std::mem::forget(activity);
        r
    });
    if res.is_err() {
        let _ = env.exception_clear();
    }
    res.map_err(|e| e.to_string())
}

/// Apre il selettore di file di sistema (MainActivity.pickContentPack): il file scelto
/// viene copiato da Java in files/import/, dove l'app lo trova e lo importa.
#[cfg(target_os = "android")]
pub(crate) fn android_pick_pack() -> Result<(), String> {
    with_android_jni(|env, activity| {
        env.call_method(activity, "pickContentPack", "()V", &[])?;
        Ok(())
    })
}

/// Selettore di un file qualsiasi (pagina «Contenuti»): Java lo copia in files/import/ come
/// `file-<ora>--<nome originale>`.
#[cfg(target_os = "android")]
pub(crate) fn android_pick_file() -> Result<(), String> {
    android_call("pickContentFile", None)
}

/// Fa scegliere dove salvare il file `path` (selettore «Salva» di sistema) e lo copia lì.
#[cfg(target_os = "android")]
pub(crate) fn android_save_file(path: &std::path::Path, name: &str) -> Result<(), String> {
    android_call("saveFile", Some(&format!("{}\n{name}", path.display())))
}

/// Fa scegliere una cartella e ci salva i file `(percorso, nome, tipo)` (poi tolti dall'app).
#[cfg(target_os = "android")]
pub(crate) fn android_save_files(files: &[(std::path::PathBuf, String, &str)]) -> Result<(), String> {
    let arg: Vec<String> = files.iter().map(|(p, n, t)| format!("{}\t{n}\t{t}", p.display())).collect();
    android_call("saveFilesToFolder", Some(&arg.join("\n")))
}

/// Chiama un metodo `void` di MainActivity, con un argomento stringa facoltativo.
#[cfg(target_os = "android")]
fn android_call(method: &str, arg: Option<&str>) -> Result<(), String> {
    with_android_jni(|env, activity| {
        match arg {
            Some(a) => {
                let js = env.new_string(a)?;
                env.call_method(activity, method, "(Ljava/lang/String;)V", &[(&js).into()])?;
            }
            None => {
                env.call_method(activity, method, "()V", &[])?;
            }
        }
        Ok(())
    })
}

/// Notifica fissa della sessione di studio (Android; JSON, vedi StudyNotify.java).
pub(crate) fn study_notify(json: &str) {
    #[cfg(target_os = "android")]
    let _ = android_call("studyNotify", Some(json));
    // prove sul computer (solo debug): PREP_NOTIFY_LOG=1 stampa lo stato mandato alla notifica
    #[cfg(not(target_os = "android"))]
    if cfg!(debug_assertions) && std::env::var_os("PREP_NOTIFY_LOG").is_some() {
        eprintln!("notifica: {json}");
    }
}

/// Il mezzo delle notifiche è stato ridisegnato (Android): quella del piano di oggi si aggiorna.
pub(crate) fn notify_car() {
    #[cfg(target_os = "android")]
    let _ = android_call("notifyCar", None);
}

/// Permesso delle notifiche (Android), se manca.
pub(crate) fn ask_notify() {
    #[cfg(target_os = "android")]
    let _ = android_call("askNotify", None);
}

/// Notifica di sistema immediata (Android, browser): titolo e testo separati da un a capo.
pub(crate) fn notify_now(text: &str) {
    #[cfg(target_os = "android")]
    let _ = android_call("notifyNow", Some(text));
    #[cfg(target_arch = "wasm32")]
    web::notify(text);
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    let _ = text;
}

/// Selettore di immagini di sistema (Android): l'immagine arriva in `import/<kind>-….photo`.
#[cfg(target_os = "android")]
pub(crate) fn android_pick_photo(kind: &str) -> Result<(), String> {
    android_call("pickPhoto", Some(kind))
}

/// Comandi al collegamento Bluetooth (MainActivity → BtLink): "btListen", "btScan",
/// "btConnect" (indirizzo), "btClose".
pub(crate) fn bt_cmd(method: &str, arg: Option<&str>) {
    #[cfg(target_os = "android")]
    let _ = android_call(method, arg);
    #[cfg(not(target_os = "android"))]
    let _ = (method, arg);
}

/// Manda un messaggio sul collegamento Bluetooth aperto.
pub(crate) fn bt_send(data: &[u8]) {
    #[cfg(target_os = "android")]
    let _ = with_android_jni(|env, activity| {
        let arr = env.byte_array_from_slice(data)?;
        env.call_method(activity, "btSend", "([B)V", &[(&arr).into()])?;
        Ok(())
    });
    #[cfg(not(target_os = "android"))]
    let _ = data;
}

/// Eventi del collegamento Bluetooth da Java (BtLink.nativeBt).
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_io_github_nernerone_tremendouspreparator_BtLink_nativeBt<'l>(
    mut env: jni::JNIEnv<'l>,
    _class: jni::objects::JClass<'l>,
    kind: jni::sys::jint,
    text: jni::objects::JString<'l>,
    data: jni::objects::JByteArray<'l>,
) {
    let text: String = match env.get_string(&text) {
        Ok(s) => s.into(),
        Err(_) => {
            let _ = env.exception_clear();
            String::new()
        }
    };
    let data = match env.convert_byte_array(&data) {
        Ok(b) => b,
        Err(_) => {
            let _ = env.exception_clear();
            Vec::new()
        }
    };
    let _ = slint::invoke_from_event_loop(move || app::on_bt_event(kind, text, data));
}

/// Tonalità dei colori di sistema (Material You, Android 12+), vedi `palette`.
pub(crate) fn system_tones() -> Option<Vec<u32>> {
    #[cfg(target_os = "android")]
    {
        let r = with_android_jni(|env, activity| {
            let obj = env.call_method(activity, "systemTones", "()[I", &[])?.l()?;
            let arr = jni::objects::JIntArray::from(obj);
            let n = env.get_array_length(&arr)? as usize;
            let mut buf = vec![0i32; n];
            env.get_int_array_region(&arr, 0, &mut buf)?;
            Ok(buf.into_iter().map(|x| x as u32).collect::<Vec<u32>>())
        });
        return r.ok().filter(|v| v.len() >= 65);
    }
    #[cfg(not(target_os = "android"))]
    None
}

/// Apre un indirizzo nel browser di sistema.
pub(crate) fn open_url(url: &str) -> bool {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return false;
    }
    #[cfg(target_os = "android")]
    return android_call("openUrl", Some(url)).is_ok();
    #[cfg(target_arch = "wasm32")]
    return web::open_url(url);
    #[cfg(windows)]
    return win::open_url(url);
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32"), not(windows)))]
    return std::process::Command::new("xdg-open").arg(url).spawn().is_ok();
}

/// Apre la condivisione di sistema con un testo (Android, browser); `false` se non c'è.
pub(crate) fn share_text(text: &str) -> bool {
    #[cfg(target_os = "android")]
    return android_call("shareText", Some(text)).is_ok();
    #[cfg(target_arch = "wasm32")]
    return web::share_text(text);
    #[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
    {
        let _ = text;
        false
    }
}

/// Chiama un metodo di MainActivity che restituisce una stringa (argomento stringa facoltativo).
#[cfg(target_os = "android")]
fn android_call_str(method: &str, arg: Option<&str>) -> Result<String, String> {
    with_android_jni(|env, activity| {
        let obj = match arg {
            Some(a) => {
                let js = env.new_string(a)?;
                env.call_method(activity, method, "(Ljava/lang/String;)Ljava/lang/String;", &[(&js).into()])
            }
            None => env.call_method(activity, method, "()Ljava/lang/String;", &[]),
        }?
        .l()?;
        let js = jni::objects::JString::from(obj);
        let out: String = env.get_string(&js)?.into();
        Ok(out)
    })
}

/// Modalità concentrazione (Android, `FocusService.java`). Su desktop e web non c'è; con
/// `PREP_FOCUS_FAKE` il desktop finge di averla, per le prove dell'interfaccia.
pub(crate) mod focus {
    /// prove dell'interfaccia sul computer: `PREP_FOCUS_FAKE` finge Android (solo debug)
    fn fake() -> Option<String> {
        if cfg!(debug_assertions) && !cfg!(target_os = "android") {
            std::env::var("PREP_FOCUS_FAKE").ok()
        } else {
            None
        }
    }

    /// Disponibile su questo dispositivo: Android, o Linux con accesso ai programmi del sistema
    /// (nel Flatpak con il permesso `org.freedesktop.Flatpak`, vedi `deskfocus`).
    pub fn available() -> bool {
        if fake().is_some() {
            return true;
        }
        #[cfg(target_os = "linux")]
        return super::deskfocus::available();
        #[cfg(not(target_os = "linux"))]
        cfg!(target_os = "android")
    }

    /// Sul computer (non Android): la pillola flottante e i controlli sono dell'app.
    pub fn desktop() -> bool {
        cfg!(target_os = "linux") && fake().is_none()
    }

    /// Permessi e stato in JSON (vedi `MainActivity.focusState`).
    pub fn state() -> Option<String> {
        #[cfg(target_os = "android")]
        return super::android_call_str("focusState", None).ok();
        #[cfg(not(target_os = "android"))]
        // PREP_FOCUS_FAKE=restricted: come un APK installato da file su Android 13+;
        // PREP_FOCUS_FAKE=active: concentrazione già in corso (16 minuti alla fine);
        // PREP_FOCUS_FAKE=many: in corso e con tante app permesse (gli elenchi lunghi)
        if let Some(v) = fake() {
            let r = v == "restricted";
            let on = v == "active" || v == "many";
            let until = if on { chrono::Utc::now().timestamp_millis() + 962_000 } else { 0 };
            let allowed = if v == "many" {
                (1..=24).map(|i| format!(r#""app.prova{i:02}""#)).collect::<Vec<_>>().join(",")
            } else {
                r#""org.wikipedia""#.into()
            };
            Some(format!(
                r#"{{"usage":{},"restricted":{r},"overlay":{on},"until":{until},"armed":{on},"session":{},"active":{on},"allowed":[{allowed}]}}"#,
                !r,
                i32::from(on)
            ))
        } else {
            #[cfg(target_os = "linux")]
            return Some(super::deskfocus::state_json());
            #[cfg(not(target_os = "linux"))]
            None
        }
    }

    /// App avviabili con icona (JSON, vedi `MainActivity.focusApps`).
    pub fn apps() -> Option<String> {
        #[cfg(target_os = "android")]
        return super::android_call_str("focusApps", None).ok();
        #[cfg(not(target_os = "android"))]
        if fake().as_deref() == Some("many") {
            let v: Vec<_> = (1..=24).map(|i| format!(r#"{{"p":"app.prova{i:02}","l":"App di prova {i}"}}"#)).collect();
            Some(format!("[{}]", v.join(",")))
        } else if fake().is_some() {
            Some(r#"[{"p":"org.wikipedia","l":"Wikipedia"},{"p":"com.google.android.calculator","l":"Calcolatrice"},{"p":"com.instagram.android","l":"Instagram"},{"p":"com.spotify.music","l":"Spotify"},{"p":"org.mozilla.firefox","l":"Firefox"}]"#.to_string())
        } else {
            #[cfg(target_os = "linux")]
            return Some(super::deskfocus::apps_json());
            #[cfg(not(target_os = "linux"))]
            None
        }
    }

    fn call(method: &str, arg: Option<&str>) {
        #[cfg(target_os = "android")]
        let _ = super::android_call(method, arg);
        #[cfg(not(target_os = "android"))]
        let _ = (method, arg);
    }

    /// Avvia il blocco: `{"until": ms, "allowed": [...]}`.
    pub fn start(json: &str) {
        #[cfg(target_os = "linux")]
        if fake().is_none() {
            super::deskfocus::start(json);
        }
        call("focusStart", Some(json));
    }

    /// Stato della sessione di studio: 0 ferma, 1 in pista, 2 pit stop.
    pub fn session(state: i32) {
        #[cfg(target_os = "linux")]
        if fake().is_none() {
            super::deskfocus::session(state);
        }
        call("focusSession", Some(&state.to_string()));
    }

    /// Interruzione forzata (il malus lo applica l'app): il telefono o il computer si sbloccano.
    pub fn stop() {
        #[cfg(target_os = "linux")]
        if fake().is_none() {
            super::deskfocus::stop();
        }
        call("focusBreak", None);
    }

    /// Apre le impostazioni di un permesso: "usage", "overlay", "appinfo", "dnd".
    pub fn permission(kind: &str) {
        call("focusPermission", Some(kind));
    }

    /// Pedaggio sulle app che distraggono (solo Android, vedi `TollService.java`).
    pub fn toll(json: &str) {
        call("tollSet", Some(json));
    }

    pub fn launch(pkg: &str) {
        #[cfg(target_os = "linux")]
        if fake().is_none() {
            super::deskfocus::launch(pkg);
        }
        call("launchApp", Some(pkg));
    }

    pub fn dial() {
        call("dialPhone", None);
    }
}

/// Nome del pacchetto Android (applicationId) del processo, da /proc/self/cmdline
/// (i processi secondari si chiamano «pacchetto:nome»).
#[cfg(target_os = "android")]
fn android_package() -> String {
    let raw = std::fs::read("/proc/self/cmdline").unwrap_or_default();
    let name = raw.split(|b| *b == 0 || *b == b':').next().unwrap_or_default();
    String::from_utf8_lossy(name).into_owned()
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(android_app: slint::android::AndroidApp) {
    let _ = ANDROID_APP.set(android_app.clone());
    let dir = android_app
        .internal_data_path()
        .unwrap_or_else(|| std::path::PathBuf::from(format!("/data/data/{}/files", android_package())));
    install_fonts(&dir);
    // tornata in primo piano: i collegamenti ai relay si verificano subito (in sottofondo il
    // sistema può aver tagliato la rete senza chiuderli)
    slint::android::init_with_event_listener(android_app, |e| {
        use slint::android::android_activity::{MainEvent, PollEvent};
        if matches!(e, PollEvent::Main(MainEvent::Resume { .. })) {
            crate::app::on_resumed();
        }
        // in sottofondo Android può chiudere l'app quando vuole: non è un crash della vista a pixel
        if matches!(e, PollEvent::Main(MainEvent::Pause)) {
            crate::app::on_paused();
        }
    })
    .expect("init backend Android");
    if let Err(e) = run(dir) {
        eprintln!("errore: {e}");
    }
}

/// Avvio nel browser: prima si ricaricano i dati salvati in IndexedDB, poi parte l'interfaccia
/// (la pagina deve contenere `<canvas id="canvas">`).
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn wasm_start() {
    std::panic::set_hook(Box::new(|info| web::log(&info.to_string())));
    wasm_bindgen_futures::spawn_local(async {
        web::init_storage().await;
        if let Err(e) = run(std::path::PathBuf::from(web::DATA_ROOT)) {
            web::log(&format!("errore: {e}"));
        }
    });
}

/// Icone scure nella barra di stato quando sotto c'è un fondo chiaro.
#[cfg(target_os = "android")]
pub(crate) fn light_bars(light: bool) {
    let _ = with_android_jni(|env, activity| {
        env.call_method(activity, "lightBars", "(Z)V", &[light.into()])?;
        Ok(())
    });
}

#[cfg(not(target_os = "android"))]
pub(crate) fn light_bars(_: bool) {}

/// «Rimuovi animazioni» delle opzioni di Android (durata delle animazioni a zero).
#[cfg(target_os = "android")]
pub(crate) fn system_reduce_motion() -> bool {
    with_android_jni(|env, activity| {
        let cr = env.call_method(activity, "getContentResolver", "()Landroid/content/ContentResolver;", &[])?.l()?;
        let name = env.new_string("animator_duration_scale")?;
        let v = env
            .call_static_method(
                "android/provider/Settings$Global",
                "getFloat",
                "(Landroid/content/ContentResolver;Ljava/lang/String;F)F",
                &[(&cr).into(), (&name).into(), 1.0f32.into()],
            )?
            .f()?;
        Ok(v == 0.0)
    })
    .unwrap_or(false)
}

#[cfg(not(target_os = "android"))]
pub(crate) fn system_reduce_motion() -> bool {
    false
}

/// Passa l'APK all'installatore di sistema (classe Java `Updater`).
#[cfg(target_os = "android")]
pub(crate) fn install_apk(path: &std::path::Path) -> Result<(), String> {
    let msg = with_android_jni(|env, activity| {
        // le classi dell'app si caricano con il class loader dell'attività
        let loader = env.call_method(activity, "getClassLoader", "()Ljava/lang/ClassLoader;", &[])?.l()?;
        let name = env.new_string("io.github.nernerone.tremendouspreparator.Updater")?;
        let class =
            env.call_method(&loader, "loadClass", "(Ljava/lang/String;)Ljava/lang/Class;", &[(&name).into()])?.l()?;
        let class = jni::objects::JClass::from(class);
        let p = env.new_string(path.to_string_lossy())?;
        let out = env
            .call_static_method(
                &class,
                "install",
                "(Landroid/app/Activity;Ljava/lang/String;)Ljava/lang/String;",
                &[activity.into(), (&p).into()],
            )?
            .l()?;
        let msg: String = env.get_string(&jni::objects::JString::from(out))?.into();
        Ok(msg)
    })?;
    if msg.is_empty() {
        Ok(())
    } else {
        Err(msg)
    }
}

#[cfg(not(target_os = "android"))]
#[allow(dead_code)]
pub(crate) fn install_apk(_: &std::path::Path) -> Result<(), String> {
    Err("disponibile solo su Android".into())
}
