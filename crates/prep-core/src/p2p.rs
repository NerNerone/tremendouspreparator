//! Sincronizzazione tra dispositivi senza server proprio.
//!
//! I dispositivi con lo stesso **nome utente e password** formano una «stanza»: dalla coppia
//! si ricava (PBKDF2) una chiave segreta, da cui vengono il tag pubblico della stanza e la
//! chiave di cifratura (XChaCha20-Poly1305). I messaggi viaggiano come eventi Nostr
//! *effimeri* (kind 20000–29999: i relay li inoltrano agli iscritti senza salvarli), quindi
//! funzionano sia dall'app nativa sia dal browser, sulla porta 443, e i relay vedono solo
//! dati cifrati.
//!
//! Il protocollo è a messaggi e senza I/O ([`Engine`]): l'app gli passa i messaggi ricevuti
//! e spedisce quelli che produce. Cosa si scambia:
//! - **progressi**: ogni esame installato su entrambi i dispositivi confronta l'elenco dei
//!   file `progress/**` (sessioni, feedback: file che non cambiano più) e ognuno chiede
//!   all'altro quelli che gli mancano;
//! - **pacchetti**: un dispositivo può scaricare dall'altro un esame installato (il
//!   pacchetto contenuti ricostruito dall'archivio), a pezzi, con controllo SHA-256.

use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Tipo degli eventi Nostr usati (intervallo effimero: non vengono salvati dai relay).
pub const KIND: u32 = 23847;
/// Tipo degli eventi che i relay conservano (avvisi del gruppo, cifrati, che scadono dopo
/// [`STORED_TTL`] secondi): così arrivano anche a chi apre l'app più tardi.
pub const KIND_STORED: u32 = 1847;
/// Quanto restano sui relay gli eventi conservati (NIP-40): 48 ore.
pub const STORED_TTL: i64 = 48 * 3600;
/// Tipo «sostituibile» (NIP-33) per le schede: di ciascun dispositivo nel gruppo, di ciascun
/// proprio dispositivo, e quella con tutto il gruppo lasciata dall'ultimo membro collegato. I
/// relay ne tengono solo l'ultima per firma e posto (`d`), con la scadenza di [`STORED_TTL`].
pub const KIND_CARD: u32 = 31847;
/// Carico massimo (compresso) della scheda dei propri dispositivi.
const MAX_OWN_CARD: usize = 96 * 1024;
/// Dimensione dei pezzi di file e pacchetti (il contenuto dell'evento resta sotto ~45 kB).
pub const CHUNK: usize = 32 * 1024;
/// Pezzi di pacchetto chiesti alla volta.
const WINDOW: u32 = 8;
const HELLO_EVERY: i64 = 20;
/// Riepilogo diverso da quello di un altro proprio dispositivo: primo nuovo invio dell'elenco
/// dopo questo tempo, poi a intervalli doppi fino a [`DIGEST_RETRY_MAX`] finché le differenze
/// restano le stesse (un file che non può passare non fa ripetere l'elenco ogni 20 s).
const DIGEST_RETRY_MIN: i64 = 40;
const DIGEST_RETRY_MAX: i64 = 1800;
/// Coppie (dispositivo, esame) ricordate per i nuovi invii.
const MAX_DIGEST_RETRY: usize = 256;
const PEER_TTL: i64 = 75;
const MAX_FILE: usize = 4 << 20;
const MAX_PACK: u64 = 300 << 20;
const MAX_PARTIAL_FILES: usize = 64;
const MAX_EPHEMERAL_AGE: i64 = 1800;
const MAX_FUTURE_SKEW: i64 = 900;
const REPLAY_WINDOW_SECS: i64 = 120;
const MAX_PEER_SEQS: usize = 2048;
const MAX_TRACKED_PEERS: usize = 512;
/// Relay pubblici predefiniti (modificabili nelle impostazioni).
pub const DEFAULT_RELAYS: &[&str] = &["wss://relay.damus.io", "wss://nos.lol", "wss://relay.primal.net"];

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn decode_hex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0u8; N];
    getrandom::getrandom(&mut b).expect("generatore casuale");
    b
}

/// Identificativo casuale (16 cifre esadecimali), per esempio del dispositivo.
pub fn random_id() -> String {
    hex(&random::<8>())
}

const CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Codice di condivisione usa e getta, facile da dettare: «K7QM-4TZP-9WXR» (60 bit).
pub fn share_code() -> String {
    let b: [u8; 12] = random();
    let c: String = b.iter().map(|x| CODE_ALPHABET[(*x as usize) % 32] as char).collect();
    format!("{}-{}-{}", &c[..4], &c[4..8], &c[8..])
}

/// Codice scritto dall'utente → forma usata per la stanza (maiuscole, senza trattini né spazi).
pub fn normalize_code(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_uppercase()).collect()
}

/// Stanza di una condivisione tra persone diverse.
pub fn share_room(code: &str) -> Room {
    Room::derive_code("condivisione", &normalize_code(code))
}

pub fn sha256_hex(b: &[u8]) -> String {
    hex(&Sha256::digest(b))
}

/// Riempie `buf` con byte casuali crittograficamente sicuri del sistema operativo.
pub fn random_bytes(buf: &mut [u8]) -> bool {
    getrandom::getrandom(buf).is_ok()
}

// ---------- stanza: chiave, tag pubblico, cifratura ----------

#[derive(Clone)]
pub struct Room {
    /// tag pubblico con cui i dispositivi si trovano sui relay
    pub tag: String,
    key: [u8; 32],
}

impl Room {
    /// Ricava il seme segreto (32 byte) da nome utente (senza distinzione di maiuscole) e password.
    pub fn derive_seed(username: &str, password: &str) -> [u8; 32] {
        Self::seed_with(username, password, 600_000)
    }

    fn seed_with(username: &str, password: &str, rounds: u32) -> [u8; 32] {
        let user = username.trim().to_lowercase();
        let salt = format!("tremendous-preparator/v1/{user}");
        let mut seed = [0u8; 32];
        pbkdf2::pbkdf2_hmac::<Sha256>(password.as_bytes(), salt.as_bytes(), rounds, &mut seed);
        seed
    }

    /// Stanza di un codice casuale (gruppo, condivisione): il codice ha già abbastanza
    /// entropia, quindi resta la derivazione di sempre (60 000 giri) e le versioni precedenti
    /// dell'app continuano a trovarsi nella stessa stanza.
    pub fn derive_code(label: &str, code: &str) -> Room {
        Self::from_seed(Self::seed_with(label, code, 60_000))
    }

    /// Costruisce la stanza dal seme segreto già derivato.
    pub fn from_seed(seed: [u8; 32]) -> Room {
        let tag = hex(&Sha256::digest([b"room:".as_slice(), &seed].concat()))[..32].to_string();
        let key: [u8; 32] = Sha256::digest([b"key:".as_slice(), &seed].concat()).into();
        Room { tag, key }
    }

    /// Stessa coppia nome utente (senza distinzione di maiuscole) e password → stessa stanza.
    pub fn derive(username: &str, password: &str) -> Room {
        Self::from_seed(Self::derive_seed(username, password))
    }

    /// Identificativo utente per i gruppi derivato dal seme già rafforzato da PBKDF2.
    pub fn user_id_from_seed(seed: &[u8; 32]) -> String {
        let h = hex(&Sha256::digest([b"uid:".as_slice(), seed.as_slice()].concat()));
        format!("u{}", &h[..15])
    }

    pub fn encode_seed(seed: &[u8; 32]) -> String {
        hex(seed)
    }

    pub fn decode_seed(s: &str) -> Option<[u8; 32]> {
        decode_hex(s.trim())
    }

    /// Cifra: base64(nonce di 24 byte ‖ testo cifrato).
    /// Chiave di firma fissa per le schede conservate di questo dispositivo in questa stanza:
    /// ricavata da un segreto del dispositivo (`device_secret`, mai spedito) e dalla chiave
    /// della stanza, così ogni nuova scheda sostituisce la precedente anche dopo un riavvio e
    /// nessun altro può sostituirla.
    pub fn card_signer(&self, device_secret: &[u8]) -> Signer {
        let mut h = Sha256::new();
        h.update(b"tp-card-v1");
        h.update(self.key);
        h.update(device_secret);
        Signer::from_seed(h.finalize().into())
    }

    pub fn seal(&self, plain: &[u8]) -> String {
        let nonce: [u8; 24] = random();
        let ct =
            XChaCha20Poly1305::new((&self.key).into()).encrypt(XNonce::from_slice(&nonce), plain).expect("cifratura");
        base64::engine::general_purpose::STANDARD.encode([nonce.as_slice(), &ct].concat())
    }

    /// Decifra; `None` se il messaggio non è di questa stanza o è stato alterato.
    pub fn open(&self, sealed: &str) -> Option<Vec<u8>> {
        let raw = base64::engine::general_purpose::STANDARD.decode(sealed.trim()).ok()?;
        if raw.len() < 24 + 16 {
            return None;
        }
        let (nonce, ct) = raw.split_at(24);
        XChaCha20Poly1305::new((&self.key).into()).decrypt(XNonce::from_slice(nonce), ct).ok()
    }
}

// ---------- eventi Nostr ----------

/// Chiave di firma usa e getta: serve solo perché i relay accettino gli eventi.
pub struct Signer {
    sk: k256::schnorr::SigningKey,
    pubkey: String,
}

impl Default for Signer {
    fn default() -> Self {
        Self::new()
    }
}

impl Signer {
    pub fn new() -> Signer {
        loop {
            let b: [u8; 32] = random();
            if let Ok(sk) = k256::schnorr::SigningKey::from_bytes(&k256::FieldBytes::from(b)) {
                let pubkey = hex(&sk.verifying_key().to_bytes());
                return Signer { sk, pubkey };
            }
        }
    }

    /// Chiave ricavata da un seme (sempre la stessa per lo stesso seme).
    pub fn from_seed(seed: [u8; 32]) -> Signer {
        let mut b = seed;
        loop {
            if let Ok(sk) = k256::schnorr::SigningKey::from_bytes(&k256::FieldBytes::from(b)) {
                let pubkey = hex(&sk.verifying_key().to_bytes());
                return Signer { sk, pubkey };
            }
            b = Sha256::digest(b).into();
        }
    }

    pub fn pubkey(&self) -> &str {
        &self.pubkey
    }

    /// Frame `["EVENT", {...}]` da mandare ai relay.
    pub fn event(&self, tag: &str, content: &str, created_at: i64) -> String {
        self.event_kind(KIND, tag, content, created_at)
    }

    /// Come [`Signer::event`], con il tipo dato; quelli conservati ([`KIND_STORED`]) portano la
    /// scadenza (NIP-40), dopo la quale i relay li cancellano.
    pub fn event_kind(&self, kind: u32, tag: &str, content: &str, created_at: i64) -> String {
        self.event_slot(kind, tag, "", content, created_at)
    }

    /// Come [`Signer::event_kind`]; per le schede ([`KIND_CARD`]) `slot` distingue più schede
    /// della stessa firma (vuoto = la propria).
    pub fn event_slot(&self, kind: u32, tag: &str, slot: &str, content: &str, created_at: i64) -> String {
        let exp = (created_at + STORED_TTL).to_string();
        let tags = if kind == KIND_STORED {
            serde_json::json!([["t", tag], ["expiration", exp]])
        } else if kind == KIND_CARD {
            let d = if slot.is_empty() { tag.to_string() } else { format!("{tag}:{slot}") };
            serde_json::json!([["t", tag], ["d", d], ["expiration", exp]])
        } else {
            serde_json::json!([["t", tag]])
        };
        let ser =
            serde_json::to_string(&serde_json::json!([0, self.pubkey, created_at, kind, tags, content])).expect("json");
        let id: [u8; 32] = Sha256::digest(ser.as_bytes()).into();
        let sig = self.sk.sign_raw(&id, &random::<32>()).expect("firma");
        serde_json::to_string(&serde_json::json!(["EVENT", {
            "id": hex(&id), "pubkey": self.pubkey, "created_at": created_at, "kind": kind,
            "tags": tags, "content": content, "sig": hex(&sig.to_bytes()),
        }]))
        .expect("json")
    }
}

/// Frame di iscrizione agli eventi della stanza a partire da `since` (e a quelli conservati
/// delle ultime 48 ore, [`STORED_TTL`]).
pub fn subscribe(sub_id: &str, tag: &str, since: i64) -> String {
    serde_json::to_string(&serde_json::json!(["REQ", sub_id,
        {"kinds": [KIND], "#t": [tag], "since": since.max(0)},
        {"kinds": [KIND_STORED, KIND_CARD], "#t": [tag], "since": since.saturating_sub(STORED_TTL).max(0)}]))
    .expect("json")
}

/// Vero se il frame del relay è `["EOSE", ...]` (fine degli eventi in cache della `REQ`).
pub fn is_eose(frame: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(frame)
        .ok()
        .and_then(|v| v.as_array()?.first()?.as_str().map(|s| s == "EOSE"))
        .unwrap_or(false)
}

fn our_kind(k: u64) -> bool {
    k == KIND as u64 || k == KIND_STORED as u64 || k == KIND_CARD as u64
}

fn verify_nostr_event(ev: &serde_json::Value) -> Option<(String, String)> {
    use k256::schnorr::signature::hazmat::PrehashVerifier;
    let kind = ev.get("kind")?.as_u64()?;
    if !our_kind(kind) {
        return None;
    }
    let id_hex = ev.get("id")?.as_str()?;
    let pk_hex = ev.get("pubkey")?.as_str()?;
    let sig_hex = ev.get("sig")?.as_str()?;
    let created_at = ev.get("created_at")?.as_i64()?;
    let tags = ev.get("tags")?;
    let content = ev.get("content")?.as_str()?;
    let id_bytes: [u8; 32] = decode_hex(id_hex)?;
    let pk_bytes: [u8; 32] = decode_hex(pk_hex)?;
    let sig_bytes: [u8; 64] = decode_hex(sig_hex)?;
    let ser = serde_json::to_string(&serde_json::json!([0, pk_hex, created_at, kind, tags, content])).ok()?;
    let expect_id: [u8; 32] = Sha256::digest(ser.as_bytes()).into();
    if expect_id != id_bytes {
        return None;
    }
    let vk = k256::schnorr::VerifyingKey::from_bytes(&k256::FieldBytes::from(pk_bytes)).ok()?;
    let sig = k256::schnorr::Signature::try_from(sig_bytes.as_slice()).ok()?;
    vk.verify_prehash(&id_bytes, &sig).ok()?;
    Some((id_hex.to_string(), content.to_string()))
}

/// Evento ricevuto da un relay e verificato (NIP-01 + firma BIP-340). Gli altri frame → `None`.
pub fn parse_relay(frame: &str) -> Option<(String, String)> {
    let v: serde_json::Value = serde_json::from_str(frame).ok()?;
    let a = v.as_array()?;
    if a.first()?.as_str()? != "EVENT" {
        return None;
    }
    verify_nostr_event(a.get(2)?)
}

/// Evento spedito da un dispositivo (`["EVENT", {...}]`, com'è mandato ai relay), arrivato per
/// un'altra strada (Bluetooth) e verificato: (id, tag della stanza, contenuto).
pub fn parse_client_event(frame: &str) -> Option<(String, String, String)> {
    let v: serde_json::Value = serde_json::from_str(frame).ok()?;
    let a = v.as_array()?;
    if a.first()?.as_str()? != "EVENT" || a.len() != 2 {
        return None;
    }
    let ev = &a[1];
    let (id, content) = verify_nostr_event(ev)?;
    let tag = ev.get("tags")?.as_array()?.iter().find_map(|t| {
        let t = t.as_array()?;
        (t.first()?.as_str()? == "t").then(|| t.get(1)?.as_str().map(str::to_string))?
    })?;
    Some((id, tag, content))
}

/// Messaggi del relay da mostrare (es. rifiuto per limiti): `["OK", id, false, motivo]`, `NOTICE`.
pub fn relay_notice(frame: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(frame).ok()?;
    let a = v.as_array()?;
    match a.first()?.as_str()? {
        "NOTICE" => Some(a.get(1)?.as_str()?.to_string()),
        "OK" if a.get(2)?.as_bool() == Some(false) => Some(a.get(3)?.as_str().unwrap_or("rifiutato").to_string()),
        "CLOSED" => Some(a.get(2)?.as_str().unwrap_or("iscrizione chiusa").to_string()),
        _ => None,
    }
}

// ---------- messaggi ----------

/// Esame che un dispositivo ha installato.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct ExamOffer {
    pub id: String,
    pub name: String,
    /// versione dei contenuti (per capire se l'altro è più aggiornato)
    #[serde(default)]
    pub version: String,
    /// il dispositivo può mandare il pacchetto di questo esame
    #[serde(default)]
    pub shareable: bool,
}

/// L'armadietto: mezzo e abiti del pilota, uguali su tutti i propri dispositivi.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct Locker {
    /// quando è stato cambiato: tra i propri dispositivi vale il più recente (primo campo: a parità
    /// di istante decide il contenuto, così tutti arrivano allo stesso)
    pub at: i64,
    #[serde(default)]
    pub skin: String,
    #[serde(default)]
    pub abiti: String,
}

impl Locker {
    /// Quello arrivato da un altro proprio dispositivo prende il posto di `mine`.
    pub fn replaces(&self, mine: &Locker) -> bool {
        self.skin.len() <= 32 && self.abiti.len() <= 256 && self > mine
    }
}

/// Profilo che i propri dispositivi tengono uguale: la foto (hash, vuoto = nessuna) e quando
/// è stata cambiata; vince la più recente.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct Profile {
    pub photo: String,
    pub at: i64,
    /// identificativo dell'utente nei gruppi: i propri dispositivi si allineano allo stesso
    /// (vedi [`crate::group::pick_user_id`]), così nessuno compare due volte
    #[serde(default)]
    pub uid: String,
    /// identificativi lasciati da questo utente: un dispositivo che ha ancora uno di questi
    /// passa a `uid` (per esempio dopo «Usa il mio id della versione precedente»)
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prev: Vec<String>,
    /// da quando il dispositivo usa `uid` (0 = da sempre / versioni precedenti)
    #[serde(default)]
    pub uid_since: i64,
    /// gruppi di studio, uguali su tutti i propri dispositivi (vedi
    /// [`crate::group::Groups::merge_own`])
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub groups: Vec<crate::group::GroupRef>,
    /// gruppi lasciati (codice → quando)
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub left: std::collections::BTreeMap<String, i64>,
    /// lo studio fatto su questo dispositivo: i propri dispositivi sommano i tempi
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub study: Option<crate::group::DevLog>,
    /// nome del dispositivo (per riconoscerlo quando arriva solo la sua scheda conservata)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub device: String,
    /// mezzo e abiti (assente nelle versioni precedenti)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub locker: Option<Locker>,
    /// esami, appelli e ore libere (vedi [`crate::agenda`]). Assente vuol dire «non lo so»
    /// (versione precedente), non «vuota»
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agenda: Option<crate::agenda::Agenda>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(tag = "t", rename_all = "snake_case")]
#[allow(clippy::large_enum_variant)] // messaggi di passaggio, uno alla volta
pub enum Msg {
    /// presentazione; `reply` = risposta a un'altra presentazione (non va ricambiata)
    Hello {
        name: String,
        platform: String,
        exams: Vec<ExamOffer>,
        reply: bool,
        /// profilo condiviso tra i propri dispositivi (solo nella stanza di sincronizzazione)
        #[serde(default, skip_serializing_if = "Option::is_none")]
        profile: Option<Profile>,
        /// ripresentazione dopo un cambio degli esami installati: si risponde con gli elenchi
        /// dei progressi, senza trattarla come un nuovo arrivo (il collegamento resta com'è)
        #[serde(default, skip_serializing_if = "is_false")]
        again: bool,
        /// riepilogo dei progressi (solo tra i propri dispositivi): per esame un'impronta dei
        /// percorsi dei file posseduti. Se è diversa dalla propria si rimanda l'elenco: così un
        /// annuncio o un file perso si recupera anche restando collegati
        #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
        digest: BTreeMap<String, String>,
    },
    /// file di progressi posseduti per un esame: (percorso, sha256)
    Inv {
        exam: String,
        files: Vec<(String, String)>,
    },
    Get {
        exam: String,
        paths: Vec<String>,
    },
    /// pezzo `i` di `n` di un file di progressi (il contenuto è nel carico)
    File {
        exam: String,
        path: String,
        i: u32,
        n: u32,
    },
    PackGet {
        exam: String,
        from: u32,
        count: u32,
    },
    PackPart {
        exam: String,
        sha: String,
        size: u64,
        i: u32,
        n: u32,
    },
    PackErr {
        exam: String,
        error: String,
    },
    /// scheda conservata sui relay da un proprio dispositivo: il profilo (studio, gruppi, foto)
    /// compresso nel carico. Arriva anche a chi si collega quando quello è spento
    OwnCard,
    /// «mandamelo come file»: senza collegamento diretto il pacchetto non passa dai relay, chi
    /// lo ha apre l'esportazione
    PackFile {
        exam: String,
    },
    /// appuntamento per il collegamento diretto (WebRTC): `kind` = "offer" | "answer"
    Rtc {
        kind: String,
        sdp: String,
    },
    /// studio di gruppo: stato di chi manda (tempo di studio, in pista o ai box)
    Group(crate::group::Status),
    /// studio di gruppo: impostazioni dell'amministratore, richieste di foto, avvisi
    GroupMsg(crate::group::GroupMsg),
    /// studio di gruppo: una foto (JPEG nel carico), a chi l'ha chiesta
    GroupPhoto {
        hash: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Envelope {
    v: u8,
    from: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    to: Option<String>,
    #[serde(default)]
    ts: i64,
    #[serde(default)]
    seq: u64,
    #[serde(default)]
    stored: bool,
    msg: Msg,
}

/// Messaggio da spedire: `to` = None per tutti i dispositivi della stanza.
#[derive(Debug, Clone)]
pub struct Out {
    pub to: Option<String>,
    pub msg: Msg,
    pub payload: Vec<u8>,
    /// da far conservare ai relay (per chi non è collegato ora)
    pub stored: bool,
    /// schede conservate: il posto (vedi [`Signer::event_slot`]); vuoto = la propria
    pub slot: String,
}

impl Out {
    fn new(to: Option<&str>, msg: Msg) -> Out {
        Out { to: to.map(str::to_string), msg, payload: vec![], stored: false, slot: String::new() }
    }
}

fn is_false(b: &bool) -> bool {
    !*b
}

/// Errore con cui chi ha il pacchetto dice «serve il file» (niente collegamento diretto).
pub const NEEDS_FILE: &str = "serve il collegamento diretto: il pacchetto arriva come file";

/// Messaggio (in chiaro, come spedito) che non deve passare dai relay: i pezzi di pacchetto.
pub fn is_bulk(wire: &[u8]) -> bool {
    decode(wire).is_some_and(|(e, _)| matches!(e.msg, Msg::PackPart { .. }))
}

fn deflate(b: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    let _ = e.write_all(b);
    e.finish().unwrap_or_default()
}

fn inflate(b: &[u8]) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    flate2::read::DeflateDecoder::new(b).take(4 << 20).read_to_end(&mut out).ok()?;
    Some(out)
}

/// Testo in chiaro di un messaggio: lunghezza dell'intestazione (4 byte) ‖ intestazione JSON ‖ carico.
fn encode(env: &Envelope, payload: &[u8]) -> Vec<u8> {
    let head = serde_json::to_vec(env).expect("json");
    let mut out = (head.len() as u32).to_be_bytes().to_vec();
    out.extend_from_slice(&head);
    out.extend_from_slice(payload);
    out
}

fn decode(b: &[u8]) -> Option<(Envelope, Vec<u8>)> {
    let n = u32::from_be_bytes(b.get(..4)?.try_into().ok()?) as usize;
    let end = 4usize.checked_add(n)?;
    let head = b.get(4..end)?;
    Some((serde_json::from_slice(head).ok()?, b[end..].to_vec()))
}

/// I file che si possono scambiare: solo progressi JSON, percorsi relativi puliti.
pub fn shareable_path(p: &str) -> bool {
    p.starts_with("progress/")
        && p.ends_with(".json")
        && !p.split('/').any(|s| s.is_empty() || s == ".." || s == ".")
        && !p.contains('\\')
}

// ---------- motore ----------

/// Accesso dell'[`Engine`] ai dati dell'app.
pub trait Host {
    /// esami installati da annunciare
    fn offers(&self) -> Vec<ExamOffer>;
    /// file di progressi (percorso, sha256) di un esame; `None` se non è installato
    fn progress_files(&self, exam: &str) -> Option<Vec<(String, String)>>;
    /// solo i percorsi dei file di progressi (per il riepilogo, a ogni presentazione: senza
    /// leggere i file); di base da [`Host::progress_files`]
    fn progress_paths(&self, exam: &str) -> Option<Vec<String>> {
        self.progress_files(exam).map(|v| v.into_iter().map(|(p, _)| p).collect())
    }
    fn read_file(&self, exam: &str, path: &str) -> Option<Vec<u8>>;
    /// salva un file di progressi ricevuto; `false` se rifiutato
    fn write_file(&mut self, exam: &str, path: &str, bytes: &[u8]) -> bool;
    /// pacchetto contenuti dell'esame (gzip)
    fn pack(&mut self, exam: &str) -> Result<Vec<u8>, String>;
    /// importa un pacchetto ricevuto; restituisce il nome dell'esame
    fn import_pack(&mut self, bytes: &[u8]) -> Result<String, String>;
    /// importa un pacchetto richiesto per uno specifico `expected_exam` (previene sovrascrittura
    /// di un esame diverso tramite `syllabus.json` forgiato)
    fn import_pack_for(&mut self, _expected_exam: &str, bytes: &[u8]) -> Result<String, String> {
        self.import_pack(bytes)
    }
    /// profilo da tenere uguale sui propri dispositivi (vedi [`Engine::profile`])
    fn profile(&self) -> Option<Profile> {
        None
    }
}

#[derive(Debug, Clone)]
pub struct Peer {
    pub name: String,
    pub platform: String,
    pub exams: Vec<ExamOffer>,
    pub last_seen: i64,
}

/// Cose successe, per l'interfaccia.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::large_enum_variant)] // eventi pochi e di passaggio
pub enum Event {
    /// dispositivo trovato o aggiornato (id)
    Peer(String),
    /// dispositivo appena entrato nella stanza (o riavviato): va (ri)aperto il collegamento diretto
    Joined(String),
    /// appuntamento WebRTC ricevuto da un dispositivo
    Signal {
        from: String,
        kind: String,
        sdp: String,
    },
    /// stato di un membro del gruppo di studio (`ts` quando è stato scritto, `stored` se arriva
    /// conservato dai relay: per la diagnostica)
    Group {
        from: String,
        status: crate::group::Status,
        ts: i64,
        stored: bool,
    },
    /// altro messaggio del gruppo di studio (`ts` e `stored` come sopra)
    GroupMsg {
        from: String,
        msg: crate::group::GroupMsg,
        ts: i64,
        stored: bool,
    },
    /// foto ricevuta (profilo o gruppo)
    GroupPhoto {
        from: String,
        hash: String,
        bytes: Vec<u8>,
    },
    /// profilo annunciato da un altro proprio dispositivo
    Profile {
        from: String,
        profile: Profile,
        ts: i64,
        stored: bool,
    },
    /// file di progressi ricevuti per un esame
    Files {
        exam: String,
        n: usize,
    },
    PackProgress {
        exam: String,
        got: u32,
        total: u32,
    },
    PackDone {
        exam: String,
        result: Result<String, String>,
    },
    /// un dispositivo chiede il pacchetto `exam` ma non c'è collegamento diretto con lui: va
    /// esportato come file
    PackExport {
        exam: String,
        from: String,
    },
    /// scheda conservata di un proprio dispositivo (scritta in `at`), anche se ora è spento
    OwnCardSeen {
        from: String,
        name: String,
        at: i64,
    },
    /// il pacchetto chiesto a `from` non può arrivare per via diretta: arriverà come file
    PackViaFile {
        exam: String,
        from: String,
    },
}

/// File in arrivo a pezzi: (mittente, esame, percorso) → (ultimo aggiornamento, pezzi ricevuti).
type Partial = BTreeMap<(String, String, String), (i64, Vec<Option<Vec<u8>>>)>;

struct Download {
    exam: String,
    from: String,
    sha: String,
    size: u64,
    parts: Vec<Option<Vec<u8>>>,
    /// primo pezzo non ancora chiesto
    next: u32,
    last: i64,
    started: i64,
}

#[derive(Default)]
struct PeerSeq {
    /// ha già mandato buste con `ts`/`seq`: da qui in poi le buste senza non valgono più
    modern: bool,
    max_ts: i64,
    last_seen: i64,
    recent: BTreeSet<(i64, u64)>,
    stored_recent: BTreeSet<(i64, u64)>,
}

pub struct Engine {
    pub device: String,
    pub name: String,
    pub platform: String,
    /// esami che si annunciano e si mandano; `None` = tutti quelli installati
    pub only: Option<Vec<String>>,
    /// scambio dei progressi: sì tra i propri dispositivi, no quando si condivide un
    /// esame con un'altra persona
    pub progress: bool,
    /// scambio del profilo (foto): solo tra i propri dispositivi
    pub profile: bool,
    pub peers: BTreeMap<String, Peer>,
    pub events: Vec<Event>,
    last_hello: i64,
    /// pezzi di file in arrivo: (mittente, esame, percorso) → pezzi
    partial: Partial,
    /// pacchetti già preparati per l'invio: esame → (sha, byte)
    packs: BTreeMap<String, (String, Vec<u8>, i64)>,
    dl: Option<Download>,
    /// id degli eventi già visti (gli stessi arrivano da più relay)
    seen: VecDeque<String>,
    seen_set: BTreeSet<String>,
    next_seq: u64,
    peer_seq: BTreeMap<String, PeerSeq>,
    /// dispositivi con un collegamento diretto aperto: i pacchetti passano solo da lì
    pub direct: BTreeSet<String>,
    /// telefono vicino col Bluetooth: anche quello vale come collegamento diretto
    pub nearby: bool,
    /// istante dell'ultimo profilo accettato da ciascun dispositivo (una scheda conservata più
    /// vecchia non torna indietro)
    profile_ts: BTreeMap<String, i64>,
    /// messaggi scartati per tempo o replay (dispositivo, motivo): l'app li conta nella
    /// diagnostica dei gruppi e svuota l'elenco (al più 64)
    pub dropped: Vec<(String, &'static str)>,
    /// riepiloghi diversi: (dispositivo, esame) → (le due impronte, prossimo invio, attesa)
    digest_retry: BTreeMap<(String, String), DigestRetry>,
}

/// Nuovi invii dell'elenco a un dispositivo con un riepilogo diverso (vedi [`Msg::Hello`]).
#[derive(Debug, Clone, Default)]
struct DigestRetry {
    pair: (String, String),
    next: i64,
    wait: i64,
}

/// Impronta dei percorsi dei file che si possono passare (ordinati): uguale su due dispositivi
/// che hanno gli stessi file. Solo i percorsi: i file non si sovrascrivono mai, quindi conta
/// solo quali ci sono.
pub fn progress_digest(paths: &[String]) -> String {
    let mut v: Vec<&str> = paths.iter().map(String::as_str).filter(|p| shareable_path(p)).collect();
    v.sort_unstable();
    v.dedup();
    let mut h = Sha256::new();
    h.update((v.len() as u64).to_be_bytes());
    for p in v {
        h.update(p.as_bytes());
        h.update([0]);
    }
    hex(&h.finalize())[..16].to_string()
}

impl Engine {
    pub fn new(device: &str, name: &str, platform: &str) -> Engine {
        Engine {
            device: device.to_string(),
            name: name.to_string(),
            platform: platform.to_string(),
            only: None,
            progress: true,
            profile: false,
            peers: BTreeMap::new(),
            events: vec![],
            last_hello: i64::MIN / 2,
            partial: BTreeMap::new(),
            packs: BTreeMap::new(),
            dl: None,
            seen: VecDeque::new(),
            seen_set: BTreeSet::new(),
            next_seq: 0,
            peer_seq: BTreeMap::new(),
            direct: BTreeSet::new(),
            nearby: false,
            profile_ts: BTreeMap::new(),
            dropped: vec![],
            digest_retry: BTreeMap::new(),
        }
    }

    fn note_drop(&mut self, from: &str, why: &'static str) {
        if self.dropped.len() < 64 {
            self.dropped.push((from.to_string(), why));
        }
    }

    /// Testo in chiaro da cifrare e spedire con timestamp e sequenza anti-replay.
    pub fn wire_at(&mut self, out: &Out, now: i64) -> Vec<u8> {
        self.next_seq = self.next_seq.saturating_add(1);
        encode(
            &Envelope {
                v: 1,
                from: self.device.clone(),
                to: out.to.clone(),
                ts: now,
                seq: self.next_seq,
                stored: out.stored,
                msg: out.msg.clone(),
            },
            &out.payload,
        )
    }

    /// Modalità condivisione con un'altra persona: niente progressi, solo gli esami indicati
    /// (nessuno per chi riceve).
    pub fn share_only(mut self, exams: Vec<String>) -> Engine {
        self.only = Some(exams);
        self.progress = false;
        self
    }

    fn allowed(&self, exam: &str) -> bool {
        self.only.as_ref().is_none_or(|o| o.iter().any(|x| x == exam))
    }

    fn hello(&self, host: &dyn Host, to: Option<&str>, reply: bool) -> Out {
        self.hello_with(host, to, reply, true)
    }

    /// `profile` = con il profilo (all'arrivo, a chi arriva, quando cambia); la presentazione
    /// periodica ne fa a meno: il profilo è anche nella scheda conservata.
    fn hello_with(&self, host: &dyn Host, to: Option<&str>, reply: bool, profile: bool) -> Out {
        let exams = host.offers().into_iter().filter(|e| self.allowed(&e.id)).collect();
        let profile = if self.profile && profile { host.profile() } else { None };
        let (name, platform) = (self.name.clone(), self.platform.clone());
        let digest = self.digests(host);
        Out::new(to, Msg::Hello { name, platform, exams, reply, profile, again: false, digest })
    }

    /// Riepilogo dei progressi per esame (vuoto se non si scambiano progressi: nella stanza del
    /// gruppo non si dice niente dei propri file).
    fn digests(&self, host: &dyn Host) -> BTreeMap<String, String> {
        if !self.progress {
            return BTreeMap::new();
        }
        host.offers()
            .into_iter()
            .filter(|e| self.allowed(&e.id))
            .filter_map(|e| host.progress_paths(&e.id).map(|p| (e.id, progress_digest(&p))))
            .collect()
    }

    /// Riepilogo di un altro proprio dispositivo: per ogni esame in comune con un'impronta
    /// diversa gli si rimanda l'elenco (chiederà i file che non ha; a parti invertite fa lo
    /// stesso lui). Con le stesse differenze di prima si aspetta sempre di più.
    fn digest_in(&mut self, host: &dyn Host, from: &str, theirs: &BTreeMap<String, String>, now: i64) -> Vec<Out> {
        let mut out = Vec::new();
        if !self.progress || theirs.is_empty() {
            return out;
        }
        let mine = self.digests(host);
        for (exam, d) in theirs.iter().take(64) {
            let Some(m) = mine.get(exam) else { continue };
            let key = (from.to_string(), exam.clone());
            if m == d {
                self.digest_retry.remove(&key);
                continue;
            }
            if !self.digest_retry.contains_key(&key) && self.digest_retry.len() >= MAX_DIGEST_RETRY {
                if let Some(old) = self.digest_retry.iter().min_by_key(|(_, r)| r.next).map(|(k, _)| k.clone()) {
                    self.digest_retry.remove(&old);
                }
            }
            let pair = (m.clone(), d.clone());
            let r = self.digest_retry.entry(key).or_default();
            if r.pair != pair {
                // differenze nuove: si rimanda subito l'elenco
                *r = DigestRetry { pair, next: now, wait: DIGEST_RETRY_MIN };
            }
            if now >= r.next {
                r.next = now + r.wait;
                r.wait = (r.wait * 2).min(DIGEST_RETRY_MAX);
                if let Some(files) = host.progress_files(exam) {
                    out.push(Out::new(Some(from), Msg::Inv { exam: exam.clone(), files }));
                }
            }
        }
        out
    }

    /// Ripresentazione dopo un cambio degli esami (vedi `Msg::Hello::again`).
    fn hello_again(&self, host: &dyn Host, to: Option<&str>) -> Out {
        let mut o = self.hello(host, to, false);
        if let Msg::Hello { again, .. } = &mut o.msg {
            *again = true;
        }
        o
    }

    /// Il profilo locale è cambiato: ci si ripresenta a tutti (come risposta, così nessuno
    /// risponde a sua volta).
    pub fn reannounce(&mut self, host: &dyn Host) -> Vec<Out> {
        if self.peers.is_empty() {
            return vec![];
        }
        vec![self.hello(host, None, true)]
    }

    fn inventories(&self, host: &dyn Host, to: Option<&str>, theirs: Option<&[ExamOffer]>) -> Vec<Out> {
        let mut v = Vec::new();
        if !self.progress {
            return v;
        }
        for e in host.offers() {
            if theirs.is_some_and(|t| !t.iter().any(|x| x.id == e.id)) {
                continue;
            }
            if let Some(files) = host.progress_files(&e.id) {
                v.push(Out::new(to, Msg::Inv { exam: e.id.clone(), files }));
            }
        }
        v
    }

    /// Ingresso nella stanza: ci si presenta a tutti.
    pub fn start(&mut self, host: &dyn Host, now: i64) -> Vec<Out> {
        self.last_hello = now;
        vec![self.hello(host, None, false)]
    }

    /// Gli esami installati sono cambiati (es. un pacchetto importato): ci si ripresenta a tutti
    /// come prima volta, così ognuno risponde con l'elenco dei progressi anche di quell'esame
    /// (prima di averlo installato, l'elenco ricevuto veniva scartato).
    pub fn exams_changed(&mut self, host: &dyn Host) -> Vec<Out> {
        self.packs.clear();
        if self.peers.is_empty() || !self.progress {
            return vec![];
        }
        vec![self.hello_again(host, None)]
    }

    /// Nuovi progressi locali (es. fine di un quiz): li si annuncia ai dispositivi presenti.
    pub fn announce(&mut self, host: &dyn Host) -> Vec<Out> {
        if self.peers.is_empty() {
            return vec![];
        }
        self.inventories(host, None, None)
    }

    /// Da chiamare ogni secondo circa.
    pub fn tick(&mut self, host: &mut dyn Host, now: i64) -> Vec<Out> {
        let mut out = Vec::new();
        if now - self.last_hello >= HELLO_EVERY {
            self.last_hello = now;
            out.push(self.hello_with(host, None, true, false));
        }
        self.peers.retain(|_, p| now - p.last_seen < PEER_TTL);
        self.packs.retain(|_, (_, _, last)| now.saturating_sub(*last) < 120);
        if now > 0 {
            self.partial.retain(|_, (at, _)| now - *at < 300);
        }
        if let Some(d) = &mut self.dl {
            if now - d.last > 90 {
                let exam = d.exam.clone();
                self.dl = None;
                self.events.push(Event::PackDone { exam, result: Err("l'altro dispositivo non risponde".into()) });
            } else if now - d.last > 8 {
                // pezzi persi: si richiede dal primo mancante
                d.last = now;
                let first = d.parts.iter().position(|p| p.is_none()).unwrap_or(0) as u32;
                let count = if d.parts.is_empty() { 1 } else { WINDOW };
                d.next = first + count;
                out.push(Out::new(Some(&d.from), Msg::PackGet { exam: d.exam.clone(), from: first, count }));
            }
        }
        out
    }

    /// Scarica dal dispositivo `peer` il pacchetto dell'esame `exam`.
    pub fn download(&mut self, peer: &str, exam: &str, now: i64) -> Vec<Out> {
        // senza collegamento diretto niente pezzi sui relay: chi lo ha apre l'esportazione
        if !self.reachable(peer) {
            self.events.push(Event::PackViaFile { exam: exam.to_string(), from: peer.to_string() });
            return vec![Out::new(Some(peer), Msg::PackFile { exam: exam.to_string() })];
        }
        self.dl = Some(Download {
            exam: exam.to_string(),
            from: peer.to_string(),
            sha: String::new(),
            size: 0,
            parts: vec![],
            next: 1,
            last: now,
            started: now,
        });
        vec![Out::new(Some(peer), Msg::PackGet { exam: exam.to_string(), from: 0, count: 1 })]
    }

    pub fn downloading(&self) -> Option<(&str, u32, u32)> {
        self.dl
            .as_ref()
            .map(|d| (d.exam.as_str(), d.parts.iter().filter(|p| p.is_some()).count() as u32, d.parts.len() as u32))
    }

    pub fn cancel_download(&mut self) {
        self.dl = None;
    }

    /// Collegamento diretto con `peer` aperto (`true`) o chiuso. Chiuso a metà di uno
    /// scaricamento da lui: il resto non passa dai relay, il pacchetto arriverà come file.
    pub fn direct_link(&mut self, peer: &str, open: bool) {
        if open {
            self.direct.insert(peer.to_string());
            return;
        }
        self.direct.remove(peer);
        if !self.nearby && self.dl.as_ref().is_some_and(|d| d.from == peer) {
            let exam = self.dl.take().map(|d| d.exam).unwrap_or_default();
            self.events.push(Event::PackViaFile { exam: exam.clone(), from: peer.to_string() });
        }
    }

    /// Si può parlare con `peer` senza i relay (collegamento diretto o Bluetooth).
    pub fn reachable(&self, peer: &str) -> bool {
        self.nearby || self.direct.contains(peer)
    }

    /// La scheda da lasciare sui relay per gli altri propri dispositivi (solo tra i propri,
    /// `None` altrimenti o se troppo grande).
    pub fn own_card(&self, host: &dyn Host) -> Option<Out> {
        if !self.profile {
            return None;
        }
        let profile = host.profile()?;
        let payload = deflate(&serde_json::to_vec(&profile).ok()?);
        if payload.len() > MAX_OWN_CARD {
            return None;
        }
        Some(Out { to: None, msg: Msg::OwnCard, payload, stored: true, slot: "me".into() })
    }

    /// Un profilo da `from` scritto in `ts`: vale se non è più vecchio dell'ultimo accettato.
    fn fresh_profile(&mut self, from: &str, ts: i64) -> bool {
        let last = self.profile_ts.entry(from.to_string()).or_insert(i64::MIN);
        if ts < *last {
            return false;
        }
        *last = ts;
        true
    }

    fn mark_seen(&mut self, key: String) -> bool {
        if !self.seen_set.insert(key.clone()) {
            return false;
        }
        self.seen.push_back(key);
        if self.seen.len() > 8000 {
            if let Some(old) = self.seen.pop_front() {
                self.seen_set.remove(&old);
            }
        }
        true
    }

    fn ensure_peer_slot(&mut self, from: &str, now: i64) {
        if self.peer_seq.contains_key(from) || self.peer_seq.len() < MAX_TRACKED_PEERS {
            return;
        }
        // prima elimina le voci scadute oltre la finestra efimera
        if now > 0 {
            let cutoff = now - MAX_EPHEMERAL_AGE;
            self.peer_seq.retain(|_, p| p.last_seen >= cutoff);
        }
        // se ancora pieno, evict LRU (il meno visto di recente) invece di bloccare per sempre nuovi peer
        if self.peer_seq.len() >= MAX_TRACKED_PEERS {
            if let Some(oldest) = self.peer_seq.iter().min_by_key(|(_, p)| p.last_seen).map(|(k, _)| k.clone()) {
                self.peer_seq.remove(&oldest);
            }
        }
    }

    /// Evento della stanza già decifrato. `event_id` serve a scartare i doppioni.
    pub fn receive(&mut self, host: &mut dyn Host, event_id: &str, plain: &[u8], now: i64) -> Vec<Out> {
        if !self.mark_seen(format!("e:{event_id}")) {
            return vec![];
        }
        // deduplica anche sul contenuto decifrato: un relay non può ri-firmare la stessa busta
        // sotto un nuovo event_id per aggirare seen_set
        if !self.mark_seen(format!("p:{}", sha256_hex(plain))) {
            return vec![];
        }
        let Some((env, payload)) = decode(plain) else { return vec![] };
        if env.v != 1
            || env.from.is_empty()
            || env.from.len() > 64
            || env.from == self.device
            || env.to.as_deref().is_some_and(|t| t != self.device)
        {
            return vec![];
        }
        let is_group_msg = matches!(env.msg, Msg::Group(_) | Msg::GroupMsg(_));
        let own_card = matches!(env.msg, Msg::OwnCard) && self.profile;
        if env.stored && !is_group_msg && !own_card {
            return vec![];
        }
        if env.ts <= 0 || env.seq == 0 {
            // versioni precedenti dell'app (senza tempo e sequenza): valgono finché lo stesso
            // dispositivo non si fa sentire con una versione nuova, poi una copia vecchia
            // ripetuta da qualcuno non passa più
            if env.stored || self.peer_seq.get(&env.from).is_some_and(|p| p.modern) {
                return vec![];
            }
            self.ensure_peer_slot(&env.from, now);
            let ps = self.peer_seq.entry(env.from.clone()).or_default();
            ps.last_seen = ps.last_seen.max(now);
            return self.dispatch(host, env, payload, now);
        }
        if now > 0 {
            if env.ts > now + MAX_FUTURE_SKEW {
                self.note_drop(&env.from, "orologio del mittente avanti");
                return vec![];
            }
            let max_age = if env.stored { STORED_TTL + MAX_FUTURE_SKEW } else { MAX_EPHEMERAL_AGE };
            if now > max_age && env.ts < now - max_age {
                // i conservati scaduti sono normali; quelli dal vivo no (orologio indietro)
                if !env.stored {
                    self.note_drop(&env.from, "messaggio troppo vecchio (orologio indietro?)");
                }
                return vec![];
            }
        }
        self.ensure_peer_slot(&env.from, now);
        let ps = self.peer_seq.entry(env.from.clone()).or_default();
        ps.modern = true;
        ps.last_seen = ps.last_seen.max(now);
        if env.stored {
            if !ps.stored_recent.insert((env.ts, env.seq)) {
                return vec![];
            }
            while ps.stored_recent.len() > MAX_PEER_SEQS {
                if let Some(&first) = ps.stored_recent.iter().next() {
                    ps.stored_recent.remove(&first);
                }
            }
        } else {
            // l'orizzonte di replay non supera mai l'orologio locale `now`: un timestamp futuro
            // forgiato da un altro membro non può silenziare i messaggi legittimi del dispositivo
            let horizon = if now > 0 { ps.max_ts.min(now) } else { ps.max_ts };
            if horizon > REPLAY_WINDOW_SECS && env.ts < horizon - REPLAY_WINDOW_SECS {
                if self.dropped.len() < 64 {
                    self.dropped.push((env.from.clone(), "fuori dalla finestra anti-replay"));
                }
                return vec![];
            }
            if !ps.recent.insert((env.ts, env.seq)) {
                return vec![];
            }
            let capped_ts = if now > 0 { env.ts.min(now) } else { env.ts };
            if capped_ts > ps.max_ts {
                ps.max_ts = capped_ts;
                let cutoff = ps.max_ts - REPLAY_WINDOW_SECS;
                ps.recent.retain(|&(t, _)| t >= cutoff);
            }
            while ps.recent.len() > MAX_PEER_SEQS {
                if let Some(&first) = ps.recent.iter().next() {
                    ps.recent.remove(&first);
                }
            }
        }
        self.dispatch(host, env, payload, now)
    }

    /// Esegue un messaggio già accettato.
    fn dispatch(&mut self, host: &mut dyn Host, env: Envelope, payload: Vec<u8>, now: i64) -> Vec<Out> {
        let from = env.from.clone();
        let mut out = Vec::new();
        if let Some(p) = self.peers.get_mut(&from) {
            p.last_seen = now;
        }
        match env.msg {
            Msg::Hello { name, platform, exams, reply, profile, again, digest } => {
                let known = self.peers.contains_key(&from);
                if !known && self.peers.len() >= MAX_TRACKED_PEERS {
                    self.peers.retain(|_, p| now - p.last_seen < PEER_TTL);
                    if self.peers.len() >= MAX_TRACKED_PEERS {
                        if let Some(oldest) = self.peers.iter().min_by_key(|(_, p)| p.last_seen).map(|(k, _)| k.clone())
                        {
                            self.peers.remove(&oldest);
                        }
                    }
                }
                if let Some(profile) = profile.filter(|_| self.profile) {
                    if self.fresh_profile(&from, env.ts) {
                        self.events.push(Event::Profile {
                            from: from.clone(),
                            profile,
                            ts: env.ts,
                            stored: env.stored,
                        });
                    }
                }
                self.peers.insert(from.clone(), Peer { name, platform, exams: exams.clone(), last_seen: now });
                self.events.push(Event::Peer(from.clone()));
                if !known || (!reply && !again) {
                    self.events.push(Event::Joined(from.clone()));
                }
                if !reply || !known {
                    if !reply {
                        out.push(self.hello(host, Some(&from), true));
                    }
                    out.extend(self.inventories(host, Some(&from), Some(&exams)));
                    // elenco appena mandato: il riepilogo si confronta dalla prossima volta
                    for exam in digest.keys() {
                        self.digest_retry.remove(&(from.clone(), exam.clone()));
                    }
                } else {
                    out.extend(self.digest_in(host, &from, &digest, now));
                }
            }
            Msg::Inv { .. } | Msg::Get { .. } | Msg::File { .. } if !self.progress => {}
            Msg::Inv { exam, files } => {
                if let Some(mine) = host.progress_files(&exam) {
                    let have: BTreeSet<&str> = mine.iter().map(|(p, _)| p.as_str()).collect();
                    let missing: Vec<String> = files
                        .into_iter()
                        .map(|(p, _)| p)
                        .filter(|p| shareable_path(p) && !have.contains(p.as_str()))
                        .collect();
                    for chunk in missing.chunks(150) {
                        out.push(Out::new(Some(&from), Msg::Get { exam: exam.clone(), paths: chunk.to_vec() }));
                    }
                }
            }
            Msg::Get { exam, paths } => {
                for p in paths.iter().take(600).filter(|p| shareable_path(p)) {
                    let Some(bytes) = host.read_file(&exam, p) else { continue };
                    if bytes.len() > MAX_FILE {
                        continue;
                    }
                    let n = bytes.len().div_ceil(CHUNK).max(1) as u32;
                    for (i, part) in bytes.chunks(CHUNK).enumerate() {
                        out.push(Out {
                            to: Some(from.clone()),
                            msg: Msg::File { exam: exam.clone(), path: p.clone(), i: i as u32, n },
                            payload: part.to_vec(),
                            stored: false,
                            slot: String::new(),
                        });
                    }
                    if bytes.is_empty() {
                        out.push(Out::new(Some(&from), Msg::File { exam: exam.clone(), path: p.clone(), i: 0, n: 1 }));
                    }
                }
            }
            Msg::File { exam, path, i, n } => {
                if !shareable_path(&path)
                    || n == 0
                    || i >= n
                    || payload.len() > CHUNK
                    || (n as u64).saturating_mul(CHUNK as u64) > (MAX_FILE + CHUNK) as u64
                {
                    return out;
                }
                let key = (from.clone(), exam.clone(), path.clone());
                if !self.partial.contains_key(&key) && self.partial.len() >= MAX_PARTIAL_FILES {
                    return out;
                }
                let (at, parts) = self.partial.entry(key.clone()).or_insert_with(|| (now, vec![None; n as usize]));
                *at = now;
                if parts.len() != n as usize {
                    *parts = vec![None; n as usize];
                }
                parts[i as usize] = Some(payload);
                if parts.iter().all(|p| p.is_some()) {
                    let bytes: Vec<u8> = self
                        .partial
                        .remove(&key)
                        .map(|(_, v)| v)
                        .unwrap_or_default()
                        .into_iter()
                        .flatten()
                        .flatten()
                        .collect();
                    if bytes.len() <= MAX_FILE && host.write_file(&exam, &path, &bytes) {
                        match self.events.iter_mut().rev().find_map(|e| match e {
                            Event::Files { exam: x, n } if *x == exam => Some(n),
                            _ => None,
                        }) {
                            Some(c) => *c += 1,
                            None => self.events.push(Event::Files { exam, n: 1 }),
                        }
                    }
                }
            }
            Msg::PackGet { exam, from: first, count } => {
                if !self.allowed(&exam) {
                    out.push(Out::new(Some(&from), Msg::PackErr { exam, error: "esame non condiviso".into() }));
                    return out;
                }
                // i pacchetti non passano dai relay: senza collegamento diretto si esporta il file
                if !self.reachable(&from) {
                    out.push(Out::new(Some(&from), Msg::PackErr { exam: exam.clone(), error: NEEDS_FILE.into() }));
                    self.packs.remove(&exam);
                    self.events.push(Event::PackExport { exam, from });
                    return out;
                }
                if !self.packs.contains_key(&exam) {
                    if self.packs.len() >= 2 {
                        if let Some(oldest) =
                            self.packs.iter().min_by_key(|(_, (_, _, last))| *last).map(|(k, _)| k.clone())
                        {
                            self.packs.remove(&oldest);
                        }
                    }
                    match host.pack(&exam) {
                        Ok(b) => {
                            let sha = sha256_hex(&b);
                            self.packs.insert(exam.clone(), (sha, b, now));
                        }
                        Err(e) => {
                            out.push(Out::new(Some(&from), Msg::PackErr { exam, error: e }));
                            return out;
                        }
                    }
                }
                let entry = self.packs.get_mut(&exam).expect("pack presente");
                entry.2 = now;
                let (sha, bytes, _) = entry;
                if bytes.len() as u64 > MAX_PACK {
                    out.push(Out::new(Some(&from), Msg::PackErr { exam: exam.clone(), error: NEEDS_FILE.into() }));
                    self.packs.remove(&exam);
                    self.events.push(Event::PackExport { exam, from });
                    return out;
                }
                let n = bytes.len().div_ceil(CHUNK).max(1) as u32;
                for i in first..first.saturating_add(count.min(WINDOW * 2)).min(n) {
                    let a = i as usize * CHUNK;
                    let b = (a + CHUNK).min(bytes.len());
                    out.push(Out {
                        to: Some(from.clone()),
                        msg: Msg::PackPart { exam: exam.clone(), sha: sha.clone(), size: bytes.len() as u64, i, n },
                        payload: bytes[a..b].to_vec(),
                        stored: false,
                        slot: String::new(),
                    });
                }
            }
            Msg::PackPart { exam, sha, size, i, n } => {
                let Some(d) = &mut self.dl else { return out };
                let expected_n = size.div_ceil(CHUNK as u64).max(1);
                if d.exam != exam
                    || d.from != from
                    || size > MAX_PACK
                    || n == 0
                    || n as u64 != expected_n
                    || i >= n
                    || payload.len() > CHUNK
                {
                    return out;
                }
                if d.parts.is_empty() {
                    d.sha = sha.clone();
                    d.size = size;
                    d.parts = vec![None; n as usize];
                    d.next = 1;
                } else if d.sha != sha || d.size != size || d.parts.len() != n as usize {
                    return out;
                }
                d.parts[i as usize] = Some(payload);
                d.last = now;
                let got = d.parts.iter().filter(|p| p.is_some()).count() as u32;
                self.events.push(Event::PackProgress { exam: exam.clone(), got, total: n });
                if got == n {
                    let bytes: Vec<u8> = d.parts.drain(..).flatten().flatten().collect();
                    let ok = bytes.len() as u64 == d.size && sha256_hex(&bytes) == d.sha;
                    self.dl = None;
                    let result = if ok {
                        host.import_pack_for(&exam, &bytes)
                    } else {
                        Err("pacchetto arrivato danneggiato".into())
                    };
                    // tra i propri dispositivi: ora che l'esame c'è, ci si ripresenta a chi l'ha
                    // mandato, che risponde con l'elenco dei progressi (il primo era stato scartato)
                    if result.is_ok() && self.progress {
                        out.push(self.hello_again(host, Some(&from)));
                    }
                    self.events.push(Event::PackDone { exam, result });
                } else if d.parts[..(d.next.min(n)) as usize].iter().all(|p| p.is_some()) && d.next < n {
                    // finestra completa: si chiede la successiva
                    let first = d.next;
                    d.next = (first + WINDOW).min(n);
                    out.push(Out::new(Some(&from), Msg::PackGet { exam, from: first, count: WINDOW }));
                }
            }
            Msg::OwnCard => {
                if !self.profile || payload.len() > MAX_OWN_CARD {
                    return out;
                }
                let Some(profile) = inflate(&payload).and_then(|b| serde_json::from_slice::<Profile>(&b).ok()) else {
                    return out;
                };
                self.events.push(Event::OwnCardSeen { from: from.clone(), name: profile.device.clone(), at: env.ts });
                if self.fresh_profile(&from, env.ts) {
                    self.events.push(Event::Profile { from, profile, ts: env.ts, stored: env.stored });
                }
            }
            Msg::PackFile { exam } => {
                if self.allowed(&exam) && host.offers().iter().any(|e| e.id == exam) {
                    self.events.push(Event::PackExport { exam, from });
                }
            }
            Msg::Group(status) => {
                self.events.push(Event::Group { from, status, ts: env.ts, stored: env.stored });
            }
            Msg::GroupMsg(msg) => {
                self.events.push(Event::GroupMsg { from, msg, ts: env.ts, stored: env.stored });
            }
            Msg::GroupPhoto { hash } => {
                if payload.len() <= CHUNK {
                    self.events.push(Event::GroupPhoto { from, hash, bytes: payload });
                }
            }
            Msg::Rtc { kind, sdp } => {
                if sdp.len() < 64 * 1024 {
                    self.events.push(Event::Signal { from, kind, sdp });
                }
            }
            Msg::PackErr { exam, error } => {
                if self.dl.as_ref().is_some_and(|d| d.exam == exam && d.from == from) {
                    self.dl = None;
                    if error == NEEDS_FILE {
                        self.events.push(Event::PackViaFile { exam, from });
                        return out;
                    }
                    self.events.push(Event::PackDone { exam, result: Err(error) });
                }
            }
        }
        out
    }

    /// Messaggio d'appuntamento WebRTC per un dispositivo (passa dai relay, cifrato).
    pub fn signal(&self, to: &str, kind: &str, sdp: &str) -> Out {
        Out::new(Some(to), Msg::Rtc { kind: kind.to_string(), sdp: sdp.to_string() })
    }

    /// Il proprio stato di studio, a tutto il gruppo.
    pub fn group_status(&self, status: crate::group::Status) -> Out {
        Out::new(None, Msg::Group(status))
    }

    /// Scheda del gruppo da conservare sui relay nel posto `slot` (vuoto = la propria; le
    /// schede di tutto il gruppo lasciate dall'ultimo collegato vanno in posti a parte).
    pub fn group_card(&self, msg: crate::group::GroupMsg, slot: &str) -> Out {
        let mut o = Out::new(None, Msg::GroupMsg(msg));
        o.stored = true;
        o.slot = slot.to_string();
        o
    }

    /// Un altro messaggio al gruppo; `stored` = da far conservare ai relay (avvisi).
    pub fn group_msg(&self, msg: crate::group::GroupMsg, stored: bool) -> Out {
        let mut o = Out::new(None, Msg::GroupMsg(msg));
        o.stored = stored;
        o
    }

    /// Un messaggio del gruppo a un solo dispositivo (`None` = a tutti).
    pub fn group_msg_to(&self, to: Option<&str>, msg: crate::group::GroupMsg) -> Out {
        Out::new(to, Msg::GroupMsg(msg))
    }

    /// Una foto a un dispositivo (passa dal collegamento diretto se c'è).
    pub fn group_photo(&self, to: Option<&str>, hash: &str, bytes: Vec<u8>) -> Out {
        let mut o = Out::new(to, Msg::GroupPhoto { hash: hash.to_string() });
        o.payload = bytes;
        o
    }

    /// Chi apre il collegamento diretto tra due dispositivi: quello con l'id minore.
    pub fn initiates(&self, peer: &str) -> bool {
        self.device.as_str() < peer
    }

    /// Secondi dall'inizio dello scaricamento in corso.
    pub fn download_secs(&self, now: i64) -> Option<i64> {
        self.dl.as_ref().map(|d| now - d.started)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Mem {
        exams: Vec<ExamOffer>,
        files: BTreeMap<(String, String), Vec<u8>>,
        pack: Vec<u8>,
        imported: Vec<Vec<u8>>,
        profile: Option<Profile>,
        /// esame che un pacchetto importato installa (per i test)
        installs: Option<String>,
    }

    impl Host for Mem {
        fn offers(&self) -> Vec<ExamOffer> {
            self.exams.clone()
        }
        fn progress_files(&self, exam: &str) -> Option<Vec<(String, String)>> {
            self.exams.iter().any(|e| e.id == exam).then(|| {
                self.files
                    .iter()
                    .filter(|((e, _), _)| e == exam)
                    .map(|((_, p), b)| (p.clone(), sha256_hex(b)))
                    .collect()
            })
        }
        fn read_file(&self, exam: &str, path: &str) -> Option<Vec<u8>> {
            self.files.get(&(exam.to_string(), path.to_string())).cloned()
        }
        fn write_file(&mut self, exam: &str, path: &str, bytes: &[u8]) -> bool {
            self.files.insert((exam.to_string(), path.to_string()), bytes.to_vec());
            true
        }
        fn pack(&mut self, _exam: &str) -> Result<Vec<u8>, String> {
            Ok(self.pack.clone())
        }
        fn import_pack(&mut self, bytes: &[u8]) -> Result<String, String> {
            self.imported.push(bytes.to_vec());
            if let Some(id) = self.installs.clone() {
                self.exams.push(offer(&id));
            }
            Ok("Esame".into())
        }
        fn profile(&self) -> Option<Profile> {
            self.profile.clone()
        }
    }

    fn offer(id: &str) -> ExamOffer {
        ExamOffer { id: id.into(), name: id.into(), version: "1".into(), shareable: true }
    }

    /// Consegna i messaggi tra due motori (come farebbe la stanza) finché tacciono.
    fn run(a: &mut (Engine, Mem), b: &mut (Engine, Mem), room: &Room, first: Vec<Out>, lose_every: usize) {
        let mut queue: VecDeque<(bool, Out)> = first.into_iter().map(|o| (true, o)).collect();
        let mut k = 0usize;
        let mut now =
            a.0.peers
                .values()
                .chain(b.0.peers.values())
                .map(|p| p.last_seen)
                .chain(a.0.dl.as_ref().map(|d| d.started))
                .chain(b.0.dl.as_ref().map(|d| d.started))
                .chain([a.0.last_hello, b.0.last_hello])
                .filter(|&t| t > 0)
                .max()
                .unwrap_or(1000);
        let mut rounds = 0;
        while rounds < 200 {
            rounds += 1;
            while let Some((from_a, o)) = queue.pop_front() {
                k += 1;
                let (src, dst) = if from_a { (&mut *a, &mut *b) } else { (&mut *b, &mut *a) };
                let sealed = room.seal(&src.0.wire_at(&o, now));
                if lose_every > 0 && k.is_multiple_of(lose_every) {
                    continue; // messaggio perso
                }
                let plain = room.open(&sealed).unwrap();
                // id unici anche tra un giro e l'altro (il motore scarta i doppioni)
                static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
                let id = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let outs = dst.0.receive(&mut dst.1, &format!("ev{id}"), &plain, now);
                queue.extend(outs.into_iter().map(|o| (!from_a, o)));
            }
            now += 10;
            let ta = a.0.tick(&mut a.1, now);
            let tb = b.0.tick(&mut b.1, now);
            if ta.is_empty() && tb.is_empty() && a.0.dl.is_none() && b.0.dl.is_none() {
                break;
            }
            queue.extend(ta.into_iter().map(|o| (true, o)));
            queue.extend(tb.into_iter().map(|o| (false, o)));
        }
    }

    /// Messaggi malformati o con valori estremi (da un peer ostile o da un relay che altera i
    /// dati): il motore e i parser non vanno mai in panico e non crescono senza limite.
    #[test]
    fn fuzz_malformed_and_extreme_messages_never_panic() {
        let mut rng = fastrand::Rng::with_seed(7);
        let mut eng = (Engine::new("B", "Computer", "linux"), Mem::default());
        eng.1.exams.push(offer("esame"));
        let room = Room::derive("utente", "segreta");
        let now = 1_800_000_000i64;
        let rand_str = |rng: &mut fastrand::Rng| -> String {
            let n = rng.usize(0..40);
            (0..n).map(|_| char::from_u32(rng.u32(0..0x2FFF)).unwrap_or('?')).collect()
        };
        // 1) byte e testo a caso verso tutti i parser
        for _ in 0..3000 {
            let n = rng.usize(0..300);
            let bytes: Vec<u8> = (0..n).map(|_| rng.u8(..)).collect();
            let text = String::from_utf8_lossy(&bytes).to_string();
            let _ = decode(&bytes);
            let _ = parse_relay(&text);
            let _ = parse_client_event(&text);
            let _ = relay_notice(&text);
            let _ = room.open(&text);
            let _ = Room::decode_seed(&text);
            let _ = eng.0.receive(&mut eng.1, &format!("r{}", rng.u64(..)), &bytes, now);
        }
        // 2) intestazione con lunghezza enorme o sbagliata
        for len in [0u32, 1, 3, u32::MAX, u32::MAX - 3, 1 << 31] {
            let mut b = len.to_be_bytes().to_vec();
            b.extend_from_slice(br#"{"v":1}"#);
            let _ = decode(&b);
            let _ = eng.0.receive(&mut eng.1, &format!("h{len}"), &b, now);
        }
        // 3) messaggi ben formati con valori estremi, da un peer presentato
        let hello = Msg::Hello {
            name: "A".into(),
            platform: "x".into(),
            exams: vec![offer("esame")],
            reply: false,
            profile: None,
            again: false,
            digest: BTreeMap::new(),
        };
        let env =
            |msg: Msg, seq: u64, ts: i64| Envelope { v: 1, from: "A".into(), to: None, ts, seq, stored: false, msg };
        let _ = eng.0.receive(&mut eng.1, "hello", &encode(&env(hello, 1, now), &[]), now);
        let big = |rng: &mut fastrand::Rng| [0u32, 1, 2, u32::MAX, u32::MAX - 1, rng.u32(..)][rng.usize(0..6)];
        for k in 0..5000u64 {
            let msg = match rng.usize(0..8) {
                0 => Msg::File { exam: "esame".into(), path: rand_str(&mut rng), i: big(&mut rng), n: big(&mut rng) },
                1 => Msg::File {
                    exam: "esame".into(),
                    path: format!("progress/sessions/{}.json", rng.u8(..)),
                    i: rng.u32(0..4),
                    n: rng.u32(0..4),
                },
                2 => Msg::PackPart {
                    exam: "esame".into(),
                    sha: rand_str(&mut rng),
                    size: [0, 1, u64::MAX, rng.u64(..)][rng.usize(0..4)],
                    i: big(&mut rng),
                    n: big(&mut rng),
                },
                3 => Msg::PackGet { exam: "esame".into(), from: big(&mut rng), count: big(&mut rng) },
                4 => Msg::Get {
                    exam: "esame".into(),
                    paths: (0..rng.usize(0..50)).map(|_| rand_str(&mut rng)).collect(),
                },
                5 => Msg::Inv {
                    exam: "esame".into(),
                    files: (0..rng.usize(0..50)).map(|_| (rand_str(&mut rng), rand_str(&mut rng))).collect(),
                },
                6 => Msg::PackErr { exam: rand_str(&mut rng), error: rand_str(&mut rng) },
                _ => Msg::Rtc { kind: rand_str(&mut rng), sdp: rand_str(&mut rng) },
            };
            let payload: Vec<u8> = (0..rng.usize(0..2000)).map(|_| rng.u8(..)).collect();
            let ts = [now, now - 1, now + 10_000_000, i64::MIN, i64::MAX, 0][rng.usize(0..6)];
            let seq = [k + 2, 0, u64::MAX, rng.u64(..)][rng.usize(0..4)];
            let _ = eng.0.receive(&mut eng.1, &format!("m{k}"), &encode(&env(msg, seq, ts), &payload), now);
            if k % 97 == 0 {
                let _ = eng.0.tick(&mut eng.1, now + k as i64);
            }
        }
        // limiti: niente crescita senza fine dei file a pezzi e dei peer
        assert!(eng.0.partial.len() <= MAX_PARTIAL_FILES);
        assert!(eng.0.peers.len() <= MAX_TRACKED_PEERS);
        // nessun file scritto fuori da progress/
        assert!(eng.1.files.keys().all(|(_, p)| shareable_path(p)));
    }

    #[test]
    fn room_crypto() {
        let r1 = Room::derive("Giulia", "segreta-123");
        let r2 = Room::derive(" giulia ", "segreta-123");
        let r3 = Room::derive("giulia", "altra");
        assert_eq!(r1.tag, r2.tag);
        assert_ne!(r1.tag, r3.tag);
        let s = r1.seal(b"ciao");
        assert_eq!(r2.open(&s).unwrap(), b"ciao");
        assert!(r3.open(&s).is_none());
        assert!(r1.open("non base64!").is_none());
    }

    #[test]
    fn nostr_frames() {
        let s = Signer::new();
        let f = s.event("abc", "contenuto", 1_700_000_000);
        let v: serde_json::Value = serde_json::from_str(&f).unwrap();
        let ev = &v[1];
        // id = sha256 della serializzazione canonica (NIP-01)
        let ser = serde_json::to_string(&serde_json::json!([
            0,
            ev["pubkey"],
            ev["created_at"],
            ev["kind"],
            ev["tags"],
            ev["content"]
        ]))
        .unwrap();
        assert_eq!(ev["id"].as_str().unwrap(), sha256_hex(ser.as_bytes()));
        // firma BIP-340 valida
        use k256::schnorr::signature::hazmat::PrehashVerifier;
        let vk = k256::schnorr::VerifyingKey::from_bytes(
            &k256::FieldBytes::try_from(hex_dec(ev["pubkey"].as_str().unwrap()).as_slice()).unwrap(),
        )
        .unwrap();
        let sig = k256::schnorr::Signature::try_from(hex_dec(ev["sig"].as_str().unwrap()).as_slice()).unwrap();
        vk.verify_prehash(&hex_dec(ev["id"].as_str().unwrap()), &sig).unwrap();
        let relay = format!("[\"EVENT\",\"sub\",{}]", serde_json::to_string(ev).unwrap());
        assert_eq!(parse_relay(&relay).unwrap().1, "contenuto");
        let mut forged = ev.clone();
        forged["content"] = serde_json::json!("manomesso");
        assert!(parse_relay(&format!("[\"EVENT\",\"sub\",{}]", serde_json::to_string(&forged).unwrap())).is_none());
        assert!(parse_client_event(&serde_json::to_string(&serde_json::json!(["EVENT", forged])).unwrap()).is_none());
        assert!(parse_relay("[\"EOSE\",\"sub\"]").is_none());
        assert_eq!(relay_notice("[\"OK\",\"x\",false,\"rate-limited\"]").unwrap(), "rate-limited");
        assert!(subscribe("s", "abc", 5).contains("\"#t\":[\"abc\"]"));
        let req: serde_json::Value = serde_json::from_str(&subscribe("s", "abc", 5_000)).unwrap();
        assert_eq!(req[2]["since"], 5_000);
        assert_eq!(req[3]["since"], 0);
        assert!(is_eose(r#"["EOSE","tp"]"#));
        assert!(!is_eose(r#"["EVENT","tp",{}]"#));
        assert!(!is_eose("not json"));
        let (_, tag, content) = parse_client_event(&f).unwrap();
        assert_eq!((tag.as_str(), content.as_str()), ("abc", "contenuto"));
    }

    fn hex_dec(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    #[test]
    fn progress_and_pack_sync() {
        let room = Room::derive("u", "p");
        let mut a = (Engine::new("A", "Telefono", "android"), Mem::default());
        let mut b = (Engine::new("B", "Browser", "web"), Mem::default());
        // collegamento diretto aperto (i pacchetti passano solo da lì)
        a.0.nearby = true;
        b.0.nearby = true;
        a.1.exams = vec![offer("anat"), offer("solo-a")];
        b.1.exams = vec![offer("anat")];
        a.1.files.insert(("anat".into(), "progress/sessions/s1.json".into()), b"{\"a\":1}".to_vec());
        // file più grande di un pezzo
        a.1.files.insert(("anat".into(), "progress/sessions/big.json".into()), vec![b'x'; CHUNK * 2 + 10]);
        b.1.files.insert(("anat".into(), "progress/sessions/s2.json".into()), b"{\"b\":2}".to_vec());
        a.1.files.insert(("solo-a".into(), "progress/sessions/z.json".into()), b"{}".to_vec());
        a.1.pack = (0..(CHUNK * 20 + 123)).map(|i| (i % 251) as u8).collect();
        let first = a.0.start(&a.1, 1000);
        run(&mut a, &mut b, &room, first, 0);
        assert_eq!(a.1.files.get(&("anat".into(), "progress/sessions/s2.json".into())).unwrap(), b"{\"b\":2}");
        assert_eq!(b.1.files.get(&("anat".into(), "progress/sessions/s1.json".into())).unwrap(), b"{\"a\":1}");
        assert_eq!(b.1.files.get(&("anat".into(), "progress/sessions/big.json".into())).unwrap().len(), CHUNK * 2 + 10);
        // un esame che B non ha non viene mescolato
        assert!(!b.1.files.keys().any(|(e, _)| e == "solo-a"));
        assert_eq!(b.0.peers["A"].name, "Telefono");
        assert!(b.0.peers["A"].exams.iter().any(|e| e.id == "solo-a"));
        // B scarica il pacchetto di «solo-a», con messaggi persi lungo la strada
        let req = b.0.download("A", "solo-a", 2000);
        let mut queue_b = req;
        // le richieste partono da B: si invertono i ruoli nel giro
        let (mut bb, mut aa) = (b, a);
        let first: Vec<Out> = std::mem::take(&mut queue_b);
        run(&mut bb, &mut aa, &room, first, 7);
        assert_eq!(bb.1.imported.len(), 1);
        assert_eq!(bb.1.imported[0], aa.1.pack);
        assert!(bb.0.events.iter().any(|e| matches!(e, Event::PackDone { result: Ok(_), .. })));
    }

    #[test]
    fn progress_follow_a_pack_received() {
        // il computer non ha l'esame: l'elenco dei progressi del telefono arriva e viene scartato;
        // dopo aver ricevuto il pacchetto ci si ripresenta e i progressi passano
        let room = Room::derive("u", "p");
        let mut a = (Engine::new("A", "Telefono", "android"), Mem::default());
        let mut b =
            (Engine::new("B", "Computer", "linux"), Mem { installs: Some("anat".into()), ..Default::default() });
        a.0.direct_link("B", true);
        b.0.direct_link("A", true);
        a.1.exams = vec![offer("anat")];
        a.1.files.insert(("anat".into(), "progress/sessions/s1.json".into()), b"{\"a\":1}".to_vec());
        a.1.pack = vec![3u8; CHUNK + 5];
        let first = a.0.start(&a.1, 1000);
        run(&mut a, &mut b, &room, first, 0);
        assert!(b.1.files.is_empty());
        let req = b.0.download("A", "anat", 2000);
        let (mut bb, mut aa) = (b, a);
        run(&mut bb, &mut aa, &room, req, 0);
        assert_eq!(bb.1.imported.len(), 1);
        assert_eq!(bb.1.files.get(&("anat".into(), "progress/sessions/s1.json".into())).unwrap(), b"{\"a\":1}");
        // stessa cosa se il pacchetto arriva da un'altra strada (importato a mano)
        let mut c = (Engine::new("C", "Tablet", "android"), Mem::default());
        let first = c.0.start(&c.1, 3000);
        run(&mut c, &mut aa, &room, first, 0);
        assert!(c.1.files.is_empty());
        c.1.exams.push(offer("anat"));
        let again = c.0.exams_changed(&c.1);
        run(&mut c, &mut aa, &room, again, 0);
        assert!(c.1.files.contains_key(&("anat".into(), "progress/sessions/s1.json".into())));
    }

    #[test]
    fn locker_newest_wins_on_every_own_device() {
        let l = |at, skin: &str, abiti: &str| Locker { at, skin: skin.into(), abiti: abiti.into() };
        // vince il più recente, anche se toglie tutto
        assert!(l(20, "", "").replaces(&l(10, "drago", "cowboy")));
        assert!(!l(10, "drago", "").replaces(&l(20, "", "")));
        // a parità di istante uno solo dei due versi: i dispositivi finiscono uguali
        let (a, b) = (l(1, "kart", ""), l(1, "moto", "cowboy"));
        assert!(a.replaces(&b) != b.replaces(&a));
        assert!(!a.replaces(&a));
        // roba fuori misura no
        assert!(!l(99, &"x".repeat(40), "").replaces(&a));
        // viaggia nel profilo; quello delle versioni precedenti non ce l'ha
        let p = Profile { locker: Some(b.clone()), ..Default::default() };
        let back: Profile = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.locker, Some(b));
        assert_eq!(serde_json::from_str::<Profile>(r#"{"photo":"","at":0}"#).unwrap().locker, None);
        // scelto prima che si sincronizzasse: vale come il più vecchio, ma più di chi non ha scelto
        let old = crate::store::Settings { car_skin: "drago".into(), ..Default::default() };
        assert!(old.locker().replaces(&crate::store::Settings::default().locker()));
        assert_eq!(old.locker().at, 1);
    }

    #[test]
    fn profile_only_between_own_devices() {
        let room = Room::derive("u", "p");
        let foto = Profile { photo: "abc".into(), at: 50, uid: "u1".into(), ..Default::default() };
        let mut a =
            (Engine::new("A", "Telefono", "android"), Mem { profile: Some(foto.clone()), ..Default::default() });
        let mut b = (Engine::new("B", "Computer", "linux"), Mem::default());
        a.0.profile = true;
        b.0.profile = true;
        let first = a.0.start(&a.1, 1000);
        run(&mut a, &mut b, &room, first, 0);
        assert!(b.0.events.iter().any(|e| matches!(
            e,
            Event::Profile { from, profile, .. } if from == "A" && profile == &foto
        )));
        // cambio successivo: si ripresenta a chi c'è già
        a.1.profile = Some(Profile { photo: String::new(), at: 60, uid: "u1".into(), ..Default::default() });
        b.0.events.clear();
        let first = a.0.reannounce(&a.1);
        run(&mut a, &mut b, &room, first, 0);
        let expected = Profile { photo: String::new(), at: 60, uid: "u1".into(), ..Default::default() };
        assert!(b.0.events.iter().any(|e| matches!(
            e,
            Event::Profile { from, profile, .. } if from == "A" && profile == &expected
        )));
        // senza `profile` (condivisione, gruppi) non parte né si accetta
        let mut c = (Engine::new("C", "Altro", "web"), Mem { profile: Some(foto), ..Default::default() });
        let mut d = (Engine::new("D", "Altro", "web"), Mem::default());
        d.0.profile = true;
        let first = c.0.start(&c.1, 1000);
        run(&mut c, &mut d, &room, first, 0);
        assert!(!d.0.events.iter().any(|e| matches!(e, Event::Profile { .. })));
    }

    #[test]
    fn packs_never_ride_the_relays() {
        let room = Room::derive("u", "p");
        let mut a = (Engine::new("A", "Telefono", "android"), Mem::default());
        let mut b = (Engine::new("B", "Computer", "linux"), Mem::default());
        a.1.exams = vec![offer("anat")];
        a.1.pack = vec![5u8; CHUNK * 3];
        let first = a.0.start(&a.1, 1000);
        run(&mut a, &mut b, &room, first, 0);
        // nessun collegamento diretto: chi chiede vede subito «arriva come file», chi ha il
        // pacchetto apre l'esportazione; nessun pezzo parte
        let req = b.0.download("A", "anat", 2000);
        assert!(b.0.downloading().is_none());
        assert!(b.0.events.contains(&Event::PackViaFile { exam: "anat".into(), from: "A".into() }));
        assert!(req.iter().all(|o| matches!(o.msg, Msg::PackFile { .. })));
        let wire = b.0.wire_at(&req[0], 2000);
        let back = a.0.receive(&mut a.1, "ev-pf", &wire, 2000);
        assert!(back.is_empty());
        assert!(a.0.events.contains(&Event::PackExport { exam: "anat".into(), from: "B".into() }));
        // una versione precedente chiede i pezzi lo stesso: niente pezzi, solo l'errore «serve il file»
        let old = b.0.wire_at(&Out::new(Some("A"), Msg::PackGet { exam: "anat".into(), from: 0, count: 8 }), 2001);
        let back = a.0.receive(&mut a.1, "ev-pg", &old, 2001);
        assert!(back.iter().all(|o| !matches!(o.msg, Msg::PackPart { .. })));
        assert!(back.iter().any(|o| matches!(&o.msg, Msg::PackErr { error, .. } if error == NEEDS_FILE)));
        // collegamento diretto che cade a metà: il resto non passa dai relay
        b.0.direct_link("A", true);
        a.0.direct_link("B", true);
        b.0.events.clear();
        let _ = b.0.download("A", "anat", 3000);
        assert!(b.0.downloading().is_some());
        b.0.direct_link("A", false);
        assert!(b.0.downloading().is_none());
        assert!(b.0.events.contains(&Event::PackViaFile { exam: "anat".into(), from: "A".into() }));
        // i pezzi già in coda per la via diretta si riconoscono e non finiscono sui relay
        let part = Out {
            to: Some("B".into()),
            msg: Msg::PackPart { exam: "anat".into(), sha: "x".into(), size: 1, i: 0, n: 1 },
            payload: vec![1],
            stored: false,
            slot: String::new(),
        };
        assert!(is_bulk(&a.0.wire_at(&part, 3001)));
        assert!(!is_bulk(&a.0.wire_at(&Out::new(None, Msg::OwnCard), 3001)));
    }

    #[test]
    fn own_card_reaches_own_devices_and_never_goes_back() {
        let room = Room::derive("u", "p");
        let p1 = Profile { photo: "a".into(), at: 10, uid: "u1".into(), ..Default::default() };
        let mut a = (Engine::new("A", "Telefono", "android"), Mem { profile: Some(p1.clone()), ..Default::default() });
        let mut b = (Engine::new("B", "Computer", "linux"), Mem::default());
        a.0.profile = true;
        b.0.profile = true;
        let card = a.0.own_card(&a.1).expect("scheda");
        assert!(card.stored && card.payload.len() < 4096);
        let old = a.0.wire_at(&card, 1000);
        let p2 = Profile { photo: "b".into(), at: 20, uid: "u1".into(), ..Default::default() };
        a.1.profile = Some(p2.clone());
        let new = a.0.wire_at(&a.0.own_card(&a.1).unwrap(), 1100);
        // la più recente arriva prima (dal vivo), la vecchia dopo (ripetuta da un relay)
        let _ = b.0.receive(&mut b.1, "ev-new", &new, 1200);
        let _ = b.0.receive(&mut b.1, "ev-old", &old, 1201);
        let got: Vec<&Profile> =
            b.0.events
                .iter()
                .filter_map(|e| if let Event::Profile { profile, .. } = e { Some(profile) } else { None })
                .collect();
        assert_eq!(got, vec![&p2]);
        assert_eq!(b.0.events.iter().filter(|e| matches!(e, Event::OwnCardSeen { .. })).count(), 2);
        // scheda di 40 ore fa: vale ancora (48 ore sui relay)
        let mut c = (Engine::new("C", "Tablet", "android"), Mem::default());
        c.0.profile = true;
        let _ = c.0.receive(&mut c.1, "ev-new", &new, 1100 + 40 * 3600);
        assert!(c.0.events.iter().any(|e| matches!(e, Event::Profile { .. })));
        // fuori dai propri dispositivi (gruppi, condivisione) la scheda non vale
        let mut d = (Engine::new("D", "Altro", "web"), Mem::default());
        let _ = d.0.receive(&mut d.1, "ev-new", &new, 1200);
        assert!(d.0.events.is_empty());
        assert!(Engine::new("E", "x", "y").own_card(&a.1).is_none());
        // la presentazione periodica è leggera: il profilo solo all'arrivo e quando cambia
        let first = a.0.start(&a.1, 5000);
        assert!(matches!(&first[0].msg, Msg::Hello { profile: Some(_), .. }));
        run(&mut a, &mut b, &room, first, 0);
        assert!(matches!(&a.0.reannounce(&a.1)[0].msg, Msg::Hello { profile: Some(_), .. }));
        let tick = a.0.tick(&mut a.1, 100_000);
        assert!(tick.iter().any(|o| matches!(&o.msg, Msg::Hello { profile: None, .. })));
    }

    #[test]
    fn card_signer_is_stable_per_device_and_room() {
        let r1 = Room::derive("u", "p");
        let r2 = Room::derive("u", "q");
        assert_eq!(r1.card_signer(b"s1").pubkey(), r1.card_signer(b"s1").pubkey());
        assert_ne!(r1.card_signer(b"s1").pubkey(), r1.card_signer(b"s2").pubkey());
        assert_ne!(r1.card_signer(b"s1").pubkey(), r2.card_signer(b"s1").pubkey());
        let ev = r1.card_signer(b"s1").event_slot(KIND_CARD, &r1.tag, "all", "x", 100);
        assert!(ev.contains(&format!("[\"d\",\"{}:all\"]", r1.tag)));
        assert!(ev.contains(&format!("[\"expiration\",\"{}\"]", 100 + 48 * 3600)));
        assert!(parse_relay(&ev.replacen("[\"EVENT\",", "[\"EVENT\",\"s\",", 1)).is_some());
    }

    #[test]
    fn share_between_people() {
        let room = Room::derive("condivisione", "K7QM4TZP9WXR");
        let mut a = (Engine::new("A", "Anna", "android").share_only(vec!["anat".into()]), Mem::default());
        let mut b = (Engine::new("B", "Bruno", "web").share_only(vec![]), Mem::default());
        a.0.nearby = true;
        b.0.nearby = true;
        a.1.exams = vec![offer("anat"), offer("privato")];
        b.1.exams = vec![offer("anat")];
        a.1.files.insert(("anat".into(), "progress/sessions/s1.json".into()), b"{}".to_vec());
        b.1.files.insert(("anat".into(), "progress/sessions/s2.json".into()), b"{}".to_vec());
        a.1.pack = vec![7u8; CHUNK * 3];
        let first = a.0.start(&a.1, 1000);
        run(&mut a, &mut b, &room, first, 0);
        // nessun progresso passa, e si vede solo l'esame condiviso
        assert!(!b.1.files.contains_key(&("anat".into(), "progress/sessions/s1.json".into())));
        assert!(!a.1.files.contains_key(&("anat".into(), "progress/sessions/s2.json".into())));
        let offered: Vec<String> = b.0.peers["A"].exams.iter().map(|e| e.id.clone()).collect();
        assert_eq!(offered, vec!["anat".to_string()]);
        assert!(a.0.peers["B"].exams.is_empty());
        // l'esame non condiviso viene rifiutato anche se chiesto direttamente
        let first = b.0.download("A", "privato", 2000);
        let (mut bb, mut aa) = (b, a);
        run(&mut bb, &mut aa, &room, first, 0);
        assert!(bb.1.imported.is_empty());
        assert!(bb.0.events.iter().any(|e| matches!(e, Event::PackDone { result: Err(_), .. })));
        let first = bb.0.download("A", "anat", 3000);
        run(&mut bb, &mut aa, &room, first, 0);
        assert_eq!(bb.1.imported, vec![aa.1.pack.clone()]);
    }

    #[test]
    fn share_codes() {
        let c = share_code();
        assert_eq!(c.len(), 14);
        assert_eq!(normalize_code(&c.to_lowercase().replace('-', " ")), normalize_code(&c));
        assert_eq!(share_room(&c).tag, share_room(&c.to_lowercase()).tag);
        assert_ne!(share_code(), c);
    }

    #[test]
    fn rejects_unsafe_paths() {
        assert!(shareable_path("progress/sessions/a.json"));
        assert!(!shareable_path("progress/../settings.json"));
        assert!(!shareable_path("content/syllabus.json"));
        assert!(!shareable_path("progress//a.json"));
        assert!(!shareable_path("progress/a.txt"));
    }

    #[test]
    fn replay_rejected_after_seen_eviction() {
        let mut src = Engine::new("A", "Tel", "android");
        let mut dst = Engine::new("B", "PC", "linux");
        let mut host = Mem::default();
        let old = src.wire_at(&Out::new(None, Msg::Group(crate::group::Status::default())), 1000);
        assert!(!dst.receive(&mut host, "ev-old", &old, 1000).is_empty() || dst.events.len() == 1);
        dst.events.clear();
        // oltre 4000 eventi per espellere "ev-old" da seen_set
        for k in 1..=4050i64 {
            let msg = src.wire_at(&Out::new(None, Msg::Group(crate::group::Status::default())), 1000 + k);
            let _ = dst.receive(&mut host, &format!("ev-{k}"), &msg, 1000 + k);
        }
        dst.events.clear();
        // il vecchio messaggio con id diverso viene comunque bloccato dalla finestra anti-replay
        let _ = dst.receive(&mut host, "ev-replay", &old, 5050);
        assert!(dst.events.is_empty());
    }

    #[test]
    fn legacy_envelopes_until_the_peer_updates() {
        let mut dst = Engine::new("B", "PC", "linux");
        let mut host = Mem::default();
        // busta di una versione precedente: niente ts né seq
        let legacy = encode(
            &Envelope {
                v: 1,
                from: "A".into(),
                to: None,
                ts: 0,
                seq: 0,
                stored: false,
                msg: Msg::Group(crate::group::Status::default()),
            },
            &[],
        );
        let _ = dst.receive(&mut host, "ev-1", &legacy, 5000);
        assert_eq!(dst.events.len(), 1, "la versione vecchia si sente ancora");
        dst.events.clear();
        // A si aggiorna: da qui le buste vecchie (ripetute da qualcuno) non valgono più
        let mut src = Engine::new("A", "Tel", "android");
        let new = src.wire_at(&Out::new(None, Msg::Group(crate::group::Status::default())), 5001);
        let _ = dst.receive(&mut host, "ev-2", &new, 5001);
        assert_eq!(dst.events.len(), 1);
        dst.events.clear();
        let _ = dst.receive(&mut host, "ev-3", &legacy, 5002);
        assert!(dst.events.is_empty());
    }

    #[test]
    fn pack_part_rejects_oom_n() {
        let mut src = Engine::new("A", "Tel", "android");
        let mut dst = Engine::new("B", "PC", "linux");
        let mut host = Mem::default();
        dst.nearby = true;
        let _ = dst.download("A", "anat", 1000);
        let evil = src.wire_at(
            &Out {
                to: Some("B".into()),
                msg: Msg::PackPart { exam: "anat".into(), sha: "00".into(), size: 1, i: 0, n: u32::MAX },
                payload: vec![1],
                stored: false,
                slot: String::new(),
            },
            1000,
        );
        let _ = dst.receive(&mut host, "ev-oom", &evil, 1000);
        assert!(dst.events.is_empty());
    }

    #[test]
    fn forged_future_ts_cannot_silence_honest_device() {
        let mut victim = Engine::new("V", "V", "linux").share_only(vec![]);
        let mut honest = Engine::new("H", "H", "linux").share_only(vec![]);
        let mut attacker = Engine::new("H", "M", "linux").share_only(vec![]);
        let mut host = Mem::default();
        let now = 1_700_000_000i64;
        let msg = Out::new(None, Msg::Group(crate::group::Status::default()));
        let w0 = honest.wire_at(&msg, now);
        let _ = victim.receive(&mut host, "ev-0", &w0, now);
        assert_eq!(victim.events.len(), 1);
        victim.events.clear();
        // Un attaccante manda un messaggio forgiato a now + 899 con lo stesso from="H"
        let wf = attacker.wire_at(&msg, now + 899);
        let _ = victim.receive(&mut host, "ev-forged", &wf, now);
        victim.events.clear();
        // Il dispositivo onesto a now + 20 deve continuare a essere accettato!
        let w1 = honest.wire_at(&msg, now + 20);
        let _ = victim.receive(&mut host, "ev-1", &w1, now + 20);
        assert_eq!(victim.events.len(), 1, "un timestamp futuro forgiato non deve silenziare il dispositivo onesto");
    }

    #[test]
    fn peer_seq_evicts_instead_of_permanently_locking_out_new_peers() {
        let mut victim = Engine::new("V", "V", "linux").share_only(vec![]);
        let mut host = Mem::default();
        let now = 1_700_000_000i64;
        for i in 0..(MAX_TRACKED_PEERS + 10) {
            let mut fake = Engine::new(&format!("fake-{i}"), "F", "linux").share_only(vec![]);
            let w = fake.wire_at(&Out::new(None, Msg::Group(crate::group::Status::default())), now + i as i64);
            let _ = victim.receive(&mut host, &format!("ev-{i}"), &w, now + i as i64);
        }
        victim.events.clear();
        let mut legit = Engine::new("legit-new", "L", "linux").share_only(vec![]);
        let w = legit.wire_at(&Out::new(None, Msg::Group(crate::group::Status::default())), now + 2000);
        let _ = victim.receive(&mut host, "ev-legit", &w, now + 2000);
        assert_eq!(victim.events.len(), 1, "un nuovo peer deve poter entrare dopo eviction LRU");
    }

    #[test]
    fn relay_rewrap_with_new_event_id_is_deduplicated_by_content() {
        let mut dst = Engine::new("B", "PC", "linux");
        let mut host = Mem::default();
        let legacy = encode(
            &Envelope {
                v: 1,
                from: "A".into(),
                to: None,
                ts: 0,
                seq: 0,
                stored: false,
                msg: Msg::Group(crate::group::Status::default()),
            },
            &[],
        );
        let _ = dst.receive(&mut host, "ev-orig", &legacy, 5000);
        assert_eq!(dst.events.len(), 1);
        dst.events.clear();
        // Stesso contenuto ri-impacchettato dal relay con nuovo event_id: va scartato
        let _ = dst.receive(&mut host, "ev-rewrapped", &legacy, 5001);
        assert!(dst.events.is_empty(), "una copia ri-firmata dal relay non deve essere rieseguita");
    }

    /// La scheda per i propri dispositivi ha un limite e, se lo supera, non parte: con tre anni di
    /// studio tutti i giorni e un'agenda piena deve starci con margine.
    #[test]
    fn own_card_with_years_of_study_fits() {
        use crate::agenda::{Agenda, Call, Exam, Task, Topic};
        let day0 = chrono::NaiveDate::from_ymd_opt(2024, 1, 1).unwrap();
        // numeri senza regolarità, come quelli veri
        let mut x = 88_172_645_463_325_252u64;
        let mut rnd = |n: u64| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            x % n
        };
        let mut study = crate::group::DevLog::default();
        for d in 0..3 * 365u64 {
            let key = (day0 + chrono::Duration::days(d as i64)).format("%Y-%m-%d").to_string();
            let e = study.by_exam.entry(key.clone()).or_default();
            for _ in 0..3 {
                e.insert(format!("p-esame-{}", rnd(8)), 600 + rnd(7200));
            }
            let secs: u64 = e.values().sum();
            study.days.insert(key.clone(), secs);
            study.pts.insert(key.clone(), secs as f64 * (1.0 + rnd(1000) as f64 / 700.0));
            if d >= 3 * 365 - 49 {
                study.what.insert(key, (0..5).map(|i| (format!("Quiz · Argomento {i}"), rnd(3600))).collect());
            }
        }
        let mut agenda = Agenda::default();
        for i in 0..12 {
            let at = 1_800_000_000 + rnd(9_000_000) as i64;
            let mut e = Exam { name: format!("Esame numero {i}"), at, ..Default::default() };
            for c in 0..4 {
                e.calls.insert(
                    format!("{:x}", rnd(1 << 40)),
                    Call { date: format!("2027-0{}-11", c + 1), at, ..Default::default() },
                );
            }
            for t in 0..40 {
                e.topics.insert(
                    format!("{:x}", rnd(1 << 40)),
                    Topic { name: format!("Capitolo {t}"), at, ..Default::default() },
                );
                let day = format!("2027-01-{:02}", 1 + t % 28);
                e.tasks.insert(format!("{:x}", rnd(1 << 40)), Task { day, minutes: 60, at, ..Default::default() });
            }
            agenda.exams.insert(format!("{:x}", rnd(1 << 40)), e);
        }
        let size = |p: &Profile| deflate(&serde_json::to_vec(p).unwrap()).len();
        let p = Profile { study: Some(study.clone()), agenda: Some(agenda), ..Default::default() };
        let bare = Profile {
            study: Some(crate::group::DevLog { by_exam: Default::default(), ..study }),
            ..Default::default()
        };
        println!("scheda: {} byte, senza agenda né esami {}", size(&p), size(&bare));
        assert!(size(&p) < MAX_OWN_CARD * 3 / 4, "{} byte", size(&p));
    }

    #[test]
    fn packs_cache_caps_expires_and_clears() {
        let mut eng = Engine::new("A", "PC", "linux");
        let mut sender = Engine::new("B", "Tel", "android");
        let mut host =
            Mem { exams: vec![offer("e1"), offer("e2"), offer("e3")], pack: vec![1, 2, 3], ..Default::default() };
        eng.direct.insert("B".into());
        for (id, t) in [("e1", 100), ("e2", 101), ("e3", 102)] {
            let wire = sender.wire_at(&Out::new(Some("A"), Msg::PackGet { exam: id.into(), from: 0, count: 1 }), t);
            let _ = eng.receive(&mut host, &format!("ev-{t}"), &wire, t);
        }
        // tetto massimo di 2 pacchetti: e1 è stato rimosso
        assert_eq!(eng.packs.len(), 2);
        assert!(!eng.packs.contains_key("e1"));
        assert!(eng.packs.contains_key("e2") && eng.packs.contains_key("e3"));
        // TTL 120 s in tick()
        let _ = eng.tick(&mut host, 221);
        assert!(!eng.packs.contains_key("e2"));
        assert!(eng.packs.contains_key("e3"));
        // invalidazione immediata su exams_changed()
        let _ = eng.exams_changed(&host);
        assert!(eng.packs.is_empty());
    }
}

#[cfg(test)]
#[path = "sync_chaos.rs"]
mod sync_chaos;
