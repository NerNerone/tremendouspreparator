//! Prove della sincronizzazione dei progressi tra i propri dispositivi con una rete che
//! perde, duplica, ritarda e riordina i messaggi, dispositivi che vanno e vengono e app che si
//! riavviano. Orologio finto e semi fissi: ogni fallimento si ripete con lo stesso seme.
//! `PREP_CHAOS_RUNS=n` prova n semi in più (lento).

use super::*;

/// Archivio in memoria di un dispositivo: sopravvive ai riavvii dell'app.
#[derive(Default)]
struct Store {
    exams: Vec<ExamOffer>,
    files: BTreeMap<(String, String), Vec<u8>>,
    /// un file già presente riscritto con un contenuto diverso (non deve succedere mai)
    overwritten: Vec<String>,
    /// percorsi che questo dispositivo non riesce a salvare (spazio, file rovinato…)
    refuse: BTreeSet<String>,
}

impl Host for Store {
    fn offers(&self) -> Vec<ExamOffer> {
        self.exams.clone()
    }
    fn progress_files(&self, exam: &str) -> Option<Vec<(String, String)>> {
        self.exams.iter().any(|e| e.id == exam).then(|| {
            self.files.iter().filter(|((e, _), _)| e == exam).map(|((_, p), b)| (p.clone(), sha256_hex(b))).collect()
        })
    }
    fn progress_paths(&self, exam: &str) -> Option<Vec<String>> {
        self.exams
            .iter()
            .any(|e| e.id == exam)
            .then(|| self.files.keys().filter(|(e, _)| e == exam).map(|(_, p)| p.clone()).collect())
    }
    fn read_file(&self, exam: &str, path: &str) -> Option<Vec<u8>> {
        self.files.get(&(exam.to_string(), path.to_string())).cloned()
    }
    fn write_file(&mut self, exam: &str, path: &str, bytes: &[u8]) -> bool {
        if self.refuse.contains(path) {
            return false;
        }
        let k = (exam.to_string(), path.to_string());
        if self.files.get(&k).is_some_and(|b| b != bytes) {
            self.overwritten.push(path.to_string());
        }
        self.files.insert(k, bytes.to_vec());
        true
    }
    fn pack(&mut self, _exam: &str) -> Result<Vec<u8>, String> {
        Err("no".into())
    }
    fn import_pack(&mut self, _bytes: &[u8]) -> Result<String, String> {
        Err("no".into())
    }
}

fn offer(id: &str) -> ExamOffer {
    ExamOffer { id: id.into(), name: id.into(), version: "1".into(), shareable: true }
}

struct Dev {
    id: String,
    eng: Engine,
    store: Store,
    online: bool,
}

/// Disturbi della rete (probabilità per messaggio e ritardo massimo in secondi).
#[derive(Clone, Copy)]
struct Chaos {
    loss: f64,
    dup: f64,
    delay: i64,
}

const CALM: Chaos = Chaos { loss: 0.0, dup: 0.0, delay: 1 };

struct Mesh {
    devs: Vec<Dev>,
    room: Room,
    rng: fastrand::Rng,
    now: i64,
    /// (quando arriva, da chi, busta cifrata)
    queue: Vec<(i64, usize, String)>,
    chaos: Chaos,
    next_id: u64,
    /// messaggi recapitati per tipo (per accorgersi di tempeste)
    sent: BTreeMap<&'static str, u64>,
}

fn kind(o: &Out) -> &'static str {
    match o.msg {
        Msg::Hello { .. } => "hello",
        Msg::Inv { .. } => "inv",
        Msg::Get { .. } => "get",
        Msg::File { .. } => "file",
        _ => "altro",
    }
}

impl Mesh {
    fn new(n: usize, seed: u64) -> Mesh {
        let devs = (0..n)
            .map(|i| {
                let id = format!("D{i}");
                Dev {
                    eng: Engine::new(&id, &id, "test"),
                    store: Store { exams: vec![offer("anat")], ..Default::default() },
                    id,
                    online: true,
                }
            })
            .collect();
        Mesh {
            devs,
            room: Room::derive("utente", "parola"),
            rng: fastrand::Rng::with_seed(seed),
            now: 1_000_000,
            queue: vec![],
            chaos: CALM,
            next_id: 0,
            sent: BTreeMap::new(),
        }
    }

    fn post(&mut self, from: usize, outs: Vec<Out>) {
        for o in outs {
            *self.sent.entry(kind(&o)).or_default() += 1;
            let wire = self.devs[from].eng.wire_at(&o, self.now);
            let sealed = self.room.seal(&wire);
            if self.rng.f64() < self.chaos.loss {
                continue;
            }
            let copies = if self.rng.f64() < self.chaos.dup { 2 } else { 1 };
            for _ in 0..copies {
                let at = self.now + self.rng.i64(0..=self.chaos.delay.max(0));
                self.queue.push((at, from, sealed.clone()));
            }
        }
    }

    /// Avanza di `secs` secondi: recapita i messaggi arrivati (in ordine sparso tra quelli dello
    /// stesso secondo) e fa scorrere il tempo dei dispositivi accesi.
    fn run(&mut self, secs: i64) {
        let end = self.now + secs;
        while self.now < end {
            self.now += 1;
            let now = self.now;
            let mut due: Vec<(i64, usize, String)> = vec![];
            self.queue.retain(|m| {
                if m.0 <= now {
                    due.push(m.clone());
                    false
                } else {
                    true
                }
            });
            self.rng.shuffle(&mut due);
            for (_, from, sealed) in due {
                let Some(plain) = self.room.open(&sealed) else { continue };
                for to in 0..self.devs.len() {
                    if to == from || !self.devs[to].online {
                        continue;
                    }
                    self.next_id += 1;
                    let id = format!("ev{}", self.next_id);
                    let d = &mut self.devs[to];
                    let outs = d.eng.receive(&mut d.store, &id, &plain, now);
                    self.post(to, outs);
                }
            }
            if now % 5 == 0 {
                for i in 0..self.devs.len() {
                    if self.devs[i].online {
                        let d = &mut self.devs[i];
                        let outs = d.eng.tick(&mut d.store, now);
                        self.post(i, outs);
                    }
                }
            }
        }
    }

    fn start(&mut self, i: usize) {
        let now = self.now;
        let d = &mut self.devs[i];
        d.online = true;
        let outs = d.eng.start(&d.store, now);
        self.post(i, outs);
    }

    /// Un nuovo file di progressi su `i` (fine di un quiz), annunciato agli altri.
    fn study(&mut self, i: usize, name: &str, bytes: Vec<u8>) {
        let d = &mut self.devs[i];
        d.store.files.insert(("anat".into(), format!("progress/sessions/{name}.json")), bytes);
        let outs = d.eng.announce(&d.store);
        self.post(i, outs);
    }

    fn paths(&self, i: usize) -> BTreeSet<String> {
        self.devs[i].store.files.keys().filter(|(e, _)| e == "anat").map(|(_, p)| p.clone()).collect()
    }

    /// Tutti hanno tutti i file, tranne quelli che non riescono a salvare.
    fn converged(&self) -> bool {
        let all: BTreeSet<String> = (0..self.devs.len()).flat_map(|i| self.paths(i)).collect();
        (0..self.devs.len()).all(|i| {
            let mine = self.paths(i);
            all.iter().all(|p| mine.contains(p) || self.devs[i].store.refuse.contains(p))
        })
    }
}

fn file(tag: &str) -> Vec<u8> {
    format!("{{\"s\":\"{tag}\"}}").into_bytes()
}

/// Bug: due dispositivi restano collegati, l'annuncio di un file nuovo si perde e il file non
/// arriva più finché uno dei due non si ricollega.
#[test]
fn lost_announcement_is_recovered_while_connected() {
    let mut m = Mesh::new(2, 1);
    m.start(0);
    m.start(1);
    m.run(30);
    assert!(m.devs[0].eng.peers.contains_key("D1") && m.devs[1].eng.peers.contains_key("D0"));
    m.chaos = Chaos { loss: 1.0, ..CALM };
    m.study(0, "nuovo", file("nuovo"));
    m.chaos = CALM;
    m.run(600);
    assert!(m.paths(1).contains("progress/sessions/nuovo.json"), "il file perso non è mai arrivato");
}

/// Prova sotto disturbi con un seme: fase agitata (perdite, doppioni, ritardi, dispositivi
/// spenti oltre il tempo di presenza, riavvii, studio in corso), poi calma. Alla fine tutti
/// hanno gli stessi file, nessun file già presente è cambiato, e a regime passano quasi solo
/// presentazioni (un file troppo grande per passare non provoca una tempesta di elenchi).
fn chaos_run(seed: u64) {
    let n = 3;
    let mut m = Mesh::new(n, seed);
    for i in 0..n {
        m.start(i);
    }
    m.run(30);
    // un file che un dispositivo non riesce a salvare: le differenze restano per sempre
    let bad = "progress/sessions/rifiutato.json".to_string();
    m.devs[0].store.files.insert(("anat".into(), bad.clone()), file("rifiutato"));
    m.devs[1].store.refuse.insert(bad);
    m.chaos = Chaos { loss: 0.3, dup: 0.1, delay: 8 };
    let mut k = 0;
    for _round in 0..60 {
        let i = m.rng.usize(0..n);
        match m.rng.u8(0..10) {
            0..=4 => {
                if m.devs[i].online {
                    k += 1;
                    m.study(i, &format!("{}-{k}", m.devs[i].id), file(&format!("{seed}-{k}")));
                }
            }
            5..=6 => m.devs[i].online = !m.devs[i].online,
            7 => {
                // l'app si riavvia: motore nuovo, archivio uguale
                let id = m.devs[i].id.clone();
                m.devs[i].eng = Engine::new(&id, &id, "test");
                m.start(i);
            }
            _ => {}
        }
        let secs = m.rng.i64(5..=120);
        m.run(secs);
    }
    // calma: tutti accesi e rete pulita
    m.chaos = CALM;
    for i in 0..n {
        if !m.devs[i].online {
            m.devs[i].online = true;
        }
    }
    let mut waited = 0;
    while !m.converged() && waited < 3600 {
        m.run(60);
        waited += 60;
    }
    assert!(m.converged(), "seme {seed}: i dispositivi non hanno gli stessi file dopo un'ora di calma");
    for d in &m.devs {
        assert!(d.store.overwritten.is_empty(), "seme {seed}: file riscritti su {}: {:?}", d.id, d.store.overwritten);
    }
    // a regime: in mezz'ora passano quasi solo presentazioni. Il file rifiutato fa ripetere
    // l'elenco tra chi ce l'ha e chi lo rifiuta (2 coppie, nei due sensi) a intervalli doppi:
    // pochi elenchi, richieste e file; senza attese crescenti sarebbero centinaia
    m.run(600);
    m.sent.clear();
    m.run(1800);
    let busy: u64 = m.sent.iter().filter(|(k, _)| **k != "hello").map(|(_, v)| v).sum();
    assert!(busy <= 24, "seme {seed}: tempesta di messaggi a regime: {:?}", m.sent);
}

#[test]
fn progress_sync_survives_chaos() {
    for seed in [1, 2, 3] {
        chaos_run(seed);
    }
    let extra: u64 = std::env::var("PREP_CHAOS_RUNS").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    for seed in 100..100 + extra {
        chaos_run(seed);
    }
}

/// Nella stanza del gruppo (niente scambio di progressi) la presentazione non dice niente dei
/// propri file; tra i propri dispositivi porta il riepilogo.
#[test]
fn digest_only_between_own_devices() {
    let mut store = Store { exams: vec![offer("anat")], ..Default::default() };
    store.files.insert(("anat".into(), "progress/sessions/a.json".into()), file("a"));
    let mut group = Engine::new("G", "G", "test");
    group.progress = false;
    let mut own = Engine::new("O", "O", "test");
    let digest_of = |outs: Vec<Out>| match &outs[0].msg {
        Msg::Hello { digest, .. } => digest.clone(),
        _ => panic!("presentazione"),
    };
    assert!(digest_of(group.start(&store, 100)).is_empty());
    let d = digest_of(own.start(&store, 100));
    assert_eq!(d.get("anat"), Some(&progress_digest(&["progress/sessions/a.json".to_string()])));
    // ordine e doppioni non contano; i percorsi che non passano nemmeno
    let a = progress_digest(&["progress/sessions/b.json".into(), "progress/sessions/a.json".into()]);
    let b = progress_digest(&[
        "progress/sessions/a.json".into(),
        "progress/sessions/b.json".into(),
        "progress/sessions/a.json".into(),
        "../segreto".into(),
    ]);
    assert_eq!(a, b);
    assert_ne!(a, progress_digest(&["progress/sessions/a.json".into()]));
}
