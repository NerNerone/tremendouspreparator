//! Sincronizzazione affidabile e leggera sui relay: la scheda conservata dei propri dispositivi,
//! «Sincronizza ora» e i pacchetti che, senza collegamento diretto, passano come file.

use super::*;

/// Ogni quanto, al più, si riscrive la scheda dei propri dispositivi quando cambia lo studio.
const OWN_CARD_EVERY: i64 = 300;
/// Anche se non cambia niente, la si rinnova (così non scade mentre l'app resta aperta).
const OWN_CARD_REFRESH: i64 = 6 * 3600;
/// «Sincronizza ora» al più ogni tanto (secondi); l'icona gira per `SYNC_SPIN`.
const SYNC_GAP: i64 = 15;
const SYNC_SPIN: i64 = 3;

impl Ctrl {
    /// Scheda dei propri dispositivi sui relay (48 ore, sostituisce la precedente): subito alla
    /// fine di una sessione o quando cambiano gruppi e profilo, al più ogni 5 minuti mentre si
    /// studia, e comunque ogni 6 ore. `force`: subito («Sincronizza ora», collegamento).
    pub(super) fn own_card_tick(&mut self, now: i64, force: bool) {
        if !self.p2p.as_ref().is_some_and(|p| p.started) {
            return;
        }
        let Some(profile) = p2p::Host::profile(self) else { return };
        let sig = {
            let mut p = profile.clone();
            // lo studio cambia ogni minuto: conta solo quando è finita una sessione
            let sessions = p.study.as_ref().map(|s| s.sessions.len()).unwrap_or(0);
            p.study = None;
            format!("{sessions}|{}", serde_json::to_string(&p).unwrap_or_default())
        };
        let (at, last) = &self.own_card;
        let changed = *last != sig;
        let due = force
            || (changed && now - at >= 5)
            || (now - at >= OWN_CARD_EVERY && self.study_state != prep_core::group::State::Idle)
            || now - at >= OWN_CARD_REFRESH;
        if !due {
            return;
        }
        self.own_card = (now, sig);
        self.with_engine(Sess::Sync, |e, c| e.own_card(c).into_iter().collect());
    }

    /// «Sincronizza ora»: si richiedono ai relay le cose conservate (48 ore), ci si ripresenta a
    /// tutti (rispondono col loro stato e i progressi), si riscrivono le proprie schede e si
    /// ripetono quelle del gruppo.
    pub(super) fn sync_now(&mut self) {
        let now = Self::now_secs();
        if now - self.sync_now_at < SYNC_GAP {
            self.refresh_sync_ui();
            return;
        }
        self.sync_now_at = now;
        for k in [Sess::Sync, Sess::Group] {
            let Some(p) = self.sess_mut(k) else { continue };
            for (i, l) in p.links.iter().enumerate() {
                if p.open[i] {
                    // stessa iscrizione: il relay la sostituisce e rimanda tutto ciò che conserva
                    l.send(&p2p::subscribe("tp", &p.room.tag, now - 30));
                }
            }
            if p.started {
                self.with_engine(k, |e, c| e.start(c, now));
            }
        }
        self.own_card_tick(now, true);
        let in_group = self.group.as_ref().is_some_and(|p| p.started);
        let mut members = 0;
        if in_group {
            self.hist_sent = 0;
            self.group_send();
            self.card_stored.0 = 0;
            self.group_store_card(now);
            self.cards_sent = 0;
            self.group_send_cards_of(true);
            self.snap.0 = 0;
            self.group_snapshot_tick(now);
            let me = self.user_id();
            members = self.groups.active().map(|g| g.members.keys().filter(|u| **u != me).count()).unwrap_or(0);
        }
        let (open, total) = self.relay_counts();
        let msg = if open == 0 {
            "Nessun relay raggiungibile ora: riprovo da solo appena torna la rete".to_string()
        } else if in_group {
            format!("Sincronizzazione in corso… {open}/{total} relay · stato chiesto a {members} membri · schede di 48 ore rilette")
        } else {
            format!("Sincronizzazione in corso… {open}/{total} relay · schede di 48 ore rilette")
        };
        self.toast(msg);
        self.refresh_sync_ui();
    }

    /// Relay aperti e in tutto (della squadra se c'è, altrimenti dei propri dispositivi).
    fn relay_counts(&self) -> (usize, usize) {
        let p = self.group.as_ref().filter(|p| p.started).or(self.p2p.as_ref());
        p.map(|p| (p.open.iter().filter(|o| **o).count(), p.open.len())).unwrap_or((0, 0))
    }

    /// Riga «Sincronizzato 8 s fa» e icona che gira, nell'intestazione della Squadra.
    pub(super) fn refresh_sync_ui(&mut self) {
        let now = Self::now_secs();
        let rx = [self.group.as_ref(), self.p2p.as_ref()].into_iter().flatten().map(|p| p.rx_at).max().unwrap_or(0);
        let live = self.group.is_some() || self.p2p.is_some();
        let text = if !live {
            String::new()
        } else if rx == 0 {
            "In attesa dei relay…".to_string()
        } else {
            format!("Sincronizzato {}", devices::ago(now - rx))
        };
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_relay_sync_ago(ss(text));
        st.set_relay_sync_ok(rx > 0 && now - rx < 120);
        st.set_relay_sync_spin(now - self.sync_now_at < SYNC_SPIN);
        st.set_relay_sync_can(live);
    }

    /// Un dispositivo chiede il pacchetto `exam` ma il collegamento diretto non c'è: si apre
    /// l'esportazione di quell'esame, con chi lo chiede in alto.
    pub(super) fn pack_export_for(&mut self, k: Sess, exam: &str, from: &str) {
        let who = self
            .sess(k)
            .and_then(|p| p.engine.as_ref())
            .and_then(|e| e.peers.get(from))
            .map(|p| if k == Sess::Sync { cap_label(&p.platform) } else { p.name.clone() })
            .unwrap_or_else(|| "Un altro dispositivo".into());
        if self.exams.get(exam).is_none() {
            return;
        }
        if self.exams.active != exam {
            self.open_exam(exam);
        }
        self.export_ask = format!(
            "«{who}» chiede questo pacchetto, ma il collegamento diretto non si apre. Esportalo e mandaglielo come \
             preferisci: dall'altra parte basta aprire il file."
        );
        self.export_sheet_open();
        if self.fsheet.is_none() {
            self.export_ask.clear();
        }
    }

    /// Foglio «Il pacchetto arriva come file» per chi l'ha chiesto.
    pub(super) fn refresh_via_file(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let Some((k, exam, from)) = self.via_file.clone() else {
            st.set_vf_open(false);
            return;
        };
        let peer = self.sess(k).and_then(|p| p.engine.as_ref()).and_then(|e| e.peers.get(&from));
        let name = peer
            .and_then(|p| p.exams.iter().find(|e| e.id == exam))
            .map(|e| e.name.clone())
            .or_else(|| self.exams.get(&exam).map(|e| e.name.clone()))
            .unwrap_or_else(|| exam.clone());
        let who = peer
            .map(|p| if k == Sess::Sync { cap_label(&p.platform) } else { p.name.clone() })
            .unwrap_or_else(|| "l'altro dispositivo".into());
        st.set_vf_body(ss(format!(
            "«{name}» passa solo col collegamento diretto, che con «{who}» non si apre su questa rete. Niente pezzi \
             sui relay: lì si è aperta l'esportazione."
        )));
        st.set_vf_step1(ss(format!(
            "Su «{who}» tocca «Esporta e condividi» e manda il file qui: cavo, Telegram, e-mail, cartella condivisa."
        )));
        st.set_vf_note(ss(format!("«{who}» deve avere l'app aperta perché l'esportazione compaia")));
        st.set_vf_open(true);
    }

    pub(super) fn via_file_action(&mut self, action: i32) {
        let Some((k, _, from)) = self.via_file.take() else { return };
        self.refresh_via_file();
        match action {
            // scegli il file
            1 => self.pick_pack(),
            // riprova il collegamento diretto
            2 => {
                let initiates = self.sess(k).and_then(|p| p.engine.as_ref()).is_some_and(|e| e.initiates(&from));
                self.direct_open(k, &from, initiates);
                if !initiates {
                    // lo apre l'altro: gli si ripresenta, così riparte da lì
                    let now = Self::now_secs();
                    self.with_engine(k, |e, c| e.start(c, now));
                }
                self.toast("Riprovo il collegamento diretto: quando si apre, tocca di nuovo «Scarica»");
            }
            _ => {}
        }
    }
    /// Opzioni › Dispositivi › «Diagnostica dei gruppi»: riassunto in chip e testo da copiare.
    /// Solo nomi, sigle corte e conteggi: niente chiavi, codici o password.
    pub(super) fn group_diag_open(&mut self) {
        let now = Self::now_secs();
        let me = self.user_id();
        let my_dev = self.device_id();
        let mut text = format!("App {}{} · {}\n", crate::app::APP_VERSION, build_info(), Self::device_label());
        let mut chips: Vec<slint::SharedString> = vec![];
        let mut warns: Vec<slint::SharedString> = vec![];
        let sub;
        match self.group.as_ref() {
            Some(p) => {
                let paused = |i: usize| p.pause.get(i).is_some_and(|t| now < *t);
                let ok = (0..p.relays.len()).filter(|&i| p.open.get(i) == Some(&true) && !paused(i)).count();
                chips.push(format!("Relay {ok}/{}", p.relays.len()).into());
                let states: Vec<String> = p
                    .relays
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        let st = if paused(i) {
                            "in pausa"
                        } else if p.open.get(i) == Some(&true) {
                            "ok"
                        } else {
                            "chiuso"
                        };
                        format!("{} {st}", super::devices::relay_host(r))
                    })
                    .collect();
                text.push_str(&format!("Relay: {}\n", states.join(" · ")));
                if p.rx_at > 0 {
                    let s = (now - p.rx_at).max(0);
                    chips.push(format!("ultimo messaggio {} fa", ago_short(s)).into());
                    text.push_str(&format!("Ultimo messaggio dai relay: {} fa\n", ago_short(s)));
                } else {
                    chips.push("nessun messaggio".into());
                }
            }
            None => {
                chips.push("non collegato ai relay del gruppo".into());
                text.push_str("Relay del gruppo: non collegato\n");
            }
        }
        match self.groups.active() {
            Some(g) => {
                sub = format!("{} · aggiornata adesso", g.name);
                text.push_str(&format!("Gruppo «{}»\n", g.name));
                text.push_str(&prep_core::group_diag::report(g, &self.gdiag, &me, &my_dev, now));
                let (n, top) = self.gdiag.dropped(now);
                if n > 0 {
                    let who = top.map(|d| prep_core::group_diag::who(g, &d)).unwrap_or_default();
                    warns.push(format!("{n} scartati, soprattutto da {who}").into());
                }
            }
            None => {
                sub = "Nessun gruppo attivo".to_string();
                text.push_str("Nessun gruppo attivo\n");
            }
        }
        // «Ripara il gruppo»: solo sul dispositivo dell'amministratore di un gruppo su approvazione
        let admin = self.groups.active().is_some_and(|g| !g.admin_sk.is_empty() && g.closed());
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_gd_admin(admin);
        st.set_gd_sub(sub.into());
        st.set_gd_text(text.trim_end().into());
        st.set_gd_chips(std::rc::Rc::new(slint::VecModel::from(chips)).into());
        st.set_gd_warns(std::rc::Rc::new(slint::VecModel::from(warns)).into());
        st.set_gd_open(true);
    }
}

impl Ctrl {
    /// «Ripara il gruppo»: finestra di conferma con chi rientra e chi riceve subito la chiave.
    pub(super) fn group_repair_ask(&mut self) {
        let Some(g) = self.groups.active() else { return };
        let (back, n) = g.repair_preview();
        let names: Vec<String> = back
            .iter()
            .map(|u| {
                g.members
                    .get(u)
                    .map(|m| m.status.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| prep_core::group_diag::short(u))
            })
            .collect();
        let back_txt = match names.len() {
            0 => "Nessuno risulta tolto: si rifà solo la chiave.".to_string(),
            1 => format!("Rientra 1 persona tolta: {} esce dall'elenco dei rimossi.", names[0]),
            k => format!("Rientrano {k} persone tolte: {} escono dall'elenco dei rimossi.", names.join(", ")),
        };
        let keys_txt = format!(
            "{n} {} la chiave nuova: quelli che questo dispositivo conosce tornano a vedersi subito.",
            if n == 1 { "dispositivo riceve" } else { "dispositivi ricevono" }
        );
        let ui = self.ui();
        let st = ui.global::<AppState>();
        st.set_gd_rp_back(back_txt.into());
        st.set_gd_rp_keys(keys_txt.into());
        st.set_gd_rp_open(true);
    }

    /// Conferma di «Ripara il gruppo»: nessuno resta tolto e chiave nuova per tutti i conosciuti.
    pub(super) fn group_repair(&mut self, go: bool) {
        self.ui().global::<AppState>().set_gd_rp_open(false);
        if !go {
            return;
        }
        let now = Self::now_secs();
        let me = self.user_id();
        let Some(g) = self.groups.active_mut() else { return };
        if g.admin_sk.is_empty() || !g.closed() {
            return;
        }
        let keys = g.repair(&me, now);
        let _ = self.groups.save(&self.store.base);
        self.group_send_info();
        self.group_send_info_stored();
        if let Some(k) = keys {
            self.with_engine(Sess::Group, move |e, _| vec![e.group_msg(k, true)]);
        }
        self.toast("Gruppo riparato: chi non ha ancora la chiave la chiede e lo trovi tra le richieste");
        self.refresh_group();
        self.group_diag_open();
    }
}

/// «2 s», «4 min», «3 h».
fn ago_short(s: i64) -> String {
    if s < 60 {
        format!("{s} s")
    } else if s < 3600 {
        format!("{} min", s / 60)
    } else {
        format!("{} h", s / 3600)
    }
}

/// «android» → «Android», «computer» → «Computer».
fn cap_label(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// Per la diagnostica: commit da cui viene la build e la sua data (« · commit abc1234 del …»).
fn build_info() -> String {
    let (commit, date) = (env!("APP_COMMIT"), env!("APP_COMMIT_DATE"));
    match (commit.is_empty(), date.is_empty()) {
        (true, _) => String::new(),
        (false, true) => format!(" · commit {commit}"),
        (false, false) => format!(" · commit {commit} del {date}"),
    }
}
