//! Simulazione a più dispositivi della sincronizzazione dei gruppi: amministratore (anche con
//! due dispositivi), membri, chi viene tolto e riammesso, gruppi nati aperti e chiusi dopo.
//! I relay sono una coda in memoria che conserva i messaggi «stored» per `STORED_TTL`.

use super::*;
use crate::p2p::STORED_TTL;

const T0: i64 = 1_800_000_000;

#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)]
enum Wire {
    Msg(GroupMsg),
    /// stato in chiaro (gruppi aperti)
    Status(Status),
}

#[derive(Debug, Clone)]
struct Out {
    wire: Wire,
    stored: bool,
}

fn out(m: GroupMsg, stored: bool) -> Out {
    Out { wire: Wire::Msg(m), stored }
}

/// Un dispositivo con l'app: fa quello che fa il controller dell'app sui messaggi del gruppo.
struct Dev {
    uid: String,
    dev: String,
    name: String,
    gs: Groups,
    join_sent: i64,
    /// ultima ripetizione delle schede di chi non c'è (`cards_sent`, al più ogni 20 s)
    cards_sent: i64,
    /// ultimo invio del proprio stato in risposta a chi arriva (`group_last_send`, ogni 3 s)
    status_sent: i64,
    /// da ricollegare (chiave appena ricevuta)
    reconnect: bool,
    online: bool,
    /// tentativi di rimettere d'accordo le chiavi
    heals: usize,
    /// messaggi ricevuti già visti (i relay ripetono quelli conservati a ogni collegamento)
    toasts: Vec<String>,
    /// versione di prima dell'8 dicembre: non chiede la chiave quando vede un'epoca più nuova
    old: bool,
}

impl Dev {
    fn new(uid: &str, dev: &str, name: &str) -> Dev {
        Dev {
            uid: uid.into(),
            dev: dev.into(),
            name: name.into(),
            gs: Groups::default(),
            join_sent: 0,
            cards_sent: 0,
            status_sent: 0,
            reconnect: false,
            online: true,
            heals: 0,
            toasts: vec![],
            old: false,
        }
    }
    fn g(&self) -> &Group {
        self.gs.active().expect("gruppo attivo")
    }
    fn gm(&mut self) -> &mut Group {
        self.gs.active_mut().expect("gruppo attivo")
    }
    fn has(&self, code: &str) -> bool {
        self.gs.groups.iter().any(|g| g.code == code)
    }
    fn sees(&self, uid: &str) -> bool {
        self.gs.active().is_some_and(|g| g.members.contains_key(uid))
    }
    fn reads(&self) -> bool {
        self.gs.active().is_some_and(|g| !g.needs_key() && !g.key.is_empty())
    }

    /// Crea un gruppo (come `group_create`): chiuso subito, epoca 1.
    fn create(&mut self, name: &str, now: i64) -> (String, Vec<Out>) {
        let code = new_code();
        self.gs.join(&code, name, now);
        let me = self.uid.clone();
        let g = self.gm();
        g.admin = me.clone();
        g.info_at = now;
        g.sign_current_info();
        let _ = g.rekey(&me, &[], now);
        let info = g.info_msg().unwrap();
        (code, vec![out(info, true)])
    }

    /// Gruppo come lo creavano le versioni senza richieste di ingresso (aperto).
    fn create_open(&mut self, name: &str, now: i64) -> (String, Vec<Out>) {
        let code = new_code();
        self.gs.join(&code, name, now);
        let me = self.uid.clone();
        let g = self.gm();
        g.admin = me;
        g.info_at = now;
        g.sign_current_info();
        let info = g.info_msg().unwrap();
        (code, vec![out(info, true)])
    }

    fn invite(&self) -> String {
        invite_link_pinned(&self.g().code, &self.g().name, &self.g().admin_pk)
    }

    fn join(&mut self, link: &str, now: i64) {
        let (code, name, pk) = parse_invite_full(link).unwrap();
        self.gs.join_with_pk(&code, &name, &pk, now);
        // `group_connect`: la prima richiesta del nuovo gruppo va conservata sui relay
        self.join_sent = 0;
    }

    /// Ogni tanto (`group_send`): il proprio stato e, senza chiave, la richiesta di entrare.
    fn tick(&mut self, now: i64) -> Vec<Out> {
        let mut v = vec![];
        let (uid, name, dev) = (self.uid.clone(), self.name.clone(), self.dev.clone());
        let Some(g) = self.gs.active_mut() else { return v };
        // `group_send`: chiave da cambiare (adottata quella di un altro proprio dispositivo)
        if g.rekey_ready(now) {
            let keys = g.rekey(&uid, &[], now);
            v.push(out(g.info_msg().unwrap(), true));
            v.extend(keys.map(|k| out(k, true)));
        }
        let mut st = Status { uid: uid.clone(), name: name.clone(), dev, at: now, ..Default::default() };
        if !g.closed() {
            st.gpk = g.my_pk();
            v.push(Out { wire: Wire::Status(st), stored: false });
        } else if let Some(s) = g.seal(&Inner::Status { status: st }) {
            v.push(out(s, false));
        }
        v.extend(self.ask_key(now));
        v
    }

    /// `group_request_key`: senza chiave (o con una da rifare) la si chiede, al più ogni 60 s.
    fn ask_key(&mut self, now: i64) -> Vec<Out> {
        let (uid, name) = (self.uid.clone(), self.name.clone());
        let Some(g) = self.gs.active_mut() else { return vec![] };
        if !g.wants_join() || now - self.join_sent < 60 || (self.old && !g.key.is_empty()) {
            return vec![];
        }
        let first = self.join_sent == 0;
        self.join_sent = now;
        g.join_req(&uid, &name, "", now).map(|r| out(r, first)).into_iter().collect()
    }

    /// Arrivo nella stanza di qualcuno (`Joined`).
    fn on_joined(&mut self, now: i64) -> Vec<Out> {
        let mut v = vec![];
        if let Some(i) = self.gs.active().and_then(|g| g.info_msg()) {
            v.push(out(i, false));
        }
        v.extend(self.tick(now));
        v.extend(self.send_cards(now));
        v
    }

    /// `group_send_cards`: le schede di chi ora non è collegato, al più ogni 20 s.
    fn send_cards(&mut self, now: i64) -> Vec<Out> {
        if now - self.cards_sent < 20 {
            return vec![];
        }
        let dev = self.dev.clone();
        let Some(g) = self.gs.active() else { return vec![] };
        let cards = g.cards(now, &dev);
        if cards.is_empty() {
            return vec![];
        }
        self.cards_sent = now;
        let m = GroupMsg::Cards { cards };
        if g.closed() {
            g.seal(&Inner::Msg { msg: m }).map(|s| vec![out(s, false)]).unwrap_or_default()
        } else {
            vec![out(m, false)]
        }
    }

    /// `group_send_cards_to_new`: a chi è appena arrivato le schede di tutti (al più ogni 2 s).
    fn send_cards_all(&mut self, now: i64) -> Vec<Out> {
        if now - self.cards_sent < 2 {
            return vec![];
        }
        let dev = self.dev.clone();
        let Some(g) = self.gs.active() else { return vec![] };
        let cards = g.cards_all(now, &dev);
        if cards.is_empty() {
            return vec![];
        }
        self.cards_sent = now;
        let m = GroupMsg::Cards { cards };
        if g.closed() {
            g.seal(&Inner::Msg { msg: m }).map(|s| vec![out(s, false)]).unwrap_or_default()
        } else {
            vec![out(m, false)]
        }
    }

    /// `group_store_card`: la propria scheda conservata sui relay (sigillata se il gruppo è chiuso).
    fn store_card(&mut self, now: i64) -> Vec<Out> {
        let m = GroupMsg::Cards { cards: vec![self.card(now)] };
        let g = self.g();
        if g.closed() {
            g.seal(&Inner::Msg { msg: m }).map(|s| vec![out(s, true)]).unwrap_or_default()
        } else {
            vec![out(m, true)]
        }
    }

    /// `group_status_in`: stato di un membro; a chi non si era mai sentito si ripetono
    /// impostazioni, schede e il proprio stato.
    fn status_in(&mut self, from: &str, st: Status, now: i64) -> Vec<Out> {
        let uid = if st.uid.is_empty() { from.to_string() } else { st.uid.clone() };
        let g = self.gm();
        let fresh = g.members.get(&uid).is_none_or(|m| !m.devices.contains_key(from) || now - m.last_seen > 60);
        let new_member = !g.members.contains_key(&uid);
        g.note_member_key(&uid, &st.gpk);
        g.status_in(from, st, now);
        let new = new_member && self.g().members.contains_key(&uid);
        let mut v = vec![];
        if fresh {
            if let Some(i) = self.g().info_msg() {
                v.push(out(i, false));
            }
            // membro mai sentito (entrato ora o riammesso): le schede di tutti
            v.extend(if new { self.send_cards_all(now) } else { self.send_cards(now) });
            if now - self.status_sent >= 3 {
                self.status_sent = now;
                v.extend(
                    self.tick(now).into_iter().filter(|o| !matches!(&o.wire, Wire::Msg(GroupMsg::JoinReq { .. }))),
                );
            }
        }
        v
    }

    fn recv(&mut self, from: &str, w: &Wire, now: i64) -> Vec<Out> {
        let Some(g) = self.gs.active() else { return vec![] };
        let _ = from;
        match w {
            Wire::Status(st) => {
                if g.closed() {
                    return vec![];
                }
                self.status_in(from, st.clone(), now)
            }
            Wire::Msg(m) => {
                let me = self.uid.clone();
                let mut v = vec![];
                // `group_msg_in`: sigillato dal vivo di un'epoca più vecchia (non dai relay)
                let behind = from != "relay" && matches!(m, GroupMsg::Sealed { epoch, .. } if *epoch < g.epoch);
                match self.gs.control_in(&me, m.clone(), now) {
                    Reaction::None => {
                        if behind {
                            v.extend(self.gm().catch_up(now).map(|k| out(k, false)));
                        }
                    }
                    Reaction::Applied { gone } => {
                        self.toasts.extend(gone);
                        if let Some(i) = self.g().info_msg() {
                            v.push(out(i, false));
                        }
                    }
                    Reaction::Removed { .. } => {
                        self.toasts.push("tolto".into());
                        self.join_sent = 0;
                    }
                    Reaction::Request { name } => self.toasts.push(format!("richiesta {name}")),
                    Reaction::Send(m) => v.push(out(m, false)),
                    Reaction::Joined { .. } => {
                        // `group_connect`: ci si ricollega e i relay ripetono quello che
                        // conservano (arrivato prima della chiave)
                        self.join_sent = 0;
                        self.reconnect = true;
                        v.extend(self.on_joined(now));
                    }
                    Reaction::AskKey if self.old => {}
                    Reaction::AskKey => v.extend(self.tick(now)),
                    Reaction::Heal(ms) => {
                        self.heals += 1;
                        v.extend(ms.into_iter().map(|m| out(m, false)));
                        v.extend(self.ask_key(now));
                    }
                    Reaction::Open(inner) => match inner {
                        Inner::Status { status } => v.extend(self.status_in(from, status, now)),
                        Inner::Msg { msg: GroupMsg::Cards { cards } } => {
                            let g = self.gm();
                            for c in cards {
                                g.card_in(c, now);
                            }
                        }
                        Inner::Msg { .. } => {}
                    },
                    Reaction::Plain(GroupMsg::Cards { cards }) => {
                        let g = self.gm();
                        for c in cards {
                            g.card_in(c, now);
                        }
                    }
                    Reaction::Plain(_) => {}
                }
                v
            }
        }
    }

    /// L'amministratore toglie un membro (`group_kick`).
    fn kick(&mut self, uid: &str, now: i64) -> Vec<Out> {
        let me = self.uid.clone();
        let g = self.gm();
        let keys = g.kick(&me, uid, now);
        let mut v = vec![out(g.info_msg().unwrap(), true)];
        if let Some(k) = keys {
            v.push(out(k, true));
        }
        v
    }

    /// L'amministratore ripara il gruppo (`group_repair`).
    fn repair(&mut self, now: i64) -> Vec<Out> {
        let me = self.uid.clone();
        let g = self.gm();
        let keys = g.repair(&me, now);
        let mut v = vec![out(g.info_msg().unwrap(), true)];
        v.extend(keys.map(|k| out(k, true)));
        v
    }

    /// L'amministratore accetta la richiesta di `uid` (`group_request_decide`).
    fn accept(&mut self, uid: &str, now: i64) -> Vec<Out> {
        let g = self.gm();
        let pk = g.requests.iter().find(|r| r.uid == uid).map(|r| r.pk.clone()).expect("richiesta");
        let k = g.accept(&pk, now).expect("chiave");
        vec![out(g.info_msg().unwrap(), true), out(k, true)]
    }

    /// L'amministratore chiude un gruppo nato aperto (`group_close`).
    fn close(&mut self, now: i64) -> Vec<Out> {
        let me = self.uid.clone();
        let g = self.gm();
        let keys = g.rekey(&me, &[], now);
        let mut v = vec![out(g.info_msg().unwrap(), true)];
        if let Some(k) = keys {
            v.push(out(k, true));
        }
        v
    }

    fn card(&self, now: i64) -> Card {
        Card {
            dev: self.dev.clone(),
            seen: now,
            status: Status { uid: self.uid.clone(), name: self.name.clone(), at: now, ..Default::default() },
        }
    }
}

/// I propri dispositivi si scambiano i gruppi (`Sess::Sync`).
fn sync_own(a: &mut Dev, b: &mut Dev) {
    let (ra, la) = (a.gs.refs(), a.gs.left.clone());
    let (rb, lb) = (b.gs.refs(), b.gs.left.clone());
    b.gs.merge_own(&ra, &la);
    a.gs.merge_own(&rb, &lb);
}

/// La stanza del gruppo: chi è collegato riceve subito, i messaggi «stored» restano sui relay.
struct Net {
    devs: Vec<Dev>,
    stored: Vec<(i64, String, Wire)>,
    /// rete disturbata: messaggi dal vivo persi, doppi e in ordine sparso (vedi `group_chaos`)
    chaos: Option<NetChaos>,
}

struct NetChaos {
    rng: fastrand::Rng,
    loss: f64,
    dup: f64,
}

impl Net {
    fn new(devs: Vec<Dev>) -> Net {
        Net { devs, stored: vec![], chaos: None }
    }
    fn idx(&self, dev: &str) -> usize {
        self.devs.iter().position(|d| d.dev == dev).unwrap()
    }
    fn d(&mut self, dev: &str) -> &mut Dev {
        let i = self.idx(dev);
        &mut self.devs[i]
    }
    fn dv(&self, dev: &str) -> &Dev {
        &self.devs[self.idx(dev)]
    }
    /// Recapita i messaggi di `from` (e quelli che provocano) a chi è collegato nello stesso gruppo.
    fn send(&mut self, from: &str, outs: Vec<Out>, now: i64) {
        let code = self.dv(from).gs.active.clone();
        let mut q: Vec<(String, String, Out)> = outs.into_iter().map(|o| (from.to_string(), code.clone(), o)).collect();
        let mut guard = 0;
        loop {
            // con la rete disturbata i messaggi arrivano in ordine sparso
            let next = match &mut self.chaos {
                Some(c) if !q.is_empty() => Some(q.remove(c.rng.usize(0..q.len()))),
                _ => q.pop(),
            };
            let Some((src, code, o)) = next else { break };
            guard += 1;
            assert!(guard < 10_000, "messaggi in ciclo");
            if o.stored {
                self.stored.push((now, code.clone(), o.wire.clone()));
            }
            for i in 0..self.devs.len() {
                if self.devs[i].dev == src || !self.devs[i].online || self.devs[i].gs.active != code {
                    continue;
                }
                let copies = match &mut self.chaos {
                    Some(c) => {
                        let (x, y) = (c.rng.f64(), c.rng.f64());
                        if x < c.loss {
                            0
                        } else if y < c.dup {
                            2
                        } else {
                            1
                        }
                    }
                    None => 1,
                };
                for _ in 0..copies {
                    let d = &mut self.devs[i];
                    let replies = d.recv(&src, &o.wire, now);
                    let me = d.dev.clone();
                    q.extend(replies.into_iter().map(|r| (me.clone(), code.clone(), r)));
                }
            }
        }
        let again: Vec<String> = self.devs.iter().filter(|d| d.reconnect && d.online).map(|d| d.dev.clone()).collect();
        for d in again {
            self.d(&d).reconnect = false;
            self.connect(&d, now);
        }
    }
    /// Un dispositivo si collega (o entra nella stanza): riceve i messaggi conservati, poi chi
    /// c'è si presenta.
    fn connect(&mut self, dev: &str, now: i64) {
        self.d(dev).online = true;
        let code = self.dv(dev).gs.active.clone();
        let stored: Vec<Wire> =
            self.stored.iter().filter(|(at, c, _)| *c == code && now - at < STORED_TTL).map(|s| s.2.clone()).collect();
        for w in stored {
            let replies = self.d(dev).recv("relay", &w, now);
            self.send(dev, replies, now);
        }
        let mine = self.d(dev).on_joined(now);
        self.send(dev, mine, now);
        let others: Vec<String> = self
            .devs
            .iter()
            .filter(|d| d.online && d.dev != dev && d.gs.active == code)
            .map(|d| d.dev.clone())
            .collect();
        for o in others {
            let outs = self.d(&o).on_joined(now);
            self.send(&o, outs, now);
        }
    }
    fn tick_all(&mut self, now: i64) {
        let devs: Vec<String> = self.devs.iter().filter(|d| d.online).map(|d| d.dev.clone()).collect();
        for d in devs {
            let outs = self.d(&d).tick(now);
            self.send(&d, outs, now);
        }
    }
}

/// Gruppo nuovo (chiuso) con A amministratore e B, C membri accettati.
fn closed_group() -> (Net, String) {
    let mut net =
        Net::new(vec![Dev::new("ua", "da", "Anna"), Dev::new("ub", "db", "Bruno"), Dev::new("uc", "dc", "Carla")]);
    let (code, outs) = net.d("da").create("Studio", T0);
    net.send("da", outs, T0);
    let link = net.dv("da").invite();
    for (u, d) in [("ub", "db"), ("uc", "dc")] {
        net.d(d).join(&link, T0 + 10);
        net.connect(d, T0 + 10);
        assert!(net.dv("da").g().requests.iter().any(|r| r.uid == u), "richiesta di {u}");
        let outs = net.d("da").accept(u, T0 + 20);
        net.send("da", outs, T0 + 20);
        assert!(net.dv(d).reads(), "{u} ha la chiave");
    }
    net.tick_all(T0 + 30);
    for (a, b) in [("da", "ub"), ("db", "uc"), ("dc", "ua"), ("dc", "ub")] {
        assert!(net.dv(a).sees(b), "{a} vede {b}");
    }
    (net, code)
}

/// Bug: chi è stato tolto e rientra con l'invito esce di nuovo da solo (le impostazioni
/// conservate lo elencano ancora tra i rimossi) e non può mai chiedere di rientrare.
#[test]
fn kicked_member_can_ask_again_and_is_readmitted() {
    let (mut net, code) = closed_group();
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    assert!(!net.dv("db").has(&code), "B esce dal gruppo");
    assert!(!net.dv("dc").sees("ub"));
    // rientra con l'invito: resta in attesa, non esce
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    assert!(net.dv("db").has(&code), "B resta in attesa invece di uscire");
    assert!(net.dv("db").g().needs_key());
    // l'amministratore vede la richiesta (con «era stato tolto»)
    let a = net.dv("da").g();
    let r = a.requests.iter().find(|r| r.uid == "ub").expect("richiesta di B");
    assert!(a.removed.contains(&r.uid));
    // una sola richiesta di B (quella del rientro), anche se prima di sapere di essere stato
    // tolto aveva chiesto la chiave nuova
    let bpk = net.d("db").gm().my_pk();
    let reqs: Vec<&JoinRequest> = net.dv("da").g().requests.iter().filter(|r| r.uid == "ub").collect();
    assert!(reqs.len() == 1 && reqs[0].pk == bpk);
    let outs = net.d("da").accept("ub", T0 + 210);
    net.send("da", outs, T0 + 210);
    assert!(net.dv("db").reads(), "B riammesso");
    assert!(!net.dv("da").g().removed.contains(&"ub".to_string()));
    // tutti tornano a vederlo, anche con le impostazioni vecchie ripetute in ritardo
    net.tick_all(T0 + 220);
    assert!(net.dv("da").sees("ub") && net.dv("dc").sees("ub"), "B di nuovo visibile");
    net.connect("db", T0 + 230); // i relay ripetono anche l'Info della rimozione
    assert!(net.dv("db").has(&code) && net.dv("db").reads(), "un'impostazione vecchia non lo toglie");
    // le schede di B passano di nuovo (prima venivano scartate per l'id del dispositivo)
    let card = net.dv("db").card(T0 + 240);
    let g = net.d("dc").gm();
    g.members.remove("ub");
    assert!(g.card_in(card, T0 + 400));
}

/// Bug: il secondo dispositivo di chi è stato tolto riceve la rimozione dopo il rientro e
/// annota l'uscita con l'ora locale: la sincronizzazione cancella il gruppo anche dal primo.
#[test]
fn late_kick_on_own_device_does_not_undo_rejoin() {
    let (mut net, code) = closed_group();
    let mut b2 = Dev::new("ub", "db2", "Bruno");
    sync_own(&mut net.devs[1], &mut b2);
    assert!(b2.has(&code) && b2.reads());
    b2.online = false;
    net.devs.push(b2);
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    // il secondo dispositivo si collega solo ora: vede la rimozione e lascia il gruppo
    net.connect("db2", T0 + 300);
    let i = net.idx("db");
    let j = net.idx("db2");
    let (x, y) = net.devs.split_at_mut(j);
    sync_own(&mut x[i], &mut y[0]);
    assert!(net.dv("db").has(&code), "il rientro resta valido");
    let outs = net.d("da").accept("ub", T0 + 310);
    net.send("da", outs, T0 + 310);
    assert!(net.dv("db").reads());
}

/// Bug: con due dispositivi dell'amministratore la chiave di chi è stato tolto torna da
/// quello rimasto indietro e il cambio di chiave successivo la consegna di nuovo.
#[test]
fn removed_pk_does_not_come_back_from_other_admin_device() {
    let (mut net, _code) = closed_group();
    let mut a2 = Dev::new("ua", "da2", "Anna");
    sync_own(&mut net.devs[0], &mut a2);
    assert!(!a2.g().admin_sk.is_empty() && a2.g().member_pks.len() == 3);
    // B non è collegato quando viene tolto: tiene la sua chiave personale
    net.d("db").online = false;
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    sync_own(&mut net.devs[0], &mut a2);
    assert!(!net.dv("da").g().member_pks.values().any(|u| u == "ub"), "la chiave di B non torna");
    // un altro cambio di chiave (via C) non la consegna a B
    let outs = net.d("da").kick("uc", T0 + 200);
    let keys = outs.iter().find_map(|o| match &o.wire {
        Wire::Msg(GroupMsg::Keys { epoch, at, boxes, sig }) => Some((*epoch, *at, boxes.clone(), sig.clone())),
        _ => None,
    });
    let (e, at, boxes, sig) = keys.unwrap();
    assert!(!net.d("db").gm().keys_in(e, at, &boxes, &sig, T0 + 200), "B non riceve la chiave nuova");
}

/// Bug: le richieste decise su un dispositivo dell'amministratore restano in attesa sull'altro.
#[test]
fn requests_follow_admin_devices() {
    let mut net = Net::new(vec![Dev::new("ua", "da", "Anna"), Dev::new("ud", "dd", "Dario")]);
    let (_code, outs) = net.d("da").create("Studio", T0);
    net.send("da", outs, T0);
    let mut a2 = Dev::new("ua", "da2", "Anna");
    sync_own(&mut net.devs[0], &mut a2);
    net.devs.push(a2);
    let link = net.dv("da").invite();
    net.d("dd").join(&link, T0 + 10);
    net.connect("dd", T0 + 10);
    assert_eq!(net.dv("da2").g().requests.len(), 1);
    let outs = net.d("da").accept("ud", T0 + 20);
    net.send("da", outs, T0 + 20);
    let i = net.idx("da");
    let j = net.idx("da2");
    let (x, y) = net.devs.split_at_mut(j);
    sync_own(&mut x[i], &mut y[0]);
    assert!(net.dv("da2").g().requests.is_empty(), "richiesta già accettata sull'altro dispositivo");
    // e un rifiuto vale anche sull'altro
    let mut e = Dev::new("ue", "de", "Elio");
    e.join(&link, T0 + 30);
    net.devs.push(e);
    net.connect("de", T0 + 30);
    let pk = net.dv("da").g().requests[0].pk.clone();
    net.d("da").gm().refuse(&pk);
    let i = net.idx("da");
    let j = net.idx("da2");
    let (x, y) = net.devs.split_at_mut(j);
    sync_own(&mut x[i], &mut y[0]);
    assert!(net.dv("da2").g().requests.is_empty() && net.dv("da2").g().refused.contains(&pk));
}

/// Gruppo nato aperto (versioni precedenti) chiuso dopo: chi aveva mandato la chiave personale
/// la riceve su tutti i suoi dispositivi; chi non l'aveva mandata chiede ed è segnalato come
/// già membro; chi torna dopo che i relay hanno scartato la consegna la riceve lo stesso.
#[test]
fn preexisting_open_group_closed_later() {
    let mut net = Net::new(vec![
        Dev::new("ua", "da", "Anna"),
        Dev::new("ub", "db", "Bruno"),
        Dev::new("ud", "dd1", "Dario"),
        Dev::new("ud", "dd2", "Dario"),
        Dev::new("uf", "df", "Franca"),
    ]);
    let (code, outs) = net.d("da").create_open("Vecchio", T0 - 10 * 86400);
    net.send("da", outs, T0 - 10 * 86400);
    let link = invite_link(&code, "Vecchio");
    for d in ["db", "dd1", "dd2", "df"] {
        net.d(d).join(&link, T0 - 9 * 86400);
        net.connect(d, T0 - 9 * 86400);
    }
    net.tick_all(T0 - 9 * 86400 + 5);
    assert!(net.dv("db").sees("ud") && net.dv("da").sees("uf"));
    // Elio ha una versione vecchia: si vede, ma non manda la chiave personale
    let mut e = Dev::new("ue", "de", "Elio");
    e.join(&link, T0 - 9 * 86400);
    let st = Status { uid: "ue".into(), name: "Elio".into(), at: T0 - 9 * 86400, ..Default::default() };
    net.devs.push(e);
    net.send("de", vec![Out { wire: Wire::Status(st), stored: false }], T0 - 9 * 86400);
    assert!(net.dv("da").sees("ue"));
    // Franca è offline quando il gruppo viene chiuso, e torna dopo più di un giorno
    net.d("df").online = false;
    net.d("de").online = false;
    let outs = net.d("da").close(T0);
    net.send("da", outs, T0);
    for d in ["db", "dd1", "dd2"] {
        assert!(net.dv(d).reads(), "{d} ha la chiave");
    }
    net.tick_all(T0 + 10);
    assert!(net.dv("db").sees("ud") && net.dv("dd1").sees("ub"));
    // Elio chiede: segnalato come già nel gruppo, mai accettato da solo
    net.d("de").online = true;
    net.d("de").gm().info_epoch = 0; // non ha ancora ricevuto niente
    net.connect("de", T0 + 20);
    let a = net.dv("da").g();
    let r = a.requests.iter().find(|r| r.uid == "ue").expect("richiesta di Elio");
    assert!(a.was_member(&r.uid), "segnalato come già nel gruppo");
    assert!(!net.dv("de").reads());
    // Franca torna dopo 30 ore: la consegna sui relay è scaduta, ma la riceve
    net.d("da").online = false;
    net.connect("df", T0 + 30 * 3600);
    net.tick_all(T0 + 30 * 3600 + 5);
    assert!(net.dv("df").reads(), "Franca riceve la chiave da un altro membro");
}

/// Bug: un messaggio sigillato di un'epoca qualsiasi (anche falso) faceva sembrare chiuso un
/// gruppo aperto e bloccava le impostazioni successive.
#[test]
fn bogus_sealed_epoch_does_not_close_group() {
    let mut net = Net::new(vec![Dev::new("ua", "da", "Anna"), Dev::new("ub", "db", "Bruno")]);
    let (code, outs) = net.d("da").create_open("Aperto", T0);
    net.send("da", outs, T0);
    net.d("db").join(&invite_link(&code, "Aperto"), T0 + 1);
    net.connect("db", T0 + 1);
    let fake = Wire::Msg(GroupMsg::Sealed { epoch: 9, data: "AAAA".into(), kid: String::new() });
    net.d("db").recv("x", &fake, T0 + 2);
    assert!(!net.dv("db").g().closed(), "resta aperto");
    let g = net.d("da").gm();
    g.name = "Nuovo nome".into();
    g.info_at = T0 + 3;
    g.sign_current_info();
    let info = g.info_msg().unwrap();
    net.send("da", vec![out(info, false)], T0 + 3);
    assert_eq!(net.dv("db").g().name, "Nuovo nome");
}

/// Bug: passando a un altro gruppo in attesa entro un minuto la prima richiesta (quella
/// conservata per l'amministratore offline) non partiva.
#[test]
fn first_request_is_stored_after_switching_group() {
    let mut net = Net::new(vec![Dev::new("ua", "da", "Anna"), Dev::new("uc", "dc", "Carla")]);
    let (c1, outs) = net.d("da").create("Uno", T0);
    net.send("da", outs, T0);
    let l1 = net.dv("da").invite();
    let (_c2, outs) = net.d("da").create("Due", T0);
    net.send("da", outs, T0);
    let l2 = net.dv("da").invite();
    net.d("da").online = false;
    net.d("dc").join(&l1, T0 + 5);
    net.connect("dc", T0 + 5);
    net.d("dc").join(&l2, T0 + 10);
    net.connect("dc", T0 + 10);
    let reqs = net.stored.iter().filter(|(_, _, w)| matches!(w, Wire::Msg(GroupMsg::JoinReq { .. }))).count();
    assert_eq!(reqs, 2, "una richiesta conservata per ciascun gruppo");
    let _ = c1;
}

/// Gruppo nato aperto: chi viene tolto può chiedere di rientrare (togliere qualcuno lo rende
/// su approvazione).
#[test]
fn kick_in_open_group_allows_request() {
    let mut net =
        Net::new(vec![Dev::new("ua", "da", "Anna"), Dev::new("ub", "db", "Bruno"), Dev::new("uc", "dc", "Carla")]);
    let (code, outs) = net.d("da").create_open("Aperto", T0);
    net.send("da", outs, T0);
    let link = invite_link(&code, "Aperto");
    for d in ["db", "dc"] {
        net.d(d).join(&link, T0 + 1);
        net.connect(d, T0 + 1);
    }
    net.tick_all(T0 + 2);
    let outs = net.d("da").kick("ub", T0 + 1000);
    net.send("da", outs, T0 + 1000);
    assert!(!net.dv("db").has(&code));
    assert!(net.dv("dc").reads(), "chi resta ha la chiave");
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 1020);
    net.connect("db", T0 + 1020);
    assert!(net.dv("db").has(&code));
    let outs = net.d("da").accept("ub", T0 + 1030);
    net.send("da", outs, T0 + 1030);
    assert!(net.dv("db").reads());
    net.tick_all(T0 + 1040);
    assert!(net.dv("dc").sees("ub"));
}

/// Una consegna di chiavi già vista (stessa epoca, ora e firma) con una casella aggiunta da
/// altri non vale: la firma copre le caselle e si verifica sempre.
#[test]
fn forged_box_on_known_keys_is_rejected() {
    let (mut net, code) = closed_group();
    let (e, at, boxes, sig) = {
        let a = net.d("da").gm();
        let me_pk = a.my_pk();
        let _ = me_pk;
        let k = a.keys_log.last().cloned();
        match k {
            Some(k) => (k.epoch, k.at, k.boxes, k.sig),
            None => {
                let l = net.dv("dc").g().keys_log.last().cloned().expect("consegna ricordata");
                (l.epoch, l.at, l.boxes, l.sig)
            }
        }
    };
    let fake_key = crate::gate::new_group_key();
    // chi aspetta: chiave scelta da un estraneo
    let mut w =
        Group { code: code.clone(), admin_pk: net.dv("da").g().admin_pk.clone(), info_epoch: e, ..Default::default() };
    let wpk = w.my_pk();
    let mut forged = boxes.clone();
    forged.push(crate::gate::key_box(&code, &wpk, e, &fake_key).unwrap());
    assert!(!w.keys_in(e, at, &forged, &sig, T0 + 50), "casella aggiunta rifiutata (in attesa)");
    // il registro di chi l'aveva già vista non la rende valida
    w.keys_log.push(KeysLog { epoch: e, at, boxes: boxes.clone(), sig: sig.clone() });
    assert!(!w.keys_in(e, at, &forged, &sig, T0 + 50), "casella aggiunta rifiutata (consegna nota)");
    // un membro rimasto indietro di un'epoca
    let c = net.d("dc").gm();
    let cpk = c.my_pk();
    c.key.clear();
    let mut forged = boxes;
    forged.retain(|b| b.to != cpk);
    forged.push(crate::gate::key_box(&code, &cpk, e, &fake_key).unwrap());
    assert!(!c.keys_in(e, at, &forged, &sig, T0 + 50), "casella sostituita rifiutata");
}

/// Rientro pochi secondi dopo la rimozione, con l'orologio dell'amministratore avanti e
/// un'altra modifica delle impostazioni nel frattempo: chi rientra resta in attesa.
#[test]
fn quick_rejoin_with_skewed_admin_clock() {
    let (mut net, code) = closed_group();
    // l'orologio dell'amministratore è 4 minuti avanti
    let outs = net.d("da").kick("ub", T0 + 340);
    net.send("da", outs, T0 + 100);
    assert!(!net.dv("db").has(&code));
    let g = net.d("da").gm();
    g.name = "Studio serale".into();
    g.info_at = T0 + 360;
    g.sign_current_info();
    let info = g.info_msg().unwrap();
    net.send("da", vec![out(info, true)], T0 + 110);
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 105);
    net.connect("db", T0 + 105);
    assert!(net.dv("db").has(&code), "resta in attesa");
    net.tick_all(T0 + 170);
    assert!(net.dv("db").has(&code) && net.dv("db").g().needs_key());
    let outs = net.d("da").accept("ub", T0 + 180);
    net.send("da", outs, T0 + 180);
    assert!(net.dv("db").reads());
}

/// Due dispositivi dello stesso utente (chiavi personali diverse) in attesa: due righe che
/// non si scacciano a vicenda e non fanno notificare di nuovo a ogni richiesta.
#[test]
fn two_devices_waiting_do_not_flip() {
    let mut net =
        Net::new(vec![Dev::new("ua", "da", "Anna"), Dev::new("ud", "dd1", "Dario"), Dev::new("ud", "dd2", "Dario")]);
    let (_code, outs) = net.d("da").create("Studio", T0);
    net.send("da", outs, T0);
    let link = net.dv("da").invite();
    for d in ["dd1", "dd2"] {
        net.d(d).join(&link, T0 + 1);
        net.connect(d, T0 + 1);
    }
    let n = net.dv("da").toasts.iter().filter(|t| t.starts_with("richiesta")).count();
    for i in 1..5 {
        net.tick_all(T0 + 1 + 61 * i);
    }
    let a = net.dv("da");
    assert_eq!(a.g().requests.iter().filter(|r| r.uid == "ud").count(), 2);
    assert_eq!(a.toasts.iter().filter(|t| t.starts_with("richiesta")).count(), n, "nessuna notifica nuova");
}

/// Un sigillato falso con epoca alta fa chiedere la chiave una volta sola.
#[test]
fn bogus_sealed_asks_once() {
    let (mut net, _code) = closed_group();
    let fake = Wire::Msg(GroupMsg::Sealed { epoch: 99, data: "AAAA".into(), kid: String::new() });
    let mut reqs = 0;
    for i in 0..5 {
        let outs = net.d("dc").recv("x", &fake, T0 + 100 + 70 * i);
        reqs += outs.iter().filter(|o| matches!(o.wire, Wire::Msg(GroupMsg::JoinReq { .. }))).count();
        let outs = net.d("dc").tick(T0 + 135 + 70 * i);
        reqs += outs.iter().filter(|o| matches!(o.wire, Wire::Msg(GroupMsg::JoinReq { .. }))).count();
    }
    assert!(reqs <= 5, "al più una richiesta per sigillato ricevuto, non una al minuto per sempre: {reqs}");
    let outs = net.d("dc").tick(T0 + 1000);
    assert!(!outs.iter().any(|o| matches!(o.wire, Wire::Msg(GroupMsg::JoinReq { .. }))), "poi smette");
}

/// Bug (prova dal vivo): chi è stato tolto e rientra, accettato subito, vede solo sé e
/// l'amministratore. Le schede conservate degli altri gli arrivano prima della chiave e si
/// perdevano; l'amministratore le aveva appena ripetute (al suo arrivo, senza chiave) e il limite
/// di 20 s gli impediva di ripeterle quando ha la chiave.
#[test]
fn readmitted_member_sees_everyone() {
    let (mut net, code) = closed_group();
    let mut d = Dev::new("ud", "dd", "Dario");
    d.online = false;
    net.devs.push(d);
    let link = net.dv("da").invite();
    net.d("dd").join(&link, T0 + 40);
    net.connect("dd", T0 + 40);
    let outs = net.d("da").accept("ud", T0 + 45);
    net.send("da", outs, T0 + 45);
    net.tick_all(T0 + 50);
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    assert!(!net.dv("db").has(&code));
    // C e D lasciano la propria scheda sui relay e chiudono l'app
    for x in ["dc", "dd"] {
        let outs = net.d(x).store_card(T0 + 110);
        net.send(x, outs, T0 + 110);
        net.d(x).online = false;
    }
    // B rientra con l'invito; l'amministratore accetta pochi secondi dopo
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    let outs = net.d("da").accept("ub", T0 + 205);
    net.send("da", outs, T0 + 205);
    assert!(net.dv("db").reads());
    net.tick_all(T0 + 215);
    for u in ["ua", "uc", "ud"] {
        assert!(net.dv("db").sees(u), "B rientrato vede {u}");
    }
    assert!(net.dv("da").sees("uc") && net.dv("da").sees("ud") && net.dv("da").sees("ub"));
}

/// Come sopra, ma l'amministratore chiude l'app appena accettato: chiave e schede degli altri
/// arrivano a B solo dai relay, in qualunque ordine.
#[test]
fn readmitted_member_sees_everyone_from_relays() {
    let (mut net, code) = closed_group();
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    let outs = net.d("dc").store_card(T0 + 110);
    net.send("dc", outs, T0 + 110);
    net.d("dc").online = false;
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    net.d("db").online = false;
    let outs = net.d("da").accept("ub", T0 + 300);
    net.send("da", outs, T0 + 300);
    let outs = net.d("da").store_card(T0 + 300);
    net.send("da", outs, T0 + 300);
    net.d("da").online = false;
    // i relay restituiscono prima i più recenti
    net.stored.reverse();
    net.connect("db", T0 + 400);
    assert!(net.dv("db").has(&code) && net.dv("db").reads());
    assert!(net.dv("db").sees("uc") && net.dv("db").sees("ua"), "B vede C e A dalle schede conservate");
}

/// Nessuna scheda conservata (scadute): gli altri li conosce solo l'amministratore, che le
/// ripete appena compare un membro nuovo anche se le aveva ripetute pochi secondi prima.
#[test]
fn admin_repeats_cards_to_readmitted_member() {
    let (mut net, _code) = closed_group();
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    net.d("dc").online = false;
    net.stored.clear();
    // l'amministratore ha appena ripetuto le schede per un altro motivo
    net.d("da").cards_sent = T0 + 195;
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    let outs = net.d("da").accept("ub", T0 + 205);
    net.send("da", outs, T0 + 205);
    assert!(net.dv("db").sees("uc"), "B vede C dalle schede dell'amministratore");
}

/// Chi era offline durante rimozione e riammissione: tornando trova sui relay la scheda di B
/// (più recente, arriva per prima) e poi le impostazioni che lo riammettono; deve vederlo.
#[test]
fn offline_member_sees_readmitted_member_on_return() {
    let (mut net, _code) = closed_group();
    net.d("dc").online = false;
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    let outs = net.d("da").accept("ub", T0 + 205);
    net.send("da", outs, T0 + 205);
    let outs = net.d("db").store_card(T0 + 210);
    net.send("db", outs, T0 + 210);
    net.d("db").online = false;
    net.d("da").online = false;
    net.stored.reverse();
    net.connect("dc", T0 + 300);
    assert!(net.dv("dc").reads(), "C ha la chiave nuova");
    assert!(net.dv("dc").sees("ub"), "C vede B riammesso");
}

/// Come sopra, ma C aveva già la chiave nuova (era collegato alla rimozione): la scheda di B si
/// apre subito, prima delle impostazioni che lo riammettono.
#[test]
fn member_with_key_sees_readmitted_member_on_return() {
    let (mut net, _code) = closed_group();
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    net.d("dc").online = false;
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    let outs = net.d("da").accept("ub", T0 + 205);
    net.send("da", outs, T0 + 205);
    let outs = net.d("db").store_card(T0 + 210);
    net.send("db", outs, T0 + 210);
    net.d("db").online = false;
    net.d("da").online = false;
    net.stored.reverse();
    net.connect("dc", T0 + 300);
    assert!(net.dv("dc").sees("ub"), "C vede B riammesso");
}

/// La prova dal vivo come probabilmente è andata: gli altri hanno l'app chiusa da prima della
/// rimozione, B aspetta più di un minuto prima di essere accettato.
#[test]
fn readmitted_member_sees_offline_members_plain_timeline() {
    let (mut net, _code) = closed_group();
    let outs = net.d("dc").store_card(T0 + 40);
    net.send("dc", outs, T0 + 40);
    net.d("dc").online = false;
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    for t in [230, 260, 290] {
        net.tick_all(T0 + t);
    }
    let outs = net.d("da").accept("ub", T0 + 300);
    net.send("da", outs, T0 + 300);
    net.tick_all(T0 + 310);
    assert!(net.dv("db").sees("uc"), "B vede C");
}

/// La prova dal vivo (riprodotta anche con tre istanze dell'app su un relay locale): C chiude
/// l'app poco prima che B venga riaccettato. Per l'amministratore C è ancora «collegato» (meno
/// di `ONLINE_SECS`), quindi non ne ripeteva la scheda, e C non c'è più per mandarla da sé.
#[test]
fn readmitted_member_sees_who_just_left() {
    let (mut net, _code) = closed_group();
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 120);
    net.connect("db", T0 + 120);
    net.tick_all(T0 + 150);
    net.d("dc").online = false;
    let outs = net.d("da").accept("ub", T0 + 170);
    net.send("da", outs, T0 + 170);
    net.tick_all(T0 + 180);
    assert!(net.dv("db").sees("uc"), "B vede C, uscito da poco");
}

/// Segnalazione: un membro esce da solo dal gruppo, chiede di rientrare con il codice e
/// l'amministratore lo accetta. Poi scende in pista: l'amministratore e gli altri devono vedere
/// i suoi stati nuovi (non solo la voce vecchia rimasta in classifica).
#[test]
fn member_who_left_and_is_readmitted_is_seen_live() {
    let (mut net, code) = closed_group();
    net.d("db").gs.leave_at(&code, T0 + 100);
    assert!(!net.dv("db").has(&code));
    let link = net.dv("da").invite();
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    assert!(net.dv("db").g().needs_key(), "B aspetta l'approvazione");
    assert!(net.dv("da").g().requests.iter().any(|r| r.uid == "ub"), "richiesta di B");
    let outs = net.d("da").accept("ub", T0 + 210);
    net.send("da", outs, T0 + 210);
    assert!(net.dv("db").reads(), "B riammesso");
    net.tick_all(T0 + 300);
    let at = |net: &Net, d: &str| {
        net.dv(d).g().members.get("ub").and_then(|m| m.devices.get("db")).map(|x| x.status.at).unwrap_or(0)
    };
    assert_eq!(at(&net, "da"), T0 + 300, "l'amministratore riceve gli stati nuovi di B");
    assert_eq!(at(&net, "dc"), T0 + 300, "C riceve gli stati nuovi di B");
    assert!(net.dv("db").sees("ua") && net.dv("db").sees("uc"));
}

/// Segnalazione (telefono dell'amministratore): B tolto e riammesso, poi uscito da solo e
/// riammesso di nuovo; D in pista. L'amministratore vedeva solo D dal vivo: né gli stati di B
/// né la scheda aggiornata di C (che B invece vedeva).
#[test]
fn kicked_readmitted_left_readmitted_is_seen_live() {
    let (mut net, code) = closed_group();
    let mut d = Dev::new("ud", "dd", "Dario");
    d.online = false;
    net.devs.push(d);
    let link = net.dv("da").invite();
    net.d("dd").join(&link, T0 + 40);
    net.connect("dd", T0 + 40);
    let outs = net.d("da").accept("ud", T0 + 45);
    net.send("da", outs, T0 + 45);
    net.tick_all(T0 + 50);
    // tolto e riammesso
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    net.d("db").join(&link, T0 + 200);
    net.connect("db", T0 + 200);
    let outs = net.d("da").accept("ub", T0 + 210);
    net.send("da", outs, T0 + 210);
    net.tick_all(T0 + 220);
    // uscito da solo e riammesso
    net.d("db").gs.leave_at(&code, T0 + 300);
    net.d("db").join(&link, T0 + 400);
    net.connect("db", T0 + 400);
    assert!(net.dv("da").g().requests.iter().any(|r| r.uid == "ub"), "seconda richiesta di B");
    let outs = net.d("da").accept("ub", T0 + 410);
    net.send("da", outs, T0 + 410);
    assert!(net.dv("db").reads(), "B riammesso la seconda volta");
    net.tick_all(T0 + 500);
    let at = |net: &Net, d: &str, u: &str, dev: &str| {
        net.dv(d).g().members.get(u).and_then(|m| m.devices.get(dev)).map(|x| x.status.at).unwrap_or(0)
    };
    for x in ["da", "dc", "dd"] {
        assert_eq!(at(&net, x, "ub", "db"), T0 + 500, "{x} riceve gli stati nuovi di B");
    }
    // C lascia la scheda aggiornata sui relay e chiude; tutti la leggono
    let outs = net.d("dc").store_card(T0 + 600);
    net.send("dc", outs, T0 + 600);
    net.d("dc").online = false;
    for x in ["da", "db", "dd"] {
        assert_eq!(at(&net, x, "uc", "dc"), T0 + 600, "{x} riceve la scheda nuova di C");
    }
    // l'amministratore riapre l'app: rilegge dai relay
    net.d("da").online = false;
    net.connect("da", T0 + 700);
    net.tick_all(T0 + 710);
    assert_eq!(at(&net, "da", "ub", "db"), T0 + 710);
}

/// Caso reale (diagnostica): l'amministratore usa telefono e PC. Il PC, rimasto spento per giorni,
/// toglie e riammette con impostazioni e chiave vecchie: nascono due chiavi diverse con la stessa
/// epoca e un elenco dei rimossi che, sul telefono, riporta tra i rimossi chi era stato riammesso.
/// Quando tutti tornano in rete i dispositivi devono ritrovarsi su una sola chiave e vedersi.
#[test]
fn two_admin_devices_acting_apart_converge_on_one_key() {
    let (mut net, code) = closed_group();
    let link = net.dv("da").invite();
    let mut d = Dev::new("ud", "dd", "Dario");
    d.online = false;
    net.devs.push(d);
    net.d("dd").join(&link, T0 + 40);
    net.connect("dd", T0 + 40);
    let outs = net.d("da").accept("ud", T0 + 45);
    net.send("da", outs, T0 + 45);
    // il PC dell'amministratore, allineato col telefono, poi spento
    let mut pc = Dev::new("ua", "pc", "Anna");
    sync_own(&mut net.devs[0], &mut pc);
    pc.online = false;
    net.devs.push(pc);
    net.tick_all(T0 + 50);
    // dal telefono: tolto D (epoca 2)
    let outs = net.d("da").kick("ud", T0 + 100);
    net.send("da", outs, T0 + 100);
    // giorni dopo (i relay hanno dimenticato tutto): telefono spento, PC acceso
    let t = T0 + STORED_TTL + 1000;
    net.d("da").online = false;
    net.connect("pc", t);
    net.tick_all(t + 10);
    // B esce da solo e chiede di rientrare: lo accetta il PC
    net.d("db").gs.leave_at(&code, t + 20);
    net.d("db").join(&link, t + 30);
    net.connect("db", t + 30);
    assert!(net.dv("pc").g().requests.iter().any(|r| r.uid == "ub"), "il PC riceve la richiesta di B");
    let outs = net.d("pc").accept("ub", t + 40);
    net.send("pc", outs, t + 40);
    // dal PC (che non sa del telefono) tolto anche C, poi il PC si spegne
    let outs = net.d("pc").kick("uc", t + 50);
    net.send("pc", outs, t + 50);
    net.tick_all(t + 60);
    net.d("pc").online = false;
    // il telefono torna (senza ancora allinearsi col PC) e toglie D di nuovo per sicurezza
    net.connect("da", t + 100);
    let outs = net.d("da").kick("ud", t + 110);
    net.send("da", outs, t + 110);
    // poi tutti in rete; telefono e PC si allineano
    net.connect("pc", t + 200);
    let (i, j) = (net.idx("da"), net.idx("pc"));
    let (x, y) = net.devs.split_at_mut(j);
    sync_own(&mut x[i], &mut y[0]);
    for k in 0..6 {
        net.tick_all(t + 300 + k * 60);
        let (i, j) = (net.idx("da"), net.idx("pc"));
        let (x, y) = net.devs.split_at_mut(j);
        sync_own(&mut x[i], &mut y[0]);
    }
    let now = t + 700;
    net.tick_all(now);
    let keys: Vec<(String, u32, String)> = ["da", "pc", "db"]
        .iter()
        .map(|d| {
            (d.to_string(), net.dv(d).g().epoch, crate::p2p::sha256_hex(net.dv(d).g().key.as_bytes())[..8].to_string())
        })
        .collect();
    assert!(keys.windows(2).all(|w| w[0].1 == w[1].1 && w[0].2 == w[1].2), "una sola chiave: {keys:?}");
    assert!(!net.dv("da").g().removed.contains(&"ub".to_string()), "B riammesso non è tra i rimossi");
    let seen = |net: &Net, d: &str, u: &str, dev: &str| {
        net.dv(d).g().members.get(u).and_then(|m| m.devices.get(dev)).map(|x| x.status.at).unwrap_or(0)
    };
    assert_eq!(seen(&net, "da", "ub", "db"), now, "il telefono vede B dal vivo");
    assert_eq!(seen(&net, "db", "ua", "da"), now, "B vede il telefono dal vivo");
}

/// Come sopra, ma il PC toglie qualcuno appena acceso, quando nessun membro è in rete: non ha
/// ancora saputo dell'epoca del telefono e ne crea una con lo stesso numero.
#[test]
fn admin_device_acting_alone_does_not_fork_key_or_removed_list() {
    let (mut net, _code) = closed_group();
    let link = net.dv("da").invite();
    let mut d = Dev::new("ud", "dd", "Dario");
    d.online = false;
    net.devs.push(d);
    net.d("dd").join(&link, T0 + 40);
    net.connect("dd", T0 + 40);
    let outs = net.d("da").accept("ud", T0 + 45);
    net.send("da", outs, T0 + 45);
    let mut pc = Dev::new("ua", "pc", "Anna");
    sync_own(&mut net.devs[0], &mut pc);
    pc.online = false;
    net.devs.push(pc);
    net.tick_all(T0 + 50);
    // telefono: tolto D (epoca 2)
    let outs = net.d("da").kick("ud", T0 + 100);
    net.send("da", outs, T0 + 100);
    // giorni dopo: tutti spenti, il PC si accende da solo e toglie C
    let t = T0 + STORED_TTL + 1000;
    for x in ["da", "db", "dc", "dd"] {
        net.d(x).online = false;
    }
    net.connect("pc", t);
    let outs = net.d("pc").kick("uc", t + 10);
    net.send("pc", outs, t + 10);
    // poi tornano telefono e B; più tardi il PC; telefono e PC si allineano
    net.connect("da", t + 100);
    net.connect("db", t + 100);
    net.connect("pc", t + 200);
    for k in 0..6 {
        let (i, j) = (net.idx("da"), net.idx("pc"));
        let (x, y) = net.devs.split_at_mut(j);
        sync_own(&mut x[i], &mut y[0]);
        net.tick_all(t + 300 + k * 60);
    }
    let now = t + 700;
    net.tick_all(now);
    let keys: Vec<(String, u32, String)> = ["da", "pc", "db"]
        .iter()
        .map(|d| {
            (d.to_string(), net.dv(d).g().epoch, crate::p2p::sha256_hex(net.dv(d).g().key.as_bytes())[..8].to_string())
        })
        .collect();
    assert!(keys.windows(2).all(|w| w[0].1 == w[1].1 && w[0].2 == w[1].2), "una sola chiave: {keys:?}");
    for x in ["da", "pc"] {
        let r = &net.dv(x).g().removed;
        assert!(r.contains(&"ud".to_string()) && r.contains(&"uc".to_string()), "{x}: restano tolti D e C: {r:?}");
    }
    let seen = |net: &Net, d: &str, u: &str, dev: &str| {
        net.dv(d).g().members.get(u).and_then(|m| m.devices.get(dev)).map(|x| x.status.at).unwrap_or(0)
    };
    assert_eq!(seen(&net, "da", "ub", "db"), now, "il telefono vede B dal vivo");
    assert_eq!(seen(&net, "db", "ua", "da"), now, "B vede il telefono dal vivo");
    assert_eq!(seen(&net, "pc", "ub", "db"), now, "il PC vede B dal vivo");
    // chi è stato tolto (da un dispositivo o dall'altro) non ha la chiave finale, nemmeno
    // tornando in rete e leggendo quello che i relay conservano
    let fin = net.dv("da").g().key.clone();
    for x in ["dc", "dd"] {
        net.connect(x, now + 10);
    }
    net.tick_all(now + 70);
    for x in ["dc", "dd"] {
        assert!(!holds(&net, x, &fin), "{x} non deve avere la chiave finale");
    }
    assert_eq!(net.dv("db").g().key, fin, "B ha ancora la chiave finale");
}

fn holds(net: &Net, dev: &str, key: &str) -> bool {
    net.dv(dev).gs.groups.iter().any(|g| g.key == key)
}

fn key_ids(net: &Net, devs: &[&str]) -> Vec<(String, u32, String)> {
    devs.iter()
        .map(|d| {
            let g = net.dv(d).g();
            (d.to_string(), g.epoch, crate::p2p::sha256_hex(g.key.as_bytes())[..8].to_string())
        })
        .collect()
}

fn sync_pair(net: &mut Net, a: &str, b: &str) {
    let (i, j) = (net.idx(a), net.idx(b));
    let (lo, hi) = (i.min(j), i.max(j));
    let (x, y) = net.devs.split_at_mut(hi);
    sync_own(&mut x[lo], &mut y[0]);
}

/// Tre dispositivi dell'amministratore che agiscono ognuno per conto suo con la stessa epoca:
/// due perdono e cambiano chiave insieme, ma si arriva comunque a una chiave sola (e chi è
/// stato tolto da uno qualsiasi resta fuori).
#[test]
fn three_admin_devices_settle_on_one_key() {
    let (mut net, _code) = closed_group();
    let link = net.dv("da").invite();
    let mut d = Dev::new("ud", "dd", "Dario");
    d.online = false;
    net.devs.push(d);
    net.d("dd").join(&link, T0 + 40);
    net.connect("dd", T0 + 40);
    let outs = net.d("da").accept("ud", T0 + 45);
    net.send("da", outs, T0 + 45);
    for x in ["pc", "tab"] {
        let mut o = Dev::new("ua", x, "Anna");
        sync_own(&mut net.devs[0], &mut o);
        o.online = false;
        net.devs.push(o);
    }
    let t = T0 + STORED_TTL + 1000;
    for x in ["da", "db", "dc", "dd"] {
        net.d(x).online = false;
    }
    // ognuno da solo, giorni diversi: il telefono toglie D, il PC C, il tablet nessuno ma
    // cambia la chiave chiudendo di nuovo
    net.connect("da", t);
    let outs = net.d("da").kick("ud", t + 10);
    net.send("da", outs, t + 10);
    net.d("da").online = false;
    let t2 = t + STORED_TTL + 1000;
    net.connect("pc", t2);
    let outs = net.d("pc").kick("uc", t2 + 10);
    net.send("pc", outs, t2 + 10);
    net.d("pc").online = false;
    let t3 = t2 + STORED_TTL + 1000;
    net.connect("tab", t3);
    let outs = net.d("tab").kick("ux", t3 + 10);
    net.send("tab", outs, t3 + 10);
    // tutti in rete (senza allinearsi tra loro), poi un giro di allineamenti
    for x in ["da", "pc", "db"] {
        net.connect(x, t3 + 100);
    }
    for k in 0..8 {
        net.tick_all(t3 + 200 + k * 60);
        if k == 3 {
            sync_pair(&mut net, "da", "pc");
            sync_pair(&mut net, "pc", "tab");
            sync_pair(&mut net, "da", "tab");
        }
    }
    let now = t3 + 800;
    net.tick_all(now);
    let keys = key_ids(&net, &["da", "pc", "tab", "db"]);
    assert!(
        keys.windows(2).all(|w| w[1..] == w[..1] || (w[0].1, &w[0].2) == (w[1].1, &w[1].2)),
        "una sola chiave: {keys:?}"
    );
    assert!(keys[0].1 <= 8, "l'epoca si ferma presto: {keys:?}");
    for x in ["da", "pc", "tab"] {
        let r = &net.dv(x).g().removed;
        assert!(r.contains(&"ud".to_string()) && r.contains(&"uc".to_string()), "{x}: restano tolti D e C: {r:?}");
    }
    let fin = net.dv("da").g().key.clone();
    for x in ["dc", "dd"] {
        net.connect(x, now + 10);
    }
    net.tick_all(now + 70);
    for x in ["dc", "dd"] {
        assert!(!holds(&net, x, &fin), "{x} non deve avere la chiave finale");
    }
    assert_eq!(net.dv("db").g().key, fin, "B ha la chiave finale");
}

/// Un sigillato falso della propria epoca non cambia niente: al più una consegna ripetuta e
/// una richiesta ogni tanto, mai un cambio di chiave.
#[test]
fn bogus_same_epoch_sealed_changes_nothing() {
    let (mut net, _code) = closed_group();
    let before = key_ids(&net, &["da", "db", "dc"]);
    let ep = net.dv("da").g().epoch;
    for k in 0..20 {
        let w = Wire::Msg(GroupMsg::Sealed { epoch: ep, data: format!("spazzatura{k}"), kid: String::new() });
        for x in ["da", "db"] {
            let outs = net.d(x).recv("estraneo", &w, T0 + 100 + k);
            net.send(x, outs, T0 + 100 + k);
        }
    }
    assert_eq!(key_ids(&net, &["da", "db", "dc"]), before, "nessuna chiave cambia");
    assert!(!net.dv("da").g().rekey_due);
    assert_eq!(net.dv("da").heals, 1, "l'amministratore ripete la consegna una volta sola");
    assert_eq!(net.dv("db").heals, 1);
}

/// Riammissione decisa sul PC: arriva al telefono con l'allineamento e le impostazioni vecchie
/// del telefono (che lo elencano ancora tra i rimossi), ripetute dai membri, non la annullano.
#[test]
fn readmission_on_other_admin_device_survives_old_info() {
    let (mut net, code) = closed_group();
    let mut pc = Dev::new("ua", "pc", "Anna");
    sync_own(&mut net.devs[0], &mut pc);
    net.devs.push(pc);
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    sync_pair(&mut net, "da", "pc");
    let old_info = net.dv("da").g().info_msg().unwrap();
    // il telefono si spegne; B chiede di rientrare e il PC lo accetta
    net.d("da").online = false;
    let link = net.dv("pc").invite();
    net.d("db").gs.leave_at(&code, T0 + 200);
    net.d("db").join(&link, T0 + 210);
    net.connect("db", T0 + 210);
    let outs = net.d("pc").accept("ub", T0 + 220);
    net.send("pc", outs, T0 + 220);
    assert!(net.dv("db").reads(), "B riammesso ha la chiave");
    // il telefono torna e riceve prima le sue impostazioni vecchie, poi si allinea col PC
    net.connect("da", T0 + 300);
    let outs = net.d("da").recv("relay", &Wire::Msg(old_info.clone()), T0 + 301);
    net.send("da", outs, T0 + 301);
    sync_pair(&mut net, "da", "pc");
    let outs = net.d("da").recv("relay", &Wire::Msg(old_info), T0 + 302);
    net.send("da", outs, T0 + 302);
    net.tick_all(T0 + 400);
    for x in ["da", "pc"] {
        let g = net.dv(x).g();
        assert!(!g.excluded("ub"), "{x}: B resta riammesso ({:?}, {:?})", g.removed, g.roster);
    }
    assert_eq!(net.dv("db").g().key, net.dv("da").g().key, "B ha la chiave del telefono");
    assert!(net.dv("da").sees("ub") && net.dv("db").sees("ua"));
}

/// Come prima dell'aggiornamento: il telefono ha tolto D senza ricordarne decisione né chiave
/// personale. Il PC, che non lo sa, toglie un altro da solo e non torna più (come un vecchio
/// dispositivo dimenticato): la sua chiave, data anche a D, arriva al telefono dai relay.
/// Qualunque chiave vinca il pareggio, D non deve avere quella finale (si ripete: le chiavi
/// sono casuali).
#[test]
fn legacy_removal_without_records_stays_closed() {
    for _ in 0..20 {
        let (mut net, _code) = closed_group();
        let link = net.dv("da").invite();
        let mut d = Dev::new("ud", "dd", "Dario");
        d.online = false;
        net.devs.push(d);
        net.d("dd").join(&link, T0 + 40);
        net.connect("dd", T0 + 40);
        let outs = net.d("da").accept("ud", T0 + 45);
        net.send("da", outs, T0 + 45);
        // D è spento quando viene tolto: tiene il gruppo e la chiave vecchia
        net.d("dd").online = false;
        let mut pc = Dev::new("ua", "pc", "Anna");
        sync_own(&mut net.devs[0], &mut pc);
        pc.online = false;
        net.devs.push(pc);
        net.tick_all(T0 + 50);
        let outs = net.d("da").kick("ud", T0 + 100);
        net.send("da", outs, T0 + 100);
        // versione di prima: niente registro delle decisioni né chiavi dei rimossi
        let g = net.d("da").gm();
        g.roster.clear();
        g.out_pks.clear();
        let t = T0 + STORED_TTL + 1000;
        for x in ["da", "db", "dc", "dd"] {
            net.d(x).online = false;
        }
        net.connect("pc", t);
        let outs = net.d("pc").kick("ux", t + 10);
        net.send("pc", outs, t + 10);
        net.d("pc").online = false;
        net.connect("da", t + 100);
        net.connect("db", t + 100);
        for k in 0..6 {
            net.tick_all(t + 300 + k * 150);
        }
        let now = t + 1300;
        net.tick_all(now);
        let keys = key_ids(&net, &["da", "db"]);
        assert!(keys.windows(2).all(|w| (w[0].1, &w[0].2) == (w[1].1, &w[1].2)), "una sola chiave: {keys:?}");
        assert!(keys[0].1 <= 8, "l'epoca si ferma presto: {keys:?}");
        let fin = net.dv("da").g().key.clone();
        net.connect("dd", now + 10);
        net.tick_all(now + 200);
        assert!(!holds(&net, "dd", &fin), "D non deve avere la chiave finale ({keys:?})");
        assert_eq!(net.dv("db").g().key, fin, "B ha la chiave finale");
        assert!(net.dv("da").g().excluded("ud"), "il telefono tiene fuori D");
    }
}

/// «Ripara il gruppo» dal telefono: chi era stato tolto (spento, con il gruppo ancora salvato)
/// torna con la chiave nuova senza chiedere; il PC dell'amministratore, non allineato, segue le
/// riammissioni dalle impostazioni firmate e non cambia la chiave per toglierlo di nuovo.
#[test]
fn repair_readmits_everyone_and_other_admin_device_follows() {
    let (mut net, _code) = closed_group();
    let link = net.dv("da").invite();
    let mut d = Dev::new("ud", "dd", "Dario");
    d.online = false;
    net.devs.push(d);
    net.d("dd").join(&link, T0 + 40);
    net.connect("dd", T0 + 40);
    let outs = net.d("da").accept("ud", T0 + 45);
    net.send("da", outs, T0 + 45);
    net.d("dd").online = false;
    let mut pc = Dev::new("ua", "pc", "Anna");
    sync_own(&mut net.devs[0], &mut pc);
    net.devs.push(pc);
    let outs = net.d("da").kick("ud", T0 + 100);
    net.send("da", outs, T0 + 100);
    net.tick_all(T0 + 130);
    assert!(net.dv("pc").g().excluded("ud"), "il PC sa che D è tolto");
    let (back, _) = net.dv("da").g().repair_preview();
    assert_eq!(back, vec!["ud".to_string()]);
    // giorni dopo (i relay non hanno più la rimozione)
    let t = T0 + STORED_TTL + 1000;
    net.tick_all(t);
    let outs = net.d("da").repair(t + 10);
    net.send("da", outs, t + 10);
    net.connect("dd", t + 20);
    for k in 0..4 {
        net.tick_all(t + 60 + k * 30);
    }
    let now = t + 300;
    net.tick_all(now);
    let keys = key_ids(&net, &["da", "pc", "db", "dc", "dd"]);
    assert!(keys.windows(2).all(|w| (w[0].1, &w[0].2) == (w[1].1, &w[1].2)), "una sola chiave: {keys:?}");
    for x in ["da", "pc"] {
        let g = net.dv(x).g();
        assert!(g.removed.is_empty() && !g.excluded("ud") && !g.rekey_due, "{x}: {:?} {:?}", g.removed, g.roster);
    }
    let seen = |net: &Net, d: &str, u: &str, dev: &str| {
        net.dv(d).g().members.get(u).and_then(|m| m.devices.get(dev)).map(|x| x.status.at).unwrap_or(0)
    };
    assert_eq!(seen(&net, "da", "ud", "dd"), now, "il telefono vede D");
    assert_eq!(seen(&net, "dd", "ua", "da"), now, "D vede il telefono");
}

/// Un registro delle decisioni manomesso (riammissione inventata) non vale: la firma è
/// dell'amministratore sulle decisioni e sull'istante delle impostazioni.
#[test]
fn forged_roster_log_is_ignored() {
    let (mut net, _code) = closed_group();
    let mut pc = Dev::new("ua", "pc", "Anna");
    sync_own(&mut net.devs[0], &mut pc);
    net.devs.push(pc);
    let outs = net.d("da").kick("ub", T0 + 100);
    net.send("da", outs, T0 + 100);
    let GroupMsg::Info { admin, name, photo, removed, at, pk, sig, circuit, epoch, log } =
        net.dv("da").g().info_msg().unwrap()
    else {
        panic!("impostazioni")
    };
    let mut log = log.expect("registro firmato");
    log.marks.insert("ub".into(), Mark { at: at + 50, out: false });
    let forged = GroupMsg::Info { admin, name, photo, removed, at, pk, sig, circuit, epoch, log: Some(log) };
    let outs = net.d("pc").recv("db", &Wire::Msg(forged), T0 + 120);
    net.send("pc", outs, T0 + 120);
    assert!(net.dv("pc").g().excluded("ub"), "B resta tolto");
}

/// Riparazione poche ore dopo la rimozione (i relay hanno ancora l'avviso): chi era stato
/// tolto ed era spento, quando torna non deve restare fuori, o almeno deve poter rientrare.
#[test]
fn repair_soon_after_kick_with_member_offline() {
    let (mut net, _code) = closed_group();
    let link = net.dv("da").invite();
    let mut d = Dev::new("ud", "dd", "Dario");
    d.online = false;
    net.devs.push(d);
    net.d("dd").join(&link, T0 + 40);
    net.connect("dd", T0 + 40);
    let outs = net.d("da").accept("ud", T0 + 45);
    net.send("da", outs, T0 + 45);
    net.tick_all(T0 + 60);
    net.d("dd").online = false;
    let outs = net.d("da").kick("ud", T0 + 100);
    net.send("da", outs, T0 + 100);
    net.tick_all(T0 + 130);
    // rekey in sospeso prima della riparazione: dopo deve restare un solo cambio di chiave
    net.d("da").gm().rekey_due = true;
    let e0 = net.dv("da").g().epoch;
    let t = T0 + 3600;
    let outs = net.d("da").repair(t);
    net.send("da", outs, t);
    assert_eq!(net.dv("da").g().epoch, e0 + 1);
    assert!(!net.dv("da").g().rekey_due, "nessun secondo cambio di chiave in sospeso");
    net.connect("dd", t + 20);
    for k in 0..6 {
        net.tick_all(t + 60 + k * 30);
    }
    let now = t + 400;
    net.tick_all(now);
    assert_eq!(net.dv("da").g().epoch, e0 + 1, "la chiave non cambia di nuovo");
    // se D ha letto prima il vecchio avviso è uscito: rientra con l'invito e va accettato a mano
    if net.dv("dd").gs.active().is_none() {
        net.d("dd").join(&link, now + 10);
        net.connect("dd", now + 10);
        net.tick_all(now + 40);
        assert!(net.dv("dd").g().key.is_empty(), "nessuna chiave senza accettazione");
        let outs = net.d("da").accept("ud", now + 50);
        net.send("da", outs, now + 50);
    }
    for k in 0..4 {
        net.tick_all(now + 80 + k * 30);
    }
    let keys = key_ids(&net, &["da", "db", "dc", "dd"]);
    assert!(keys.windows(2).all(|w| (w[0].1, &w[0].2) == (w[1].1, &w[1].2)), "una sola chiave: {keys:?}");
    assert!(net.dv("da").g().removed.is_empty());
}

/// Chi è rimasto con la chiave vecchia (versione che non la chiede, consegna non più sui
/// relay) la riceve da un altro membro che lo sente, anche senza l'amministratore; chi è stato
/// tolto invece no.
#[test]
fn member_passes_new_key_to_one_left_behind_but_not_to_removed() {
    let (mut net, _code) = closed_group();
    net.d("dc").online = false;
    net.d("dc").old = true;
    let outs = net.d("da").repair(T0 + 100);
    net.send("da", outs, T0 + 100);
    net.tick_all(T0 + 130);
    let e = net.dv("da").g().epoch;
    assert_eq!(net.dv("db").g().epoch, e, "B ha la chiave nuova");
    // giorni dopo: l'amministratore non c'è e i relay non hanno più la consegna
    net.d("da").online = false;
    let t = T0 + STORED_TTL + 1000;
    net.connect("dc", t);
    for k in 0..4 {
        net.tick_all(t + 10 + k * 30);
    }
    assert_eq!(net.dv("dc").g().epoch, e, "C ha avuto la chiave da B");
    assert_eq!(net.dv("dc").g().key, net.dv("db").g().key);
    let now = t + 200;
    net.tick_all(now);
    assert!(net.dv("db").sees("uc") && net.dv("dc").sees("ub"));
    assert!(net.dv("db").g().events.iter().any(|e| e.1.contains("chiave vecchia")), "B lo annota");

    // C viene tolto mentre è via: tornando con la chiave vecchia non riceve quella nuova
    let (mut net, _code) = closed_group();
    net.d("dc").online = false;
    net.d("dc").old = true;
    let outs = net.d("da").kick("uc", T0 + 100);
    net.send("da", outs, T0 + 100);
    net.tick_all(T0 + 130);
    let e = net.dv("da").g().epoch;
    net.d("da").online = false;
    let t = T0 + STORED_TTL + 1000;
    net.connect("dc", t);
    for k in 0..4 {
        net.tick_all(t + 10 + k * 30);
    }
    let c = net.dv("dc");
    assert!(
        c.gs.active().is_none_or(|g| g.epoch < e && g.key != net.dv("db").g().key),
        "C tolto resta senza chiave nuova"
    );
}

/// Prova sotto disturbi con un seme: l'amministratore (telefono e PC) toglie, riaccetta e
/// ripara mentre i membri vanno e vengono, con messaggi persi, doppi e in ordine sparso. Dopo
/// la calma: chi è membro ha la chiave dell'amministratore, chi è tolto o aspetta di essere
/// accettato non ha quella attuale, l'epoca non sale senza motivo.
fn group_chaos(seed: u64) {
    let (mut net, _code) = closed_group();
    let link = net.dv("da").invite();
    let mut d = Dev::new("ud", "dd", "Dario");
    d.online = false;
    net.devs.push(d);
    net.d("dd").join(&link, T0 + 40);
    net.connect("dd", T0 + 40);
    let outs = net.d("da").accept("ud", T0 + 45);
    net.send("da", outs, T0 + 45);
    // D ha una versione vecchia: con una chiave in mano non la richiede più da solo
    net.d("dd").old = true;
    let mut pc = Dev::new("ua", "pc", "Anna");
    sync_own(&mut net.devs[0], &mut pc);
    net.devs.push(pc);
    net.tick_all(T0 + 60);
    net.chaos = Some(NetChaos { rng: fastrand::Rng::with_seed(seed), loss: 0.25, dup: 0.1 });
    let rng = |net: &mut Net| net.chaos.as_mut().unwrap().rng.clone();
    let members = ["db", "dc", "dd"];
    let uid = |d: &str| format!("u{}", &d[1..]);
    let mut t = T0 + 100;
    let mut changes = 0u32;
    for _ in 0..40 {
        let mut r = rng(&mut net);
        // pause fino a due ore: in tutto più di 48 ore, quindi i relay perdono gli avvisi più
        // vecchi e conta come si recupera dal vivo
        t += r.i64(5..=7200);
        let act = r.u8(0..12);
        let m = members[r.usize(0..members.len())];
        let admin = if r.bool() { "da" } else { "pc" };
        net.chaos.as_mut().unwrap().rng = r;
        match act {
            0..=2 => {
                if net.dv(m).online {
                    net.d(m).online = false;
                } else {
                    net.connect(m, t);
                }
            }
            3 => {
                if net.dv("pc").online {
                    net.d("pc").online = false;
                } else {
                    net.connect("pc", t);
                }
            }
            4 if net.dv(admin).online => {
                let u = uid(m);
                if !net.dv(admin).g().excluded(&u) {
                    let outs = net.d(admin).kick(&u, t);
                    net.send(admin, outs, t);
                    changes += 1;
                }
            }
            5 if net.dv(admin).online => {
                let req = net.dv(admin).g().requests.first().map(|r| r.uid.clone());
                if let Some(u) = req {
                    let outs = net.d(admin).accept(&u, t);
                    net.send(admin, outs, t);
                }
            }
            6 => {
                // chi è uscito dal gruppo rientra con l'invito
                if net.dv(m).gs.active().is_none() {
                    net.d(m).join(&link, t);
                    net.connect(m, t);
                }
            }
            7 if net.dv(admin).online => {
                let outs = net.d(admin).repair(t);
                net.send(admin, outs, t);
                changes += 1;
            }
            8 if net.dv("da").online && net.dv("pc").online => {
                let (i, j) = (net.idx("da"), net.idx("pc"));
                let (a, b) = if i < j {
                    let (x, y) = net.devs.split_at_mut(j);
                    (&mut x[i], &mut y[0])
                } else {
                    let (x, y) = net.devs.split_at_mut(i);
                    (&mut y[0], &mut x[j])
                };
                sync_own(a, b);
            }
            _ => {}
        }
        net.tick_all(t);
    }
    // calma: rete pulita, tutti collegati, i due dispositivi dell'amministratore si allineano
    net.chaos = None;
    for d in ["da", "pc", "db", "dc", "dd"] {
        if !net.dv(d).online {
            net.connect(d, t);
        }
    }
    for k in 0..30 {
        t += 30;
        if k % 10 == 0 {
            let (i, j) = (net.idx("da"), net.idx("pc"));
            let (x, y) = net.devs.split_at_mut(j.max(i));
            sync_own(&mut x[i.min(j)], &mut y[0]);
        }
        net.tick_all(t);
    }
    let g = net.dv("da").g().clone();
    assert_eq!(net.dv("pc").g().key, g.key, "seme {seed}: i due dispositivi dell'amministratore hanno chiavi diverse");
    for m in members {
        let u = uid(m);
        let Some(mg) = net.dv(m).gs.active() else { continue };
        // membro = la chiave personale di questo dispositivo è tra quelle accettate (chi rientra
        // con l'invito ha una chiave nuova: va accettato di nuovo, anche se l'utente è riammesso)
        let pk = crate::gate::public_of(&mg.my_sk).unwrap_or_default();
        let accepted = g.member_pks.get(&pk).is_some_and(|x| *x == u) && !g.excluded(&u);
        if accepted {
            assert!(
                mg.key == g.key && mg.epoch == g.epoch,
                "seme {seed}: {m} è membro ma non ha la chiave dell'amministratore (epoca {} contro {})",
                mg.epoch,
                g.epoch
            );
        } else {
            assert!(mg.key != g.key, "seme {seed}: {m} non è membro ma ha la chiave attuale");
        }
    }
    assert!(g.epoch <= 2 + 2 * changes + 4, "seme {seed}: epoca {} con {changes} cambi", g.epoch);
}

#[test]
fn group_sync_survives_chaos() {
    for seed in [1, 2, 3, 180] {
        group_chaos(seed);
    }
    let extra: u64 = std::env::var("PREP_CHAOS_RUNS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    for seed in 100..100 + extra {
        group_chaos(seed);
    }
}
