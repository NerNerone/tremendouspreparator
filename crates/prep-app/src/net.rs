//! Collegamenti WebSocket ai relay della sincronizzazione tra dispositivi (vedi
//! `prep_core::p2p`). Stessa interfaccia su Android/desktop (un thread per relay, TLS con
//! rustls) e nel browser (WebSocket di JavaScript, `web/net.js`); ci si ricollega da soli
//! con attese crescenti finché il collegamento non viene chiuso.

/// Cosa arriva da un relay (l'indice è quello del relay nell'elenco, `gen` è la generazione
/// della sessione per scartare eventi stantii dopo riconnessione o cambio gruppo).
/// `Open(idx, gen, relay_offset)` porta lo scarto `relay_utc - local_utc` in secondi
/// (clampato a `±86_400`, `0` se assente/non parsabile o su `wasm32`).
/// `Frame(idx, gen, rx_ms, text)` porta anche il timestamp UTC di ricezione in ms.
#[derive(Debug, Clone)]
pub enum NetEvent {
    Open(usize, u64, i64),
    Frame(usize, u64, i64, String),
    Closed(usize, u64, String),
}

/// Consegna l'evento al controller sul thread dell'interfaccia.
fn deliver(ev: NetEvent) {
    let _ = slint::invoke_from_event_loop(move || crate::app::on_net_event(ev));
}

#[cfg(not(target_arch = "wasm32"))]
mod imp {
    use super::*;
    use std::io::{self, Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
    use std::sync::Arc;
    use std::time::{Duration, Instant};
    use tungstenite::Message;

    /// Ogni quanto si manda un ping al relay (tiene vivo il collegamento attraverso i NAT).
    const PING_EVERY: Duration = Duration::from_secs(25);
    /// Senza niente dal relay per tanto (nemmeno la risposta al ping) il collegamento è morto
    /// anche se il sistema non se n'è accorto (rete cambiata, NAT scaduto): ci si ricollega.
    const SILENCE_MAX: Duration = Duration::from_secs(70);
    /// Una scrittura che non avanza per tanto vuol dire collegamento morto: senza limite il
    /// thread resterebbe fermo per molti minuti (rete tagliata all'app in sottofondo, NAT
    /// scaduto) e il relay non tornerebbe finché l'app non viene chiusa.
    const WRITE_MAX: Duration = Duration::from_secs(15);
    /// Dopo una sveglia (`Link::check`, app tornata in primo piano) il relay deve rispondere
    /// al ping entro tanto, altrimenti ci si ricollega subito.
    const CHECK_MAX: Duration = Duration::from_secs(10);

    enum Conn {
        Plain(TcpStream),
        Tls(Box<rustls::StreamOwned<rustls::ClientConnection, TcpStream>>),
    }

    impl Conn {
        fn tcp(&self) -> &TcpStream {
            match self {
                Conn::Plain(s) => s,
                Conn::Tls(s) => &s.sock,
            }
        }
    }

    impl Read for Conn {
        fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
            match self {
                Conn::Plain(s) => s.read(b),
                Conn::Tls(s) => s.read(b),
            }
        }
    }

    impl Write for Conn {
        fn write(&mut self, b: &[u8]) -> io::Result<usize> {
            match self {
                Conn::Plain(s) => s.write(b),
                Conn::Tls(s) => s.write(b),
            }
        }
        fn flush(&mut self) -> io::Result<()> {
            match self {
                Conn::Plain(s) => s.flush(),
                Conn::Tls(s) => s.flush(),
            }
        }
    }

    fn tls_config() -> Arc<rustls::ClientConfig> {
        let roots = rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() };
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        Arc::new(
            rustls::ClientConfig::builder_with_provider(provider)
                .with_safe_default_protocol_versions()
                .expect("protocolli TLS")
                .with_root_certificates(roots)
                .with_no_client_auth(),
        )
    }

    /// Scarto in secondi tra l'header HTTP `Date` del relay e l'orologio locale (`relay_utc - local_utc`),
    /// clampato a `±86_400` (`0` se non parsabile).
    fn parse_http_date_offset(hdr: &str, local_now: i64) -> i64 {
        chrono::DateTime::parse_from_rfc2822(hdr.trim())
            .map(|dt| (dt.timestamp() - local_now).clamp(-86_400, 86_400))
            .unwrap_or(0)
    }

    fn connect(url: &str, write_max: Duration) -> Result<(tungstenite::WebSocket<Conn>, i64), String> {
        let (tls, rest) = if let Some(r) = url.strip_prefix("wss://") {
            (true, r)
        } else if let Some(r) = url.strip_prefix("ws://") {
            (false, r)
        } else {
            return Err("indirizzo non valido (serve wss://)".into());
        };
        let hostport = rest.split('/').next().unwrap_or(rest);
        let (host, port) = if let Some(r) = hostport.strip_prefix('[') {
            if let Some((h, p)) = r.split_once("]:") {
                (h.to_string(), p.parse().map_err(|_| "porta non valida")?)
            } else {
                (r.trim_end_matches(']').to_string(), if tls { 443 } else { 80 })
            }
        } else {
            match hostport.rsplit_once(':') {
                Some((h, p)) => (h.to_string(), p.parse().map_err(|_| "porta non valida")?),
                None => (hostport.to_string(), if tls { 443 } else { 80 }),
            }
        };
        if !tls && !(cfg!(debug_assertions) && matches!(host.as_str(), "localhost" | "127.0.0.1" | "::1")) {
            return Err("richiesto collegamento cifrato wss://".into());
        }
        let addr = (host.as_str(), port)
            .to_socket_addrs()
            .map_err(|e| e.to_string())?
            .next()
            .ok_or("indirizzo non trovato")?;
        let tcp = TcpStream::connect_timeout(&addr, Duration::from_secs(10)).map_err(|e| e.to_string())?;
        tcp.set_nodelay(true).ok();
        tcp.set_read_timeout(Some(Duration::from_secs(15))).ok();
        tcp.set_write_timeout(Some(write_max)).ok();
        let conn = if tls {
            let name = rustls::pki_types::ServerName::try_from(host.clone()).map_err(|e| e.to_string())?;
            let c = rustls::ClientConnection::new(tls_config(), name).map_err(|e| e.to_string())?;
            Conn::Tls(Box::new(rustls::StreamOwned::new(c, tcp)))
        } else {
            Conn::Plain(tcp)
        };
        let cfg = tungstenite::protocol::WebSocketConfig::default()
            .max_message_size(Some(256 * 1024))
            .max_frame_size(Some(256 * 1024));
        let (ws, resp) = tungstenite::client::client_with_config(url, conn, Some(cfg)).map_err(|e| e.to_string())?;
        let local_now = chrono::Utc::now().timestamp();
        let offset = resp
            .headers()
            .get("date")
            .and_then(|v| v.to_str().ok())
            .map(|h| parse_http_date_offset(h, local_now))
            .unwrap_or(0);
        // da qui letture brevi: lo stesso thread spedisce e riceve
        ws.get_ref().tcp().set_read_timeout(Some(Duration::from_millis(120))).ok();
        Ok((ws, offset))
    }

    enum Cmd {
        Send(String),
        /// sveglia: riprova subito se in attesa, se aperto verifica che il relay risponda
        Check,
        Close,
    }

    pub struct Link {
        tx: Sender<Cmd>,
    }

    impl Link {
        pub fn open(idx: usize, gen: u64, url: &str) -> Link {
            let (tx, rx) = channel::<Cmd>();
            let url = url.to_string();
            std::thread::spawn(move || run(idx, gen, url, rx, &TIMING, &deliver));
            Link { tx }
        }

        pub fn send(&self, frame: &str) {
            let _ = self.tx.send(Cmd::Send(frame.to_string()));
        }

        /// Dopo che l'app è stata ferma (sottofondo, schermo spento): il collegamento può
        /// essere morto senza che il sistema lo dica, o in attesa di riprovare fra un minuto.
        pub fn check(&self) {
            let _ = self.tx.send(Cmd::Check);
        }

        pub fn close(&self) {
            let _ = self.tx.send(Cmd::Close);
        }
    }

    /// Tempi del collegamento (più corti nei test).
    struct Timing {
        ping: Duration,
        silence: Duration,
        write: Duration,
        check: Duration,
    }

    const TIMING: Timing = Timing { ping: PING_EVERY, silence: SILENCE_MAX, write: WRITE_MAX, check: CHECK_MAX };

    fn run(idx: usize, gen: u64, url: String, rx: Receiver<Cmd>, t: &Timing, deliver: &dyn Fn(NetEvent)) {
        let mut wait = 2u64;
        loop {
            match connect(&url, t.write) {
                Ok((mut ws, offset)) => {
                    let opened = Instant::now();
                    // svuota comandi stantii rimasti in coda mentre il collegamento era chiuso
                    loop {
                        match rx.try_recv() {
                            Ok(Cmd::Send(_) | Cmd::Check) => {}
                            Ok(Cmd::Close) | Err(TryRecvError::Disconnected) => {
                                let _ = ws.close(None);
                                let _ = ws.flush();
                                return;
                            }
                            Err(TryRecvError::Empty) => break,
                        }
                    }
                    deliver(NetEvent::Open(idx, gen, offset));
                    let mut last_rx = Instant::now();
                    let mut last_rx_wall = chrono::Utc::now().timestamp();
                    let mut last_ping = Instant::now();
                    // dopo una sveglia: entro quando deve arrivare qualcosa dal relay
                    let mut check: Option<Instant> = None;
                    let why = loop {
                        let wall_gap = chrono::Utc::now().timestamp() - last_rx_wall;
                        if last_rx.elapsed() > t.silence || wall_gap > t.silence.as_secs() as i64 || wall_gap < -10 {
                            break "il relay non risponde: mi ricollego".to_string();
                        }
                        if check.is_some_and(|c| c.elapsed() > t.check) {
                            break "il relay non risponde dopo la pausa: mi ricollego".to_string();
                        }
                        if last_ping.elapsed() > t.ping {
                            last_ping = Instant::now();
                            if let Err(e) = ws.send(Message::Ping(Vec::new().into())) {
                                break e.to_string();
                            }
                        }
                        // invio di quello che c'è in coda
                        let mut closed = false;
                        loop {
                            match rx.try_recv() {
                                Ok(Cmd::Send(f)) => {
                                    if let Err(e) = ws.send(Message::text(f)) {
                                        closed = true;
                                        deliver(NetEvent::Closed(idx, gen, e.to_string()));
                                        break;
                                    }
                                }
                                Ok(Cmd::Check) => {
                                    if check.is_none() {
                                        check = Some(Instant::now());
                                        last_ping = Instant::now();
                                        if let Err(e) = ws.send(Message::Ping(Vec::new().into())) {
                                            closed = true;
                                            deliver(NetEvent::Closed(idx, gen, e.to_string()));
                                            break;
                                        }
                                    }
                                }
                                Ok(Cmd::Close) | Err(TryRecvError::Disconnected) => {
                                    let _ = ws.close(None);
                                    let _ = ws.flush();
                                    return;
                                }
                                Err(TryRecvError::Empty) => break,
                            }
                        }
                        if closed {
                            break String::new();
                        }
                        match ws.read() {
                            Ok(Message::Text(text)) => {
                                let rx_ms = chrono::Utc::now().timestamp_millis();
                                last_rx = Instant::now();
                                last_rx_wall = rx_ms.div_euclid(1000);
                                check = None;
                                deliver(NetEvent::Frame(idx, gen, rx_ms, text.to_string()))
                            }
                            Ok(Message::Close(_)) => break "chiuso dal relay".to_string(),
                            // pong, ping del relay, binari: il collegamento è vivo
                            Ok(_) => {
                                last_rx = Instant::now();
                                last_rx_wall = chrono::Utc::now().timestamp();
                                check = None;
                            }
                            Err(tungstenite::Error::Io(e))
                                if matches!(e.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut) =>
                            {
                                let _ = ws.flush();
                            }
                            Err(e) => break e.to_string(),
                        }
                    };
                    if !why.is_empty() {
                        deliver(NetEvent::Closed(idx, gen, why));
                    }
                    // l'attesa ricomincia da capo solo dopo un collegamento durato: un relay che
                    // accetta e poi ci butta fuori (limiti) non viene richiamato ogni 2 secondi
                    if opened.elapsed() > Duration::from_secs(60) {
                        wait = 2;
                    }
                }
                Err(e) => deliver(NetEvent::Closed(idx, gen, e)),
            }
            // attesa prima di riprovare, interrotta se il collegamento viene chiuso; una sveglia
            // (app tornata in primo piano) fa riprovare subito e riparte dall'attesa breve
            let mut woken = false;
            for _ in 0..wait * 10 {
                std::thread::sleep(Duration::from_millis(100));
                match rx.try_recv() {
                    Ok(Cmd::Close) | Err(TryRecvError::Disconnected) => return,
                    Ok(Cmd::Check) => {
                        woken = true;
                        break;
                    }
                    // quello che arriva mentre il relay è giù si perde (il motore ripete)
                    Ok(Cmd::Send(_)) | Err(TryRecvError::Empty) => {}
                }
            }
            wait = if woken { 2 } else { (wait * 2).min(60) };
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        use std::net::TcpListener;
        use std::sync::mpsc::RecvTimeoutError;

        /// Relay finto: accetta e poi non legge più niente (rete tagliata senza avviso, come
        /// su Android con l'app in sottofondo).
        fn deaf_relay(srv: TcpListener) {
            std::thread::spawn(move || {
                let mut keep = Vec::new();
                for s in srv.incoming().flatten() {
                    if let Ok(ws) = tungstenite::accept(s) {
                        keep.push(ws);
                    }
                }
            });
        }

        fn start(url: String, t: Timing) -> (Sender<Cmd>, impl Fn(u64) -> NetEvent) {
            let (ev_tx, ev_rx) = channel::<NetEvent>();
            let (tx, rx) = channel::<Cmd>();
            let ev_tx = std::sync::Mutex::new(ev_tx);
            std::thread::spawn(move || {
                run(0, 7, url, rx, &t, &move |e| {
                    let _ = ev_tx.lock().unwrap().send(e);
                })
            });
            let next = move |secs| match ev_rx.recv_timeout(Duration::from_secs(secs)) {
                Ok(e) => e,
                Err(RecvTimeoutError::Timeout) => panic!("nessun evento in {secs} s: collegamento bloccato"),
                Err(e) => panic!("{e}"),
            };
            (tx, next)
        }

        fn url_of(srv: &TcpListener) -> String {
            format!("ws://127.0.0.1:{}/", srv.local_addr().unwrap().port())
        }

        fn reopens(next: &impl Fn(u64) -> NetEvent, secs: u64) {
            loop {
                match next(secs) {
                    NetEvent::Open(0, 7, _) => return,
                    NetEvent::Closed(..) => {}
                    e => panic!("{e:?}"),
                }
            }
        }

        /// Le scritture si bloccano (buffer pieni): il collegamento va dato per morto e
        /// riaperto, non restare fermo finché l'app non viene chiusa.
        #[test]
        fn blocked_writes_drop_the_link_and_it_reconnects() {
            let srv = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = url_of(&srv);
            deaf_relay(srv);
            let t = Timing {
                ping: Duration::from_millis(500),
                silence: Duration::from_secs(3),
                write: Duration::from_secs(2),
                check: CHECK_MAX,
            };
            let (tx, next) = start(url, t);
            assert!(matches!(next(10), NetEvent::Open(0, 7, _)));
            let big = "x".repeat(200 * 1024);
            for _ in 0..300 {
                tx.send(Cmd::Send(big.clone())).unwrap();
            }
            assert!(matches!(next(30), NetEvent::Closed(0, 7, _)));
            reopens(&next, 30);
            let _ = tx.send(Cmd::Close);
        }

        /// Dopo una sveglia un relay che non risponde al ping viene lasciato subito, senza
        /// aspettare il minuto di silenzio.
        #[test]
        fn check_drops_a_silent_relay_quickly() {
            let srv = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = url_of(&srv);
            deaf_relay(srv);
            let t = Timing {
                ping: Duration::from_secs(3600),
                silence: Duration::from_secs(3600),
                write: WRITE_MAX,
                check: Duration::from_secs(1),
            };
            let (tx, next) = start(url, t);
            assert!(matches!(next(10), NetEvent::Open(0, 7, _)));
            tx.send(Cmd::Check).unwrap();
            assert!(matches!(next(5), NetEvent::Closed(0, 7, _)));
            reopens(&next, 10);
            let _ = tx.send(Cmd::Close);
        }

        /// Un relay che risponde resta aperto dopo la sveglia.
        #[test]
        fn check_keeps_a_live_relay() {
            let srv = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = url_of(&srv);
            std::thread::spawn(move || {
                for s in srv.incoming().flatten() {
                    std::thread::spawn(move || {
                        if let Ok(mut ws) = tungstenite::accept(s) {
                            while ws.read().is_ok() {} // risponde ai ping da solo
                        }
                    });
                }
            });
            let t = Timing {
                ping: Duration::from_secs(3600),
                silence: Duration::from_secs(3600),
                write: WRITE_MAX,
                check: Duration::from_secs(1),
            };
            let (tx, next) = start(url, t);
            assert!(matches!(next(10), NetEvent::Open(0, 7, _)));
            tx.send(Cmd::Check).unwrap();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| next(3)));
            assert!(r.is_err(), "nessun evento atteso, arrivato {:?}", r.ok());
            let _ = tx.send(Cmd::Close);
        }

        /// In attesa di riprovare (relay irraggiungibile, attese cresciute): la sveglia fa
        /// riprovare subito.
        #[test]
        fn check_retries_now_while_waiting() {
            let srv = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = srv.local_addr().unwrap();
            drop(srv);
            let t = Timing { ping: PING_EVERY, silence: SILENCE_MAX, write: WRITE_MAX, check: CHECK_MAX };
            let (tx, next) = start(format!("ws://{addr}/"), t);
            // rifiutato due volte: ora aspetta 8 s
            for _ in 0..2 {
                assert!(matches!(next(10), NetEvent::Closed(0, 7, _)));
            }
            let srv = TcpListener::bind(addr).unwrap();
            deaf_relay(srv);
            std::thread::sleep(Duration::from_millis(300));
            tx.send(Cmd::Check).unwrap();
            assert!(matches!(next(3), NetEvent::Open(0, 7, _)));
            let _ = tx.send(Cmd::Close);
        }

        #[test]
        fn parse_http_date_offset_clamps_and_parses() {
            let relay_ts = chrono::DateTime::parse_from_rfc2822("Fri, 25 Dec 2026 22:00:00 GMT").unwrap().timestamp();
            assert_eq!(parse_http_date_offset("Fri, 25 Dec 2026 22:00:00 GMT", relay_ts - 240), 240);
            assert_eq!(parse_http_date_offset("Fri, 25 Dec 2026 22:00:00 GMT", relay_ts + 180), -180);
            assert_eq!(parse_http_date_offset("Fri, 25 Dec 2026 22:00:00 GMT", relay_ts - 200_000), 86_400);
            assert_eq!(parse_http_date_offset("Fri, 25 Dec 2026 22:00:00 GMT", relay_ts + 200_000), -86_400);
            assert_eq!(parse_http_date_offset("non valida", relay_ts), 0);
        }

        #[test]
        fn frame_carries_valid_rx_ms() {
            let srv = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = url_of(&srv);
            std::thread::spawn(move || {
                if let Ok((s, _)) = srv.accept() {
                    if let Ok(mut ws) = tungstenite::accept(s) {
                        let _ = ws.send(Message::text("ping-frame"));
                        std::thread::sleep(Duration::from_millis(200));
                    }
                }
            });
            let before = chrono::Utc::now().timestamp_millis();
            let t = Timing { ping: PING_EVERY, silence: SILENCE_MAX, write: WRITE_MAX, check: CHECK_MAX };
            let (tx, next) = start(url, t);
            assert!(matches!(next(10), NetEvent::Open(0, 7, _)));
            match next(10) {
                NetEvent::Frame(0, 7, rx_ms, text) => {
                    let after = chrono::Utc::now().timestamp_millis();
                    assert_eq!(text, "ping-frame");
                    assert!(rx_ms >= before && rx_ms <= after + 1_000, "rx_ms={rx_ms} out of [{before}, {after}]");
                }
                other => panic!("atteso NetEvent::Frame, arrivato {other:?}"),
            }
            let _ = tx.send(Cmd::Close);
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod imp {
    use super::*;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(module = "/web/net.js")]
    extern "C" {
        #[wasm_bindgen(js_name = wsOpen)]
        fn ws_open(id: u32, url: &str, cb: &Closure<dyn FnMut(u32, String)>);
        #[wasm_bindgen(js_name = wsSend)]
        fn ws_send(id: u32, text: &str);
        #[wasm_bindgen(js_name = wsClose)]
        fn ws_close(id: u32);
    }

    thread_local! {
        static NEXT: std::cell::Cell<u32> = const { std::cell::Cell::new(1) };
    }

    pub struct Link {
        id: u32,
    }

    impl Link {
        pub fn open(idx: usize, gen: u64, url: &str) -> Link {
            let id = NEXT.with(|n| {
                let v = n.get();
                n.set(v + 1);
                v
            });
            // kind: 0 aperto, 1 frame, 2 chiuso (testo = motivo)
            let cb = Closure::<dyn FnMut(u32, String)>::new(move |kind: u32, text: String| {
                deliver(match kind {
                    0 => NetEvent::Open(idx, gen, 0),
                    1 => NetEvent::Frame(idx, gen, chrono::Utc::now().timestamp_millis(), text),
                    _ => NetEvent::Closed(idx, gen, text),
                })
            });
            ws_open(id, url, &cb);
            cb.forget();
            Link { id }
        }

        pub fn send(&self, frame: &str) {
            ws_send(self.id, frame);
        }

        /// Nel browser i collegamenti si verificano da soli (`web/net.js`).
        pub fn check(&self) {}

        pub fn close(&self) {
            ws_close(self.id);
        }
    }
}

pub use imp::Link;
