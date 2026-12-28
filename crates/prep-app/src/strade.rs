//! La rete per le strade dello study day ([`prep_core::strade`]), con le buone maniere verso i
//! servizi pubblici che si usano: quante richieste insieme, quanto fra l'una e l'altra, un tetto al
//! giorno, e quando un servizio dice «piano» o non risponde lo si lascia in pace. Nel browser le
//! stesse regole sono in `web/strade.js`.

use prep_core::strade::{luoghi, Errore, Immagine, Posto, Richiesta, Servizi};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

static VELOX: &[u8] = include_bytes!("../assets/strade/velox.z");

/// Chi porta la rete e dice a che punto si è.
struct Mondo<F: Fn(f64, &str)> {
    stop: Arc<AtomicBool>,
    dillo: F,
}

impl<F: Fn(f64, &str)> Servizi for Mondo<F> {
    fn prendi(
        &self,
        r: Vec<Richiesta>,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Vec<Option<Vec<u8>>>> + '_>> {
        #[cfg(not(target_arch = "wasm32"))]
        return Box::pin(std::future::ready(imp::prendi(&r, &self.stop)));
        #[cfg(target_arch = "wasm32")]
        Box::pin(imp::prendi(r, &self.stop))
    }

    fn immagine(&self, b: &[u8]) -> Option<Immagine> {
        decode_tile(b)
    }

    fn avanti(&self, q: f64, cosa: &str) -> bool {
        let si = !self.stop.load(Ordering::Relaxed);
        if si {
            (self.dillo)(q, cosa);
        }
        si
    }

    fn velox(&self) -> Vec<[f64; 2]> {
        luoghi::apri(VELOX).map(|s| luoghi::velox(&s)).unwrap_or_default()
    }
}

fn decode_tile(b: &[u8]) -> Option<Immagine> {
    const MAX_DIM: u32 = 1024;
    const MAX_ALLOC: u64 = 16 * 1024 * 1024;
    let make_limits = || {
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(MAX_DIM);
        limits.max_image_height = Some(MAX_DIM);
        limits.max_alloc = Some(MAX_ALLOC);
        limits
    };
    let mut r = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?;
    r.limits(make_limits());
    let (w, h) = r.into_dimensions().ok()?;
    if w == 0 || w != h || w > MAX_DIM {
        return None;
    }
    let mut r = image::ImageReader::new(std::io::Cursor::new(b)).with_guessed_format().ok()?;
    r.limits(make_limits());
    let i = r.decode().ok()?.to_rgb8();
    Some(Immagine { lato: i.width() as usize, rgb: i.into_raw() })
}

/// Prepara la strada in sottofondo: `dillo` a ogni passo, `fatto` alla fine (sul thread di lavoro).
pub fn prepara(
    da: Posto,
    a: Posto,
    stop: Arc<AtomicBool>,
    dillo: impl Fn(f64, &str) + Send + 'static,
    fatto: impl FnOnce(Result<Vec<u8>, Errore>) + Send + 'static,
) {
    // il lavoro nasce già sul thread giusto: dentro ha cose che non si passano da uno all'altro
    let tutto = move || async move {
        let r = prep_core::strade::prepara(&da, &a, &Mondo { stop, dillo }).await;
        fatto(r);
    };
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen_futures::spawn_local(tutto());

    #[cfg(not(target_arch = "wasm32"))]
    std::thread::spawn(move || {
        use std::future::Future;
        use std::task::{Context, Waker};
        // qui ogni richiesta blocca il thread: il lavoro è già finito al primo giro
        let mut f = std::pin::pin!(tutto());
        while f.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending() {}
    });
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(module = "/web/strade.js")]
    extern "C" {
        async fn prendi_js(url: &str, corpo: Option<String>, pezzo: Option<String>) -> JsValue;
    }

    pub async fn prendi(r: Vec<Richiesta>, stop: &AtomicBool) -> Vec<Option<Vec<u8>>> {
        // partono tutte: le mette in fila la pagina, servizio per servizio
        let v = js_sys::Array::new();
        for q in r {
            if stop.load(Ordering::Relaxed) {
                break;
            }
            v.push(&wasm_bindgen_futures::future_to_promise(async move {
                Ok(prendi_js(&q.url, q.corpo, q.pezzo.map(|(a, b)| format!("bytes={a}-{b}"))).await)
            }));
        }
        let v = wasm_bindgen_futures::JsFuture::from(js_sys::Promise::all(&v)).await.unwrap_or(JsValue::NULL);
        js_sys::Array::from(&v)
            .iter()
            .map(|b| (!b.is_null() && !b.is_undefined()).then(|| js_sys::Uint8Array::new(&b).to_vec()))
            .collect()
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;
    use std::collections::HashMap;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Mutex;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    /// Le regole di un servizio: richieste insieme, millisecondi fra due partenze, tetto al giorno,
    /// secondi d'attesa.
    pub(super) struct Regole {
        insieme: usize,
        passo: u64,
        giorno: u32,
        limite: u64,
    }

    pub(super) fn regole(host: &str) -> Regole {
        let (insieme, passo, giorno, limite) = match host {
            // regola FOSSGIS: al massimo una al secondo
            "valhalla1.openstreetmap.de" => (1, 1100, 60, 40),
            // regola OpenFreeMap: 4 insieme, 3000 tessere e 50 MB per volta
            "tiles.openfreemap.org" => (4, 60, 1500, 25),
            "tiles.maps.eox.at" => (2, 150, 400, 15),
            "esa-worldcover.s3.eu-central-1.amazonaws.com" | "s3.amazonaws.com" => (2, 100, 120, 20),
            _ => (1, 1000, 50, 20),
        };
        Regole { insieme, passo, giorno, limite }
    }

    /// Come sta un servizio, da quando l'app è aperta.
    #[derive(Default)]
    pub(super) struct Stato {
        giorno: u64,
        oggi: u32,
        prossima: Option<Instant>,
        fermo: Option<Instant>,
        male: u32,
    }

    impl Stato {
        /// Prenota la partenza: fra quanto si può, o `None` se oggi basta così o il servizio riposa.
        pub(super) fn prenota(&mut self, r: &Regole, now: Instant, giorno: u64) -> Option<Duration> {
            if self.fermo.is_some_and(|f| now < f) {
                return None;
            }
            if self.giorno != giorno {
                (self.giorno, self.oggi) = (giorno, 0);
            }
            if self.oggi >= r.giorno {
                return None;
            }
            self.oggi += 1;
            let v = self.prossima.map_or(now, |p| p.max(now));
            self.prossima = Some(v + Duration::from_millis(r.passo));
            Some(v - now)
        }

        /// Com'è andata (0 = nessuna risposta); `true` = si può riprovare fra poco.
        pub(super) fn esito(&mut self, stato: u16, dopo: Option<u64>, now: Instant) -> bool {
            let riposa = |s: u64| Some(now + Duration::from_secs(s));
            match stato {
                200 | 206 => {
                    self.male = 0;
                    return false;
                }
                400 | 404 => return false,
                401 | 403 => {
                    self.fermo = riposa(3600);
                    return false;
                }
                _ => self.male += 1,
            }
            if stato == 429 || stato == 503 && dopo.is_some() {
                // si obbedisce, non si insiste
                self.fermo = riposa(dopo.unwrap_or(60).clamp(30, 3600) * u64::from(self.male.min(8)));
                return false;
            }
            if self.male >= 4 {
                self.fermo = riposa(900);
                return false;
            }
            true
        }
    }

    static STATI: Mutex<Option<HashMap<String, Stato>>> = Mutex::new(None);

    fn con<T>(host: &str, f: impl FnOnce(&mut Stato) -> T) -> T {
        let mut g = STATI.lock().unwrap_or_else(|e| e.into_inner());
        f(g.get_or_insert_with(HashMap::new).entry(host.into()).or_default())
    }

    /// Una richiesta sola: stato, risposta, secondi detti da Retry-After.
    fn grezza(q: &Richiesta, limite: u64) -> (u16, Vec<u8>, Option<u64>) {
        const CHI: &str = concat!("TremendousPreparator/", env!("CARGO_PKG_VERSION"));
        static AGENTE: std::sync::OnceLock<ureq::Agent> = std::sync::OnceLock::new();
        let agente = AGENTE.get_or_init(|| {
            ureq::Agent::config_builder().https_only(true).http_status_as_error(false).build().new_agent()
        });
        let attesa = Some(Duration::from_secs(limite));
        let r = match &q.corpo {
            Some(c) => {
                let r = agente.post(&q.url).config().timeout_global(attesa).build();
                r.header("User-Agent", CHI)
                    .header("X-Client-Id", "TremendousPreparator")
                    .header("Content-Type", "application/json")
                    .send(c.as_str())
            }
            None => {
                let r = agente.get(&q.url).config().timeout_global(attesa).build().header("User-Agent", CHI);
                match q.pezzo {
                    Some((a, b)) => r.header("Range", format!("bytes={a}-{b}")),
                    None => r,
                }
                .call()
            }
        };
        let Ok(mut r) = r else { return (0, vec![], None) };
        let dopo = r.headers().get("retry-after").and_then(|v| v.to_str().ok()?.trim().parse().ok());
        let stato = r.status().as_u16();
        if !matches!(stato, 200 | 206) {
            return (stato, vec![], dopo);
        }
        match r.body_mut().with_config().limit(20_000_000).read_to_vec() {
            Ok(b) => (stato, b, dopo),
            Err(_) => (0, vec![], None),
        }
    }

    fn host(url: &str) -> &str {
        url.split('/').nth(2).unwrap_or("")
    }

    fn una(q: &Richiesta, r: &Regole, stop: &AtomicBool) -> Option<Vec<u8>> {
        // si aspetta a piccoli passi, che «Annulla» valga subito
        let aspetta = |d: Duration| {
            let fine = Instant::now() + d;
            while Instant::now() < fine && !stop.load(Ordering::Relaxed) {
                std::thread::sleep((fine - Instant::now()).min(Duration::from_millis(100)));
            }
        };
        for giro in 0..3u64 {
            let giorno = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400);
            aspetta(con(host(&q.url), |s| s.prenota(r, Instant::now(), giorno))?);
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            let (stato, b, dopo) = grezza(q, r.limite);
            let ancora = con(host(&q.url), |s| s.esito(stato, dopo, Instant::now()));
            if matches!(stato, 200 | 206) {
                return Some(b);
            }
            if !ancora || giro == 2 {
                return None;
            }
            aspetta(Duration::from_secs(2 + giro * 6));
        }
        None
    }

    pub fn prendi(r: &[Richiesta], stop: &AtomicBool) -> Vec<Option<Vec<u8>>> {
        let mut per: HashMap<&str, Vec<usize>> = HashMap::new();
        for (i, q) in r.iter().enumerate() {
            per.entry(host(&q.url)).or_default().push(i);
        }
        let fatte: Vec<Mutex<Option<Vec<u8>>>> = r.iter().map(|_| Mutex::new(None)).collect();
        std::thread::scope(|sc| {
            for (h, v) in &per {
                let prossima = Arc::new(AtomicUsize::new(0));
                for _ in 0..regole(h).insieme.min(v.len()) {
                    let (prossima, fatte) = (prossima.clone(), &fatte);
                    sc.spawn(move || {
                        let regole = regole(h);
                        while let Some(i) = v.get(prossima.fetch_add(1, Ordering::Relaxed)) {
                            if stop.load(Ordering::Relaxed) {
                                break;
                            }
                            let b = una(&r[*i], &regole, stop);
                            *fatte[*i].lock().unwrap_or_else(|e| e.into_inner()) = b;
                        }
                    });
                }
            }
        });
        fatte.into_iter().map(|m| m.into_inner().unwrap_or_else(|e| e.into_inner())).collect()
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn buone_maniere() {
            let r = regole("valhalla1.openstreetmap.de");
            let (t, s) = (Instant::now(), Duration::from_secs);
            let mut q = Stato::default();
            // una al secondo
            assert_eq!(q.prenota(&r, t, 1), Some(s(0)));
            assert_eq!(q.prenota(&r, t, 1), Some(Duration::from_millis(1100)));
            // «piano»: si sta fermi quanto dice, almeno mezzo minuto
            assert!(!q.esito(429, Some(5), t));
            assert_eq!(q.prenota(&r, t + s(29), 1), None);
            assert!(q.prenota(&r, t + s(31), 1).is_some());
            // errori: si riprova, al quarto di fila un quarto d'ora di pace
            let mut q = Stato::default();
            assert!(q.esito(500, None, t) && q.esito(0, None, t) && q.esito(502, None, t) && !q.esito(500, None, t));
            assert_eq!(q.prenota(&r, t + s(600), 1), None);
            // il tetto del giorno, che il giorno dopo riparte
            let mut q = Stato::default();
            assert_eq!((0..100).filter(|_| q.prenota(&r, t, 7).is_some()).count(), 60);
            assert!(q.prenota(&r, t, 8).is_some());
            // quello che non c'è non conta come guasto
            assert!(!q.esito(404, None, t) && q.male == 0);
        }

        #[test]
        fn rejects_http_and_oversized_tile() {
            let (stato, body, _) =
                grezza(&Richiesta { url: "http://127.0.0.1:1/tile.png".into(), corpo: None, pezzo: None }, 5);
            assert_eq!(stato, 0);
            assert!(body.is_empty());

            // PNG 20000x20000 finto nell'header IHDR
            let mut png = vec![137, 80, 78, 71, 13, 10, 26, 10, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
            png.extend_from_slice(&20_000u32.to_be_bytes());
            png.extend_from_slice(&20_000u32.to_be_bytes());
            png.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
            assert!(super::decode_tile(&png).is_none());
        }
    }
}
