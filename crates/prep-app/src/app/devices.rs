//! Sincronizzazione tra i propri dispositivi (relay, WebRTC, Bluetooth) e condivisione di un esame.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_SESS_GEN: AtomicU64 = AtomicU64::new(1);
const MAX_RELAY_QUEUE: usize = 512;
const MAX_DIRECT_OTHER: usize = 8;
/// Secondi senza giri della pompa oltre i quali si verificano i relay.
const PUMP_GAP: i64 = 20;

fn is_debug_loopback_ws(url: &str) -> bool {
    for prefix in ["ws://localhost", "ws://127.0.0.1", "ws://[::1]"] {
        if let Some(rest) = url.strip_prefix(prefix) {
            if rest.is_empty() || rest.starts_with(':') || rest.starts_with('/') {
                return true;
            }
        }
    }
    false
}

impl Ctrl {
    // ---------- sincronizzazione tra dispositivi ----------

    pub(super) fn exam_store(&self, id: &str) -> Store {
        Store { root: prep_core::exams::dir(&self.store.base, id), base: self.store.base.clone() }
    }

    pub(super) fn device_label() -> &'static str {
        if cfg!(target_os = "android") {
            "Android"
        } else if cfg!(target_arch = "wasm32") {
            "web"
        } else {
            "computer"
        }
    }

    pub(super) fn sess(&self, k: Sess) -> Option<&P2p> {
        match k {
            Sess::Sync => self.p2p.as_ref(),
            Sess::Share => self.share.as_ref(),
            Sess::Group => self.group.as_ref(),
        }
    }

    pub(super) fn sess_mut(&mut self, k: Sess) -> Option<&mut P2p> {
        match k {
            Sess::Sync => self.p2p.as_mut(),
            Sess::Share => self.share.as_mut(),
            Sess::Group => self.group.as_mut(),
        }
    }

    /// Relay scelti nelle Opzioni (salvati), o quelli predefiniti.
    pub(super) fn relays(&mut self) -> Vec<String> {
        let ui = self.ui();
        let mut s = self.store.settings();
        s.relays = ui
            .global::<AppState>()
            .get_p2p_relays()
            .split([',', '\n', ' '])
            .map(|x| x.trim().to_string())
            .filter(|x| x.starts_with("wss://") || (cfg!(debug_assertions) && is_debug_loopback_ws(x)))
            .collect();
        let _ = self.store.save_settings(&s);
        if s.relays.is_empty() {
            p2p::DEFAULT_RELAYS.iter().map(|x| x.to_string()).collect()
        } else {
            s.relays
        }
    }

    /// Segreto di questo dispositivo per la firma fissa delle schede conservate (vedi
    /// `p2p::Room::card_signer`): nasce la prima volta e resta qui.
    fn card_secret(&mut self) -> String {
        let mut s = self.store.settings();
        if s.card_secret.is_empty() {
            s.card_secret = format!("{}{}", p2p::random_id(), p2p::random_id());
            let _ = self.store.save_settings(&s);
        }
        s.card_secret
    }

    pub(super) fn device_id(&mut self) -> String {
        let mut s = self.store.settings();
        if s.device_id.is_empty() {
            s.device_id = p2p::random_id();
            let _ = self.store.save_settings(&s);
        }
        s.device_id
    }

    /// Apre una sessione: collegamenti ai relay e motore.
    pub(super) fn open_session(
        &mut self,
        k: Sess,
        room: p2p::Room,
        engine: p2p::Engine,
        code: String,
        sending: String,
    ) {
        self.close_session(k);
        let relays = self.relays();
        let base = k as usize * LINKS_PER_SESS;
        let gen = NEXT_SESS_GEN.fetch_add(1, Ordering::Relaxed);
        let links: Vec<crate::net::Link> = relays
            .iter()
            .take(LINKS_PER_SESS)
            .enumerate()
            .map(|(i, u)| crate::net::Link::open(base + i, gen, u))
            .collect();
        let timer = Timer::default();
        timer.start(TimerMode::Repeated, Duration::from_millis(160), move || with_ctrl(|c| c.p2p_pump(k)));
        let card = room.card_signer(self.card_secret().as_bytes());
        let n = links.len();
        let sess = P2p {
            gen,
            room,
            signer: p2p::Signer::new(),
            card,
            pause: vec![0; n],
            strikes: vec![0; n],
            rx_at: 0,
            engine: Some(engine),
            open: vec![false; links.len()],
            subscribed: vec![false; links.len()],
            eose: vec![false; links.len()],
            relay_offset: vec![0; links.len()],
            links,
            relays,
            started: false,
            queue: Default::default(),
            timer,
            ticks: 0,
            pumped: 0,
            dirty: false,
            received: 0,
            notice: String::new(),
            code,
            sending,
            direct: BTreeMap::new(),
            failed: BTreeSet::new(),
            rtc_seq: 0,
        };
        match k {
            Sess::Sync => self.p2p = Some(sess),
            Sess::Share => self.share = Some(sess),
            Sess::Group => self.group = Some(sess),
        }
        self.refresh_sessions();
    }

    pub(super) fn skew_held(&self, now: i64) -> bool {
        self.skew_hold_until > now && self.skew_hold_until - now <= 10
    }

    pub(super) fn hold_skew(&mut self, now: i64) {
        let t = now + 5;
        self.skew_hold_until = if self.skew_hold_until > t + 5 { t } else { self.skew_hold_until.max(t) };
    }

    /// App tornata in primo piano: ogni relay verifica il collegamento (o riprova subito se
    /// era in attesa) invece di aspettare il minuto di silenzio o la prossima prova.
    pub(super) fn relays_wake(&mut self) {
        for k in [Sess::Sync, Sess::Share, Sess::Group] {
            if let Some(p) = self.sess(k) {
                for l in &p.links {
                    l.check();
                }
            }
        }
    }

    pub(super) fn close_session(&mut self, k: Sess) {
        let old = match k {
            Sess::Sync => self.p2p.take(),
            Sess::Share => self.share.take(),
            Sess::Group => self.group.take(),
        };
        if let Some(p) = old {
            p.timer.stop();
            for l in &p.links {
                l.close();
            }
            for d in p.direct.values() {
                d.conn.close();
            }
        }
        self.refresh_sessions();
    }

    pub(super) fn p2p_connect(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let password = st.get_p2p_password().to_string();
        let mut s = self.store.settings();
        if s.username.trim().is_empty() {
            self.toast("Scegli prima un nome utente qui sopra, in Profilo");
            return;
        }
        let seed = if !password.is_empty() {
            if password.chars().count() < 8 {
                self.toast("Password di almeno 8 caratteri");
                return;
            }
            p2p::Room::derive_seed(&s.username, &password)
        } else if let Some(seed) = p2p::Room::decode_seed(&s.p2p_room_key) {
            seed
        } else if !s.p2p_password.is_empty() {
            if s.p2p_password.chars().count() < 8 {
                self.toast("Password di almeno 8 caratteri");
                return;
            }
            p2p::Room::derive_seed(&s.username, &s.p2p_password)
        } else {
            self.toast("Password di almeno 8 caratteri");
            return;
        };
        s.p2p_auto = st.get_p2p_auto();
        s.direct_only = st.get_p2p_direct_only();
        // non persistere mai digest SHA-256 veloci della password di sync (evita oracoli remoti nei gruppi)
        s.legacy_uid.clear();
        s.p2p_password.clear();
        st.set_p2p_password(ss(""));
        s.p2p_room_key = if s.p2p_auto { p2p::Room::encode_seed(&seed) } else { String::new() };
        let _ = self.store.save_settings(&s);
        let device = self.device_id();
        // anche se la chiave non resta salvata: stessi nome e password = stesso utente nei gruppi
        let derived = p2p::Room::user_id_from_seed(&seed);
        self.adopt_user_id(derived);
        let room = p2p::Room::from_seed(seed);
        let mut engine = p2p::Engine::new(
            &device,
            &format!("{} · {}", s.username.trim(), Self::device_label()),
            Self::device_label(),
        );
        engine.profile = true;
        self.open_session(Sess::Sync, room, engine, String::new(), String::new());
    }

    pub(super) fn p2p_disconnect(&mut self) {
        self.close_session(Sess::Sync);
        let mut s = self.store.settings();
        s.p2p_auto = false;
        s.p2p_room_key.clear();
        s.p2p_password.clear();
        s.legacy_uid.clear();
        let _ = self.store.save_settings(&s);
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_p2p_auto(false);
        st.set_p2p_password(ss(""));
    }

    pub(super) fn p2p_auto_toggle(&mut self, on: bool) {
        let mut s = self.store.settings();
        s.p2p_auto = on;
        if !on {
            s.p2p_room_key.clear();
            s.p2p_password.clear();
            s.legacy_uid.clear();
        }
        let _ = self.store.save_settings(&s);
        self.ui().global::<AppState>().set_p2p_auto(on);
    }

    pub(super) fn display_name(&self) -> String {
        let n = self.store.settings().username.trim().to_string();
        if n.is_empty() {
            format!("Utente ({})", Self::device_label())
        } else {
            n
        }
    }

    /// Condivide l'esame attivo con un'altra persona: genera il codice da comunicarle.
    pub(super) fn share_start(&mut self) {
        let ui = self.ui();
        if !ui.global::<AppState>().get_share_ok() {
            self.toast("Prima conferma di avere il diritto di condividerlo");
            return;
        }
        let id = self.exams.active.clone();
        let st = self.exam_store(&id);
        if !st.mirror_path("content/syllabus.json").is_some_and(|p| vfs::exists(&p)) {
            self.toast("Questo esame usa i contenuti inclusi nell'app: non c'è un pacchetto da condividere");
            return;
        }
        let name = self.exams.get(&id).map(|e| e.name.clone()).unwrap_or_default();
        let code = p2p::share_code();
        let engine =
            p2p::Engine::new(&p2p::random_id(), &self.display_name(), Self::device_label()).share_only(vec![id]);
        self.open_session(Sess::Share, p2p::share_room(&code), engine, code, name);
    }

    /// Entra nella condivisione di un'altra persona col codice che ha comunicato.
    pub(super) fn share_join(&mut self) {
        let ui = self.ui();
        let code = ui.global::<AppState>().get_share_input().to_string();
        if p2p::normalize_code(&code).len() != 12 {
            self.toast("Il codice ha 12 caratteri, per esempio K7QM-4TZP-9WXR");
            return;
        }
        let engine = p2p::Engine::new(&p2p::random_id(), &self.display_name(), Self::device_label()).share_only(vec![]);
        self.open_session(Sess::Share, p2p::share_room(&code), engine, String::new(), String::new());
    }

    pub(super) fn now_secs() -> i64 {
        Utc::now().timestamp()
    }

    /// Spedisce i messaggi prodotti dal motore: per via diretta se c'è un collegamento con
    /// il destinatario (o sta per aprirsi), altrimenti cifrati e firmati attraverso i relay.
    pub(super) fn p2p_enqueue(&mut self, k: Sess, outs: Vec<p2p::Out>) {
        let direct_only = self.store.settings().direct_only;
        // gruppo su approvazione: ai soli membri, sigillato (vedi `group_seal_outs`)
        let outs = if k == Sess::Group { self.group_seal_outs(outs) } else { outs };
        let bt_on = self.bt.connected.is_some();
        let Some(p) = self.sess_mut(k) else { return };
        let Some(eng) = p.engine.as_mut() else { return };
        let now = Self::now_secs();
        let any_open = p.open.iter().any(|o| *o);
        let relay_off = p.open.iter().zip(&p.relay_offset).find_map(|(&o, &off)| o.then_some(off)).unwrap_or(0);
        // `Envelope.ts` e `Status.at` restano su `now` locale (per `OwnSkew`), mentre il `created_at`
        // Nostr esterno usa l'orologio del relay così i relay non scartano eventi di orologi indietro
        let nostr_now = now.saturating_add(relay_off);
        for o in outs {
            if !o.stored && !any_open && !bt_on && matches!(o.msg, p2p::Msg::Group(_) | p2p::Msg::Hello { .. }) {
                continue;
            }
            let wire = eng.wire_at(&o, now);
            if o.stored {
                let content = p.room.seal(&wire);
                if p.queue.len() >= MAX_RELAY_QUEUE {
                    p.queue.pop_front();
                }
                if o.slot.is_empty() {
                    // avvisi del gruppo: conservati dai relay per chi non è collegato ora
                    p.queue.push_back((
                        p.signer.event_kind(p2p::KIND_STORED, &p.room.tag, &content, nostr_now),
                        now,
                        o.stored,
                    ));
                } else {
                    // schede: ne resta solo l'ultima per dispositivo e posto (evento sostituibile,
                    // firma fissa: sostituisce anche quella lasciata prima di un riavvio)
                    p.queue.push_back((
                        p.card.event_slot(p2p::KIND_CARD, &p.room.tag, &o.slot, &content, nostr_now),
                        now,
                        o.stored,
                    ));
                }
                continue;
            }
            // pezzi di pacchetto: solo per via diretta (o Bluetooth), mai dai relay
            if matches!(o.msg, p2p::Msg::PackPart { .. }) {
                let to = o.to.as_deref().unwrap_or_default();
                match p.direct.get_mut(to) {
                    Some(d) if d.open => d.conn.send(wire),
                    Some(d) => d.pending.push_back(wire),
                    None if bt_on => {
                        let content = p.room.seal(&wire);
                        crate::bt_send(p.signer.event(&p.room.tag, &content, now).as_bytes());
                    }
                    None => {}
                }
                continue;
            }
            // presenza, appuntamenti e impostazioni del gruppo passano sempre dai relay (così non
            // dipendono dai collegamenti diretti); foto e richieste di foto vanno dirette se c'è
            // il collegamento
            let control = matches!(
                o.msg,
                p2p::Msg::Hello { .. }
                    | p2p::Msg::Rtc { .. }
                    | p2p::Msg::Group(_)
                    | p2p::Msg::PackFile { .. }
                    | p2p::Msg::PackErr { .. }
            ) || matches!(&o.msg, p2p::Msg::GroupMsg(m) if !matches!(m, prep_core::group::GroupMsg::PhotoGet { .. }));
            if let (Some(to), false) = (o.to.as_deref(), control) {
                if let Some(d) = p.direct.get_mut(to) {
                    if d.open {
                        d.conn.send(wire);
                    } else {
                        d.pending.push_back(wire);
                    }
                    continue;
                }
                if direct_only {
                    // nessun collegamento diretto con questo dispositivo: niente relay
                    continue;
                }
            } else if o.to.is_none() && direct_only && !control {
                continue;
            }
            let content = p.room.seal(&wire);
            if p.queue.len() >= MAX_RELAY_QUEUE {
                p.queue.pop_front();
            }
            p.queue.push_back((p.signer.event(&p.room.tag, &content, nostr_now), now, o.stored));
        }
    }

    /// Apre (o riapre) il collegamento diretto con un dispositivo (entro il tetto della sessione).
    pub(super) fn direct_open(&mut self, k: Sess, peer: &str, initiator: bool) {
        // solo nelle build di sviluppo: simula reti dove il collegamento diretto non riesce
        if cfg!(debug_assertions) && std::env::var("PREP_NO_DIRECT").is_ok() {
            return;
        }
        let max_direct = if k == Sess::Group { GROUP_DIRECT } else { MAX_DIRECT_OTHER };
        let Some(p) = self.sess_mut(k) else { return };
        if !p.direct.contains_key(peer) && p.direct.len() >= max_direct {
            return;
        }
        if let Some(old) = p.direct.remove(peer) {
            old.conn.close();
        }
        p.failed.remove(peer);
        let conn = crate::direct::Conn::open(k as usize, p.gen, peer, initiator);
        p.direct.insert(peer.to_string(), Direct { conn, open: false, pending: Default::default() });
    }

    pub(super) fn direct_event(&mut self, k: Sess, gen: u64, peer: String, ev: crate::direct::DirectEvent) {
        use crate::direct::DirectEvent;
        if !self.sess(k).is_some_and(|p| p.gen == gen) {
            return;
        }
        match ev {
            DirectEvent::Signal(kind, sdp) => {
                if !self.sess(k).is_some_and(|p| p.direct.contains_key(&peer)) {
                    return;
                }
                self.with_engine(k, |e, _| vec![e.signal(&peer, &kind, &sdp)]);
            }
            DirectEvent::Open => {
                if let Some(d) = self.sess_mut(k).and_then(|p| p.direct.get_mut(&peer)) {
                    d.open = true;
                    for b in d.pending.drain(..) {
                        d.conn.send(b);
                    }
                }
                self.with_engine(k, |e, _| {
                    e.direct_link(&peer, true);
                    vec![]
                });
                self.refresh_sessions();
            }
            DirectEvent::Data(bytes) => {
                if bytes.len() > 256 * 1024 {
                    return;
                }
                let Some(p) = self.sess_mut(k) else { return };
                if !p.direct.contains_key(&peer) {
                    return;
                }
                p.rtc_seq += 1;
                let id = format!("rtc:{}:{peer}:{}", p.gen, p.rtc_seq);
                let now = Self::now_secs();
                self.sync_live = !self.skew_held(now);
                self.with_engine(k, |e, c| e.receive(c, &id, &bytes, now));
                self.sync_live = false;
            }
            DirectEvent::Closed(why) => {
                let direct_only = self.store.settings().direct_only;
                let Some(p) = self.sess_mut(k) else { return };
                let Some(d) = p.direct.remove(&peer) else { return };
                if !why.is_empty() {
                    p.failed.insert(peer.clone());
                }
                // i messaggi rimasti in attesa passano dai relay (se permesso), tranne i pezzi
                // di pacchetto: lo scaricamento passa al file (vedi `Engine::direct_link`)
                if !direct_only {
                    let now = Self::now_secs();
                    for wire in d.pending.into_iter().filter(|w| !p2p::is_bulk(w)) {
                        let content = p.room.seal(&wire);
                        if p.queue.len() >= MAX_RELAY_QUEUE {
                            p.queue.pop_front();
                        }
                        let relay_off =
                            p.open.iter().zip(&p.relay_offset).find_map(|(&o, &off)| o.then_some(off)).unwrap_or(0);
                        p.queue.push_back((
                            p.signer.event(&p.room.tag, &content, now.saturating_add(relay_off)),
                            now,
                            false,
                        ));
                    }
                }
                self.with_engine(k, |e, _| {
                    e.direct_link(&peer, false);
                    vec![]
                });
                self.refresh_sessions();
            }
        }
    }

    /// Esegue `f` col motore e il controller (che fa da `Host`), poi spedisce quanto prodotto.
    pub(super) fn with_engine(&mut self, k: Sess, f: impl FnOnce(&mut p2p::Engine, &mut Ctrl) -> Vec<p2p::Out>) {
        let Some(mut eng) = self.sess_mut(k).and_then(|p| p.engine.take()) else { return };
        let outs = f(&mut eng, self);
        let events = std::mem::take(&mut eng.events);
        if let Some(p) = self.sess_mut(k) {
            p.engine = Some(eng);
        }
        self.p2p_enqueue(k, outs);
        self.p2p_events(k, events);
    }

    pub(super) fn p2p_announce(&mut self) {
        if self.p2p.as_ref().is_some_and(|p| p.started) {
            self.with_engine(Sess::Sync, |e, c| e.announce(c));
        }
    }

    /// Ogni 160 ms: un messaggio della coda a tutti i relay aperti; ogni secondo il motore.
    pub(super) fn p2p_pump(&mut self, k: Sess) {
        let bt_on = self.bt.connected.is_some();
        let now = Self::now_secs();
        let hold = self.sess(k).is_some_and(|p| p.pumped > 0 && now - p.pumped > 5);
        if hold {
            self.hold_skew(now);
        }
        let Some(p) = self.sess_mut(k) else { return };
        p.ticks += 1;
        // la pompa era ferma (app congelata in sottofondo, telefono addormentato): i
        // collegamenti possono essere morti senza saperlo o in una lunga attesa
        if p.pumped > 0 && now - p.pumped > PUMP_GAP {
            for l in &p.links {
                l.check();
            }
        }
        p.pumped = now;
        if let Some(e) = p.engine.as_mut() {
            e.nearby = bt_on;
        }
        // i relay che ci hanno chiesto di rallentare riposano (vedi `relay_limited`)
        let ready: Vec<bool> =
            (0..p.open.len()).map(|i| p.open[i] && p.pause.get(i).is_none_or(|t| now >= *t)).collect();
        if ready.iter().any(|r| *r) || bt_on {
            while p.queue.front().is_some_and(|(_, ts, stored)| !*stored && (now - *ts).abs() > 15) {
                p.queue.pop_front();
            }
            if let Some((f, _, _)) = p.queue.pop_front() {
                for (l, r) in p.links.iter().zip(&ready) {
                    if *r {
                        l.send(&f);
                    }
                }
                // il telefono vicino riceve gli stessi messaggi dei relay
                if bt_on {
                    crate::bt_send(f.as_bytes());
                }
            }
        }
        if bt_on && !p.started {
            p.started = true;
            let now = Self::now_secs();
            self.with_engine(k, |e, c| e.start(c, now));
        }
        let Some(p) = self.sess_mut(k) else { return };
        if p.ticks.is_multiple_of(6) {
            let started = p.started;
            let dirty = std::mem::take(&mut p.dirty);
            if started {
                let now = Self::now_secs();
                self.with_engine(k, |e, c| e.tick(c, now));
            }
            if dirty {
                self.reload_progress();
                self.plan_after_sync();
                self.refresh_all();
            }
            self.refresh_sessions();
        }
    }

    pub(super) fn net_event(&mut self, ev: crate::net::NetEvent) {
        use crate::net::NetEvent;
        let (idx, gen) = match &ev {
            NetEvent::Open(i, g, _) | NetEvent::Frame(i, g, _, _) | NetEvent::Closed(i, g, _) => (*i, *g),
        };
        let k = Sess::from_index(idx / LINKS_PER_SESS);
        let i = idx % LINKS_PER_SESS;
        let skew_held = self.skew_held(Self::now_secs());
        let Some(p) = self.sess_mut(k) else { return };
        if p.gen != gen {
            return;
        }
        match ev {
            NetEvent::Open(_, _, offset) => {
                if i < p.open.len() {
                    p.open[i] = true;
                    p.eose[i] = false;
                    p.relay_offset[i] = offset;
                    // iscrizione agli eventi della stanza (orologio del relay, anche quelli di pochi secondi fa)
                    p.links[i].send(&p2p::subscribe("tp", &p.room.tag, Self::now_secs().saturating_add(offset) - 30));
                    p.subscribed[i] = true;
                }
                let first = !p.started;
                if first {
                    p.started = true;
                    let now = Self::now_secs();
                    self.with_engine(k, |e, c| e.start(c, now));
                }
                self.refresh_sessions();
                // collegamento (ri)aperto: chi c'è nella stanza ci rivede subito, senza aspettare
                // il prossimo giro (dopo una rete caduta gli altri ci avevano perso)
                if k == Sess::Sync {
                    // la propria scheda sui relay: subito al primo collegamento
                    self.own_card_tick(Self::now_secs(), first);
                }
                if matches!(k, Sess::Group | Sess::Sync) {
                    self.group_send();
                    if k == Sess::Group && !first {
                        self.group_send_cards();
                    }
                }
            }
            NetEvent::Closed(_, _, why) => {
                if i < p.open.len() {
                    p.open[i] = false;
                    p.eose[i] = false;
                    p.relay_offset[i] = 0;
                }
                if !why.is_empty() {
                    p.notice = relay_closed_notice(&p.relays.get(i).cloned().unwrap_or_default(), &why);
                }
                self.refresh_sessions();
            }
            NetEvent::Frame(_, _, rx_ms, text) => {
                if p2p::is_eose(&text) {
                    if i < p.eose.len() {
                        p.eose[i] = true;
                    }
                    return;
                }
                if let Some((id, content)) = p2p::parse_relay(&text) {
                    let now = Self::now_secs();
                    let now_ms = chrono::Utc::now().timestamp_millis();
                    p.rx_at = now;
                    let fresh_rx = now_ms >= rx_ms && now_ms - rx_ms <= 3_000 && !skew_held;
                    let live = p.eose.get(i).copied().unwrap_or(false) && fresh_rx;
                    if let Some(plain) = p.room.open(&content) {
                        self.sync_live = live;
                        self.with_engine(k, |e, c| e.receive(c, &id, &plain, now));
                        self.sync_live = false;
                        // scarti del motore (tempo, replay) nella diagnostica del gruppo
                        if k == Sess::Group {
                            let dropped = self
                                .sess_mut(k)
                                .and_then(|p| p.engine.as_mut())
                                .map(|e| std::mem::take(&mut e.dropped))
                                .unwrap_or_default();
                            for (from, why) in dropped {
                                self.gdiag.heard(&from, now);
                                self.gdiag.drop(&from, why, now);
                            }
                        }
                    }
                } else if let Some(n) = p2p::relay_notice(&text) {
                    if relay_limited(&n) {
                        // ci chiede di rallentare: riposo crescente (1, 2, 4… fino a 30 min) e si
                        // usano gli altri relay
                        let now = Self::now_secs();
                        if i < p.pause.len() && p.pause[i] <= now {
                            p.strikes[i] = p.strikes[i].saturating_add(1).min(6);
                            let wait = (60i64 << (p.strikes[i] - 1)).min(1800);
                            p.pause[i] = now + wait;
                            let host = relay_host(p.relays.get(i).map(String::as_str).unwrap_or_default());
                            p.notice =
                                format!("Il relay {host} ci limita: uso gli altri e riprovo fra {} min", wait / 60);
                        }
                    } else {
                        p.notice = n;
                    }
                }
            }
        }
    }

    pub(super) fn p2p_events(&mut self, k: Sess, events: Vec<p2p::Event>) {
        for ev in events {
            match ev {
                p2p::Event::Peer(_) => {}
                p2p::Event::Profile { from, profile, ts, stored } if k == Sess::Sync => {
                    self.profile_in(from, profile, ts, stored)
                }
                p2p::Event::Profile { .. } => {}
                // gruppo su approvazione: gli stati in chiaro non contano (arrivano sigillati)
                p2p::Event::Group { from, ts, stored, .. } if k == Sess::Group && self.group_closed() => {
                    let now = Self::now_secs();
                    self.gdiag.envelope(&from, ts, stored);
                    self.gdiag.heard(&from, now);
                    self.gdiag.kind(&from, "stato in chiaro".into(), now);
                    self.gdiag.drop(&from, "stato in chiaro (il gruppo è su approvazione)", now);
                }
                p2p::Event::Group { from, status, ts, stored } if matches!(k, Sess::Group | Sess::Sync) => {
                    if k == Sess::Group {
                        self.gdiag.envelope(&from, ts, stored);
                        self.gdiag.heard(&from, Self::now_secs());
                    }
                    self.group_status_in(k, from, status, stored);
                }
                p2p::Event::Group { .. } => {}
                // tra i propri dispositivi passano solo le richieste di foto; mai su Sess::Share
                p2p::Event::GroupMsg { from, msg, .. } if k == Sess::Sync => {
                    if let prep_core::group::GroupMsg::PhotoGet { hash } = msg {
                        self.photo_send(k, from, hash);
                    }
                }
                p2p::Event::GroupMsg { from, msg, ts, stored } if k == Sess::Group => {
                    self.gdiag.envelope(&from, ts, stored);
                    self.group_live = !stored;
                    self.group_msg_in(from, msg);
                    self.group_live = false;
                }
                p2p::Event::GroupMsg { .. } => {}
                p2p::Event::GroupPhoto { .. } if k == Sess::Group && self.group_closed() => {}
                p2p::Event::GroupPhoto { from, hash, bytes } if matches!(k, Sess::Group | Sess::Sync) => {
                    self.group_photo_in(from, hash, bytes);
                }
                p2p::Event::GroupPhoto { .. } => {}
                // gruppo su approvazione: niente collegamenti diretti (tutto passa sigillato dai relay)
                p2p::Event::Joined(_) if k == Sess::Group && self.group_closed() => self.group_joined_closed(),
                p2p::Event::Signal { .. } if k == Sess::Group && self.group_closed() => {}
                p2p::Event::Joined(peer) => {
                    if k == Sess::Group {
                        // chi arriva riceve subito il nostro stato (con la mappa di calore) e le
                        // impostazioni del gruppo
                        self.hist_sent = 0;
                        self.group_send();
                        self.group_send_info_as(true);
                        self.group_send_cards();
                        // nel gruppo, collegamenti diretti con al massimo GROUP_DIRECT membri
                        // (oltre bastano i relay)
                        if self.sess(k).is_some_and(|p| p.direct.len() >= GROUP_DIRECT) {
                            continue;
                        }
                    }
                    // collegamento diretto: lo apre chi ha l'id minore, l'altro aspetta l'offerta
                    let initiates = self.sess(k).and_then(|p| p.engine.as_ref()).is_some_and(|e| e.initiates(&peer));
                    if initiates {
                        self.direct_open(k, &peer, true);
                    }
                }
                p2p::Event::Signal { from, kind, sdp } => {
                    // solo nelle build di sviluppo: collegamento diretto tentato che non si apre mai
                    if cfg!(debug_assertions) && std::env::var("PREP_DROP_SIGNALS").is_ok() {
                        continue;
                    }
                    if kind == "offer" {
                        let known_peer =
                            self.sess(k).and_then(|p| p.engine.as_ref()).is_some_and(|e| e.peers.contains_key(&from));
                        let already_open = self.sess(k).is_some_and(|p| p.direct.get(&from).is_some_and(|d| d.open));
                        if !known_peer || already_open {
                            continue;
                        }
                        self.direct_open(k, &from, false);
                    }
                    if let Some(d) = self.sess(k).and_then(|p| p.direct.get(&from)) {
                        d.conn.signal(&kind, &sdp);
                    }
                }
                p2p::Event::Files { exam, n } => {
                    let active = exam == self.exams.active;
                    if let Some(p) = self.sess_mut(k) {
                        p.received += n;
                        p.dirty |= active;
                    }
                }
                p2p::Event::PackProgress { .. } => {}
                p2p::Event::PackExport { exam, from } => self.pack_export_for(k, &exam, &from),
                p2p::Event::PackViaFile { exam, from } => {
                    self.via_file = Some((k, exam, from));
                    self.refresh_via_file();
                }
                p2p::Event::OwnCardSeen { from, name, at } if k == Sess::Sync => {
                    let now = Self::now_secs();
                    self.own_cards.retain(|_, (_, t)| now.saturating_sub(*t) < p2p::STORED_TTL);
                    if self.own_cards.len() >= 32 && !self.own_cards.contains_key(&from) {
                        self.own_cards.clear();
                    }
                    let e = self.own_cards.entry(from).or_insert((name.clone(), at));
                    if at >= e.1 {
                        *e = (name, at);
                    }
                    self.refresh_sessions();
                }
                p2p::Event::OwnCardSeen { .. } => {}
                p2p::Event::PackDone { exam, result } => match result {
                    Ok(name) => {
                        self.refresh_exams();
                        if exam == self.exams.active {
                            self.reload_content();
                            self.reload_progress();
                            self.refresh_all();
                        }
                        self.toast(format!("Esame «{name}» ricevuto e installato"));
                        self.offer_branch(&exam);
                    }
                    Err(e) => self.toast(format!("Esame non ricevuto: {e}")),
                },
            }
        }
    }

    pub(super) fn p2p_download(&mut self, k: Sess, peer: &str, exam: &str) {
        let now = Self::now_secs();
        let (peer, exam) = (peer.to_string(), exam.to_string());
        self.with_engine(k, move |e, _| e.download(&peer, &exam, now));
        self.refresh_sessions();
    }

    /// Stato e dispositivi trovati di una sessione, per l'interfaccia.
    pub(super) fn session_view(&self, k: Sess) -> Option<(String, Vec<PeerVM>)> {
        let p = self.sess(k)?;
        let now = Self::now_secs();
        // aperti ma in riposo perché ci hanno chiesto di rallentare
        let paused = (0..p.open.len()).filter(|&i| p.open[i] && p.pause.get(i).is_some_and(|t| now < *t)).count();
        let open = p.open.iter().filter(|o| **o).count() - paused;
        let mut peers: Vec<PeerVM> = Vec::new();
        let who = if k == Sess::Sync { "dispositiv" } else { "person" };
        let mut status = if open == 0 {
            "Collegamento ai relay…".to_string()
        } else {
            format!("Collegato a {open}/{} relay", p.relays.len())
        };
        if let Some(eng) = p.engine.as_ref() {
            status.push_str(&match (eng.peers.len(), k) {
                (0, Sess::Sync) if open > 0 => " · apri l'app anche sugli altri".to_string(),
                (0, Sess::Share) if open > 0 && !p.sending.is_empty() => {
                    " · in attesa: tieni aperta questa schermata".to_string()
                }
                (0, Sess::Share) if open > 0 => " · in attesa di chi condivide".to_string(),
                (0, _) => String::new(),
                (1, _) => format!(" · 1 {who}{}", if k == Sess::Sync { "o" } else { "a" }),
                (n, _) => format!(" · {n} {who}{}", if k == Sess::Sync { "i" } else { "e" }),
            });
            if let Some((exam, got, total)) = eng.downloading() {
                let name = eng
                    .peers
                    .values()
                    .flat_map(|x| &x.exams)
                    .find(|e| e.id == exam)
                    .map(|e| e.name.clone())
                    .unwrap_or_default();
                status.push_str(&format!("\nRicevo «{name}»: {got}/{} pezzi", total.max(1)));
            }
            if !p.sending.is_empty() && p.queue.len() > 2 {
                status.push_str(&format!("\nInvio in corso: {} pezzi in coda", p.queue.len()));
            }
            for (id, peer) in &eng.peers {
                let mut offers: Vec<OfferVM> = Vec::new();
                for e in peer.exams.iter().filter(|e| e.shareable) {
                    let mine = self.exams.get(&e.id).map(|_| prep_core::pack::content_version(&self.exam_store(&e.id)));
                    let label = match mine {
                        None => format!("Scarica «{}»", e.name),
                        Some(v) if v != e.version => format!("Prendi i suoi contenuti di «{}»", e.name),
                        Some(_) => continue,
                    };
                    offers.push(OfferVM { peer: ss(id), exam: ss(&e.id), label: ss(label) });
                }
                let info = match k {
                    Sess::Group => String::new(),
                    Sess::Sync => match peer.exams.iter().filter(|e| self.exams.get(&e.id).is_some()).count() {
                        0 => "nessun esame in comune".to_string(),
                        1 => "1 esame sincronizzato".to_string(),
                        n => format!("{n} esami sincronizzati"),
                    },
                    Sess::Share if !p.sending.is_empty() => format!("collegata: può scaricare «{}»", p.sending),
                    Sess::Share => match peer.exams.first() {
                        Some(e) if offers.is_empty() => format!("condivide «{}»: ce l'hai già", e.name),
                        Some(e) => format!("condivide «{}» con te", e.name),
                        None => "nessun esame condiviso".to_string(),
                    },
                };
                let link = match p.direct.get(id) {
                    Some(d) if d.open => "collegamento diretto",
                    Some(_) => "collegamento diretto in apertura…",
                    None if p.failed.contains(id) && self.store.settings().direct_only => {
                        "collegamento diretto non riuscito (solo diretto attivo)"
                    }
                    None => "tramite relay",
                };
                peers.push(PeerVM {
                    id: ss(id),
                    name: ss(&peer.name),
                    info: ss(format!("{info} · {link}")),
                    offers: model(if k == Sess::Share && !p.sending.is_empty() { vec![] } else { offers }),
                });
            }
        }
        // propri dispositivi ora spenti, allineati dalla loro scheda sui relay
        if k == Sess::Sync {
            let online: BTreeSet<&String> = p.engine.as_ref().map(|e| e.peers.keys().collect()).unwrap_or_default();
            for (id, (name, at)) in self.own_cards.iter().filter(|(id, _)| !online.contains(id)) {
                if now - at > p2p::STORED_TTL {
                    continue;
                }
                let label = if name.is_empty() { "Altro dispositivo".to_string() } else { cap(name) };
                peers.push(PeerVM {
                    id: ss(id),
                    name: ss(label),
                    info: ss(format!("non collegato · allineato {}", ago(now - at))),
                    offers: model(Vec::<OfferVM>::new()),
                });
            }
        }
        if p.received > 0 {
            status.push_str(&format!("\nRicevuti {} file di progressi", p.received));
        }
        if !p.notice.is_empty() && (open < p.relays.len() || paused > 0) {
            status.push_str(&format!("\n{}", p.notice));
        }
        Some((status, peers))
    }

    pub(super) fn refresh_sessions(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        match self.session_view(Sess::Sync) {
            Some((status, peers)) => {
                st.set_p2p_on(true);
                st.set_p2p_status(ss(status));
                st.set_p2p_peers(model(peers));
            }
            None => {
                st.set_p2p_on(false);
                st.set_p2p_status(ss("Non collegato"));
                st.set_p2p_peers(model(Vec::<PeerVM>::new()));
            }
        }
        let name = self.exams.get(&self.exams.active).map(|e| e.name.clone()).unwrap_or_default();
        st.set_share_exam(ss(name));
        match self.session_view(Sess::Share) {
            Some((status, peers)) => {
                let p = self.share.as_ref();
                st.set_share_on(true);
                st.set_share_sending(p.is_some_and(|p| !p.sending.is_empty()));
                st.set_share_code(ss(p.map(|p| p.code.clone()).unwrap_or_default()));
                st.set_share_status(ss(status));
                st.set_share_peers(model(peers));
            }
            None => {
                st.set_share_on(false);
                st.set_share_sending(false);
                st.set_share_code(ss(""));
                st.set_share_status(ss(""));
                st.set_share_peers(model(Vec::<PeerVM>::new()));
            }
        }
    }

    // ---------- Bluetooth (Android) ----------

    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    pub(super) fn bt_event(&mut self, kind: i32, text: String, data: Vec<u8>) {
        match kind {
            0 => {
                if let Some((name, addr)) = text.split_once('\n') {
                    if !self.bt.found.iter().any(|(_, a)| a == addr) {
                        self.bt.found.push((name.to_string(), addr.to_string()));
                    }
                }
            }
            1 => {
                self.bt.status = format!("Collegato via Bluetooth a {text}");
                self.bt.connected = Some(text);
                self.bt.found.clear();
                // ci si ripresenta in ogni sessione aperta, così l'altro telefono ci trova anche offline
                let now = Self::now_secs();
                for k in [Sess::Sync, Sess::Share, Sess::Group] {
                    if self.sess(k).is_some() {
                        if let Some(p) = self.sess_mut(k) {
                            p.started = true;
                        }
                        self.with_engine(k, |e, c| e.start(c, now));
                    }
                }
            }
            2 => {
                let Ok(frame) = String::from_utf8(data) else { return };
                let Some((id, tag, content)) = p2p::parse_client_event(&frame) else { return };
                for k in [Sess::Sync, Sess::Share, Sess::Group] {
                    let Some(p) = self.sess(k) else { continue };
                    if p.room.tag != tag {
                        continue;
                    }
                    if let Some(plain) = p.room.open(&content) {
                        let now = Self::now_secs();
                        self.sync_live = !self.skew_held(now);
                        self.with_engine(k, |e, c| e.receive(c, &id, &plain, now));
                        self.sync_live = false;
                    }
                }
            }
            3 => {
                self.bt.connected = None;
                self.bt.status = text;
            }
            _ => self.bt.status = text,
        }
        self.refresh_bt();
    }

    pub(super) fn refresh_bt(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_bt_connected(self.bt.connected.is_some());
        st.set_bt_status(ss(&self.bt.status));
        st.set_bt_devices(model(
            self.bt.found.iter().map(|(n, a)| BtDevVM { name: ss(n), address: ss(a) }).collect::<Vec<_>>(),
        ));
    }
}

/// Relay chiuso: in italiano e breve (l'errore di rete grezzo, in inglese, non serve a chi legge).
/// «8 s fa», «3 min fa», «2 h fa», «ieri».
pub(super) fn ago(secs: i64) -> String {
    match secs.max(0) {
        s if s < 60 => format!("{s} s fa"),
        s if s < 3600 => format!("{} min fa", s / 60),
        s if s < 86400 => format!("{} h fa", s / 3600),
        s if s < 2 * 86400 => "ieri".to_string(),
        s => format!("{} giorni fa", s / 86400),
    }
}

fn cap(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Avviso di un relay che chiede di rallentare o rifiuta per limiti (NIP-01 `rate-limited:`,
/// `blocked:`, `pow:` e testi simili).
fn relay_limited(notice: &str) -> bool {
    let n = notice.to_lowercase();
    ["rate-limit", "rate limit", "ratelimit", "slow down", "too many", "too fast", "blocked", "pow:", "spam"]
        .iter()
        .any(|k| n.contains(k))
}

/// Nome breve di un relay (senza `wss://` e percorso).
pub(super) fn relay_host(url: &str) -> &str {
    let r = url.trim_start_matches("wss://").trim_start_matches("ws://");
    r.split('/').next().unwrap_or(r)
}

fn relay_closed_notice(relay: &str, why: &str) -> String {
    let host = relay.trim_start_matches("wss://").trim_start_matches("ws://").trim_end_matches('/');
    let w = why.to_lowercase();
    let reason = if w.contains("lookup") || w.contains("name or service") || w.contains("dns") {
        "nessuna rete o indirizzo sconosciuto"
    } else if w.contains("timed out") || w.contains("timeout") {
        "non risponde"
    } else if w.contains("refused") {
        "connessione rifiutata"
    } else if w.contains("certificate") || w.contains("tls") {
        "certificato non valido"
    } else {
        "connessione interrotta"
    };
    format!("Relay {host} non raggiungibile: {reason}")
}
