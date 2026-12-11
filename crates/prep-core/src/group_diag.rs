//! Diagnostica dei gruppi: chi si fa sentire, cosa viene accettato e cosa scartato (con il
//! motivo), in un testo da copiare quando un membro non si vede o i punti non si aggiornano.
//! Niente chiavi, codici o password: utenti e dispositivi compaiono come sigle corte (le stesse
//! su tutti i telefoni, così due diagnostiche si confrontano).

use std::collections::BTreeMap;

use crate::group::{Group, State};

/// Finestra dei conteggi (secondi).
pub const WINDOW: i64 = 3600;
/// Voci al più (dispositivi × motivi): un gruppo rumoroso non fa crescere la memoria.
const MAX_KEYS: usize = 256;

/// Sigla corta e stabile di un id (utente o dispositivo): 4 cifre esadecimali dell'hash.
pub fn short(id: &str) -> String {
    if id.is_empty() {
        return "----".into();
    }
    crate::p2p::sha256_hex(id.as_bytes())[..4].to_string()
}

/// Impronta corta di una chiave del gruppo: 4 cifre esadecimali di un hash con un prefisso
/// proprio. Due dispositivi con la stessa epoca e impronte diverse hanno chiavi diverse; dalle
/// 4 cifre non si risale alla chiave.
pub fn key_tag(key: &str) -> String {
    if key.is_empty() {
        return "----".into();
    }
    let mut b = b"tp-diag-key\0".to_vec();
    b.extend_from_slice(key.as_bytes());
    crate::p2p::sha256_hex(&b)[..4].to_string()
}

/// Ultimo messaggio arrivato da un dispositivo.
#[derive(Debug, Default, Clone)]
struct Last {
    /// quando è stato scritto (orologio di chi lo manda)
    ts: i64,
    /// conservato dai relay (scheda o avviso) e non dal vivo
    stored: bool,
    /// cosa era (sigillato di quale epoca e chiave, impostazioni, consegna…)
    what: String,
}

/// Conteggi dell'ultima ora, per dispositivo che manda.
#[derive(Debug, Default, Clone)]
pub struct Diag {
    /// dispositivo → (messaggi arrivati, ultimo arrivo)
    heard: BTreeMap<String, (u32, i64)>,
    /// dispositivo → stati accettati, ultimo istante
    ok: BTreeMap<String, (u32, i64)>,
    /// (dispositivo, motivo) → (quante volte, ultima volta)
    drops: BTreeMap<(String, &'static str), (u32, i64)>,
    /// gruppo a cui si riferiscono i conteggi
    group: String,
    /// dispositivo → ultimo messaggio (scritto quando, dal vivo o dai relay, cosa)
    last: BTreeMap<String, Last>,
    /// (dispositivo, tipo di messaggio) → (quante volte, ultima volta)
    kinds: BTreeMap<(String, String), (u32, i64)>,
}

fn bump<K: Ord + Clone>(m: &mut BTreeMap<K, (u32, i64)>, k: K, now: i64) {
    if m.len() >= MAX_KEYS && !m.contains_key(&k) {
        // fa posto togliendo la voce sentita meno di recente
        if let Some(old) = m.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| k.clone()) {
            m.remove(&old);
        }
    }
    let e = m.entry(k).or_insert((0, now));
    if now - e.1 > WINDOW {
        e.0 = 0;
    }
    e.0 = e.0.saturating_add(1);
    e.1 = now;
}

impl Diag {
    /// Un messaggio del gruppo arrivato da `dev` (prima di sapere se vale).
    pub fn heard(&mut self, dev: &str, now: i64) {
        bump(&mut self.heard, dev.to_string(), now);
    }
    /// Busta di un messaggio di `dev`: quando l'ha scritto e se arriva conservato dai relay.
    pub fn envelope(&mut self, dev: &str, ts: i64, stored: bool) {
        if self.last.len() >= MAX_KEYS && !self.last.contains_key(dev) {
            return;
        }
        let e = self.last.entry(dev.to_string()).or_default();
        e.ts = ts;
        e.stored = stored;
        e.what.clear();
    }
    /// Cosa ha mandato `dev` (dopo [`Diag::envelope`]): «sigillato epoca 6 · chiave a1b2»…
    pub fn kind(&mut self, dev: &str, what: String, now: i64) {
        if let Some(e) = self.last.get_mut(dev) {
            e.what = what.clone();
        }
        bump(&mut self.kinds, (dev.to_string(), what), now);
    }
    /// Tipi di messaggio dell'ultima ora di `dev`, i più frequenti prima.
    fn kinds_of(&self, dev: &str, now: i64) -> Vec<(&str, u32)> {
        let mut v: Vec<(&str, u32)> = self
            .kinds
            .iter()
            .filter(|((d, _), (_, at))| d == dev && now - at <= WINDOW)
            .map(|((_, w), (n, _))| (w.as_str(), *n))
            .collect();
        v.sort_by_key(|b| std::cmp::Reverse(b.1));
        v
    }
    /// Righe di dettaglio di un dispositivo: ultimo messaggio, tipi arrivati, scarti.
    fn detail(&self, out: &mut String, dev: &str, now: i64) {
        if let Some(l) = self.last.get(dev).filter(|l| l.ts > 0) {
            let how = if l.stored { "dai relay" } else { "dal vivo" };
            let what = if l.what.is_empty() { "stato".to_string() } else { l.what.clone() };
            out.push_str(&format!("     ultimo: {what} · {how}, scritto {}\n", ago(now, l.ts.min(now))));
        }
        let kinds = self.kinds_of(dev, now);
        if !kinds.is_empty() {
            let v: Vec<String> = kinds.iter().take(5).map(|(w, n)| format!("{w} ×{n}")).collect();
            out.push_str(&format!("     arrivati: {}\n", v.join(" · ")));
        }
        for (why, n) in self.drops_of(dev, now) {
            out.push_str(&format!("     ⚠ {n}× {why}\n"));
        }
    }
    /// Uno stato dal vivo di `dev` accettato.
    pub fn ok(&mut self, dev: &str, now: i64) {
        bump(&mut self.ok, dev.to_string(), now);
    }
    /// Un messaggio di `dev` scartato, con il motivo (frase breve).
    pub fn drop(&mut self, dev: &str, why: &'static str, now: i64) {
        bump(&mut self.drops, (dev.to_string(), why), now);
    }
    /// Riparte da zero quando si passa a un altro gruppo (le sigle di un gruppo non si mescolano).
    pub fn for_group(&mut self, code: &str) {
        if self.group != code {
            *self = Diag { group: code.to_string(), ..Diag::default() };
        }
    }
    fn recent<'a>(m: &'a BTreeMap<String, (u32, i64)>, dev: &str, now: i64) -> Option<&'a (u32, i64)> {
        m.get(dev).filter(|v| now - v.1 <= WINDOW)
    }
    /// Scarti dell'ultima ora di `dev`, i più frequenti prima.
    pub fn drops_of(&self, dev: &str, now: i64) -> Vec<(&'static str, u32)> {
        let mut v: Vec<(&'static str, u32)> = self
            .drops
            .iter()
            .filter(|((d, _), (_, at))| d == dev && now - at <= WINDOW)
            .map(|((_, why), (n, _))| (*why, *n))
            .collect();
        v.sort_by_key(|b| std::cmp::Reverse(b.1));
        v
    }
    /// Scarti dell'ultima ora: in tutto e il dispositivo che ne ha di più.
    pub fn dropped(&self, now: i64) -> (u32, Option<String>) {
        let mut per: BTreeMap<&str, u32> = BTreeMap::new();
        for ((d, _), (n, at)) in &self.drops {
            if now - at <= WINDOW {
                *per.entry(d.as_str()).or_default() += n;
            }
        }
        let total = per.values().sum();
        let top = per.into_iter().max_by_key(|(_, n)| *n).map(|(d, _)| d.to_string());
        (total, top)
    }
    /// Dispositivi sentiti nell'ultima ora.
    fn devices(&self, now: i64) -> Vec<&String> {
        self.heard.iter().filter(|(_, v)| now - v.1 <= WINDOW).map(|(d, _)| d).collect()
    }
}

fn ago(now: i64, at: i64) -> String {
    let s = (now - at).max(0);
    if s < 90 {
        format!("{s} s fa")
    } else if s < 5400 {
        format!("{} min fa", s / 60)
    } else if s < 172_800 {
        format!("{} h fa", s / 3600)
    } else {
        format!("{} g fa", s / 86400)
    }
}

fn state_word(s: State) -> &'static str {
    match s {
        State::Idle => "al paddock",
        State::Studying => "in pista",
        State::Pause => "ai box",
    }
}

/// Il testo della diagnostica del gruppo `g` visto da questo dispositivo (`me` utente, `my_dev`
/// dispositivo). Le righe dell'app (versione, relay) vanno sopra.
/// Nome di chi usa un dispositivo (o la sua sigla corta se non è tra i membri).
pub fn who(g: &Group, dev: &str) -> String {
    g.members
        .values()
        .find(|m| m.devices.contains_key(dev))
        .map(|m| m.status.name.clone())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| short(dev))
}

pub fn report(g: &Group, d: &Diag, me: &str, my_dev: &str, now: i64) -> String {
    let mut out = String::new();
    let admin = !g.admin_sk.is_empty();
    let role = if g.admin == me { "amministratore" } else { "membro" };
    if g.closed() {
        let mine = if g.key.is_empty() {
            "nessuna".to_string()
        } else {
            format!("epoca {} · impronta {}", g.epoch, key_tag(&g.key))
        };
        out.push_str(&format!("Gruppo su approvazione · mia chiave: {mine}"));
        if g.key_hint > g.epoch {
            out.push_str(&format!(" · visti sigillati di epoca {}", g.key_hint));
        }
        out.push('\n');
    } else {
        out.push_str("Gruppo aperto\n");
    }
    out.push_str(&format!(
        "Io: {role} · utente {} · dispositivo {} · amministratore {}{}\n",
        short(me),
        short(my_dev),
        short(&g.admin),
        if admin { " · ho la sua chiave di firma" } else { "" }
    ));
    if g.info_at > 0 {
        out.push_str(&format!(
            "Impostazioni firmate {} · epoca annunciata {}{}\n",
            ago(now, g.info_at.min(now)),
            g.info_epoch,
            if g.admin_sig.is_empty() { " · senza firma" } else { "" }
        ));
    }
    let removed: Vec<String> = g.removed.iter().map(|u| short(u)).collect();
    out.push_str(&format!(
        "Rimossi: {} · richieste in attesa: {} · chiavi dei membri: {}\n",
        if removed.is_empty() { "nessuno".to_string() } else { removed.join(", ") },
        g.requests.len(),
        g.member_pks.len()
    ));
    // stato delle chiavi: cosa si sta aspettando
    let mut wait: Vec<String> = Vec::new();
    if g.rekey_due {
        wait.push(if g.rekey_due_at > 0 {
            format!("cambio di chiave da fare (deciso {})", ago(now, g.rekey_due_at))
        } else {
            "cambio di chiave da fare".to_string()
        });
    }
    if g.heal_ask {
        wait.push("richiesta della chiave da mandare".to_string());
    }
    if g.heal_at > 0 {
        wait.push(format!("ultimo tentativo di rimettere d'accordo le chiavi {}", ago(now, g.heal_at)));
    }
    if admin && !g.key_pks.is_empty() {
        wait.push(format!("chiave attuale consegnata a {} chiavi", g.key_pks.len()));
    }
    if !wait.is_empty() {
        out.push_str(&format!("Chiavi: {}\n", wait.join(" · ")));
    }
    // consegne conservate (si ripetono a chi ha perso la chiave)
    if !g.keys_log.is_empty() {
        let me_pk = crate::gate::public_of(&g.my_sk).unwrap_or_default();
        let v: Vec<String> = g
            .keys_log
            .iter()
            .rev()
            .take(6)
            .map(|k| {
                let t = k
                    .boxes
                    .iter()
                    .find(|b| b.to == me_pk)
                    .and_then(|b| crate::gate::open_box(&g.code, &g.my_sk, k.epoch, b))
                    .map(|key| format!("impronta {}", key_tag(&key)))
                    .unwrap_or_else(|| "non per me".into());
                format!("epoca {} · {t} · {} caselle · {}", k.epoch, k.boxes.len(), ago(now, k.at.min(now)))
            })
            .collect();
        out.push_str(&format!("Consegne di chiave conservate ({}):\n", g.keys_log.len()));
        for l in v {
            out.push_str(&format!("   {l}\n"));
        }
    }
    if admin {
        if !g.roster.is_empty() {
            let mut v: Vec<(&String, &crate::group::Mark)> = g.roster.iter().collect();
            v.sort_by_key(|b| std::cmp::Reverse(b.1.at));
            let v: Vec<String> = v
                .iter()
                .take(12)
                .map(|(u, m)| {
                    format!("{} {} {}", short(u), if m.out { "tolto" } else { "riammesso" }, ago(now, m.at.min(now)))
                })
                .collect();
            out.push_str(&format!("Decisioni: {}\n", v.join(" · ")));
        }
        out.push_str(&format!(
            "Chiavi di chi è tolto: {} · chiavi da verificare: {} · richieste rifiutate: {}\n",
            g.out_pks.len(),
            g.doubt.len(),
            g.refused.len()
        ));
        for r in &g.requests {
            out.push_str(&format!(
                "   richiesta: {} ({}) · aspetta da {}{}\n",
                r.name,
                short(&r.uid),
                ago(now, r.since.min(now)),
                if g.was_member(&r.uid) { " · era già nel gruppo" } else { "" }
            ));
        }
        // chiavi di utenti che non compaiono tra i membri
        let mut orphans: BTreeMap<&str, u32> = BTreeMap::new();
        for u in g.member_pks.values() {
            if u != me && !g.members.contains_key(u) {
                *orphans.entry(u.as_str()).or_default() += 1;
            }
        }
        if !orphans.is_empty() {
            let v: Vec<String> = orphans.iter().map(|(u, n)| format!("{} ×{n}", short(u))).collect();
            out.push_str(&format!("Chiavi di utenti non tra i membri: {}\n", v.join(" · ")));
        }
    }
    out.push_str(&format!("\nMembri ({})\n", g.members.len()));
    let mut seen_devs: Vec<&str> = vec![my_dev];
    let mut members: Vec<(&String, &crate::group::Member)> = g.members.iter().collect();
    members.sort_by_key(|b| std::cmp::Reverse(b.1.last_seen));
    for (uid, m) in members {
        let mine = uid == me;
        let name = if m.status.name.is_empty() { "?" } else { m.status.name.as_str() };
        let mut head = format!("• {name}{} · {}", if mine { " (io)" } else { "" }, short(uid));
        if admin {
            let n = g.member_pks.values().filter(|u| *u == uid).count();
            head.push_str(&format!(" · {n} {}", if n == 1 { "chiave nota" } else { "chiavi note" }));
            if let Some(mk) = g.roster.get(uid.as_str()) {
                head.push_str(&format!(
                    " · {} {}",
                    if mk.out { "tolto" } else { "riammesso" },
                    ago(now, mk.at.min(now))
                ));
            }
        }
        out.push_str(&head);
        out.push('\n');
        for (dev, ds) in &m.devices {
            seen_devs.push(dev);
            if dev == my_dev {
                continue;
            }
            let how = if ds.from_card { "scheda" } else { "dal vivo" };
            let mut line = format!(
                "   {} · {how} {} · {}",
                short(dev),
                ago(now, ds.status.at.min(now)),
                state_word(ds.status.state)
            );
            if ds.skew.abs() >= 30 {
                line.push_str(&format!(" · orologio {:+} s", -ds.skew));
            }
            if let Some((n, at)) = Diag::recent(&d.heard, dev, now) {
                line.push_str(&format!(" · sentito {n}× (ultimo {})", ago(now, *at)));
            }
            if let Some((n, _)) = Diag::recent(&d.ok, dev, now) {
                line.push_str(&format!(" · {n} stati accettati"));
            }
            out.push_str(&line);
            out.push('\n');
            d.detail(&mut out, dev, now);
        }
    }
    // chi si fa sentire ma non compare tra i membri (o con un dispositivo che non risulta)
    let strangers: Vec<&String> = d.devices(now).into_iter().filter(|dv| !seen_devs.contains(&dv.as_str())).collect();
    if !strangers.is_empty() {
        out.push_str("\nSentiti ma non tra i membri\n");
        for dev in strangers {
            let (n, at) = Diag::recent(&d.heard, dev, now).copied().unwrap_or((0, now));
            out.push_str(&format!("   {} · sentito {n}× (ultimo {})\n", short(dev), ago(now, at)));
            d.detail(&mut out, dev, now);
        }
    }
    let (total, _) = d.dropped(now);
    out.push_str(&format!("\nScartati nell'ultima ora: {total}\n"));
    if !g.events.is_empty() {
        out.push_str("\nUltimi eventi (i più recenti in alto)\n");
        for (at, what, n) in g.events.iter().rev().take(25) {
            let times = if *n > 1 { format!(" ({n}×)") } else { String::new() };
            out.push_str(&format!("   {} · {what}{times}\n", ago(now, (*at).min(now))));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::group::{DevStatus, Member, Status};

    #[test]
    fn report_lists_members_drops_and_strangers_without_secrets() {
        let now = 1_800_000_000;
        let mut g = Group {
            code: "CODICESEGRETO".into(),
            admin: "ua".into(),
            key: "k".repeat(64),
            epoch: 4,
            ..Default::default()
        };
        let mut m = Member::default();
        m.status.name = "Bruno".into();
        m.devices.insert(
            "db".into(),
            DevStatus {
                status: Status { at: now - 20, state: State::Studying, ..Default::default() },
                last_seen: now - 20,
                ..Default::default()
            },
        );
        g.members.insert("ub".into(), m);
        let mut d = Diag::default();
        for _ in 0..3 {
            d.heard("db", now - 5);
            d.drop("db", "chiave vecchia", now - 5);
        }
        d.ok("db", now - 20);
        d.heard("dx", now - 10);
        d.drop("dx", "utente tra i rimossi", now - 10);
        let r = report(&g, &d, "ua", "da", now);
        assert!(r.contains("Bruno") && r.contains(&short("db")) && r.contains("3× chiave vecchia"));
        assert!(r.contains("dal vivo 20 s fa") && r.contains("in pista"));
        assert!(r.contains("Sentiti ma non tra i membri") && r.contains(&short("dx")));
        assert!(r.contains("Scartati nell'ultima ora: 4"));
        assert!(!r.contains("CODICESEGRETO") && !r.contains(&"k".repeat(64)), "niente codice né chiave");
        // un'ora dopo i conteggi spariscono
        let later = report(&g, &d, "ua", "da", now + WINDOW + 10);
        assert!(later.contains("Scartati nell'ultima ora: 0") && !later.contains("⚠"));
        assert_eq!(d.dropped(now), (4, Some("db".into())));
    }

    #[test]
    fn report_shows_envelopes_key_tags_and_events_without_secrets() {
        let now = 1_800_000_000;
        let key = "f".repeat(64);
        let mut g = Group {
            code: "CODICESEGRETO".into(),
            admin: "ua".into(),
            key: key.clone(),
            epoch: 6,
            ..Default::default()
        };
        g.note(now - 100, "chiave nuova creata: epoca 6");
        g.note(now - 50, "richiesta di entrare da Bruno");
        g.note(now - 40, "richiesta di entrare da Bruno");
        let mut d = Diag::default();
        d.envelope("dx", now - 15 * 3600, true);
        d.heard("dx", now - 5);
        d.kind("dx", "sigillato epoca 6 · chiave ab12".into(), now - 5);
        d.drop("dx", "sigillato che non si apre", now - 5);
        let r = report(&g, &d, "ua", "da", now);
        assert!(r.contains(&format!("epoca 6 · impronta {}", key_tag(&key))), "{r}");
        assert!(r.contains("ultimo: sigillato epoca 6 · chiave ab12 · dai relay, scritto 15 h fa"), "{r}");
        assert!(r.contains("arrivati: sigillato epoca 6 · chiave ab12 ×1"), "{r}");
        assert!(r.contains("richiesta di entrare da Bruno (2×)"), "eventi uguali di fila: {r}");
        let a = r.find("richiesta di entrare").unwrap();
        let b = r.find("chiave nuova creata").unwrap();
        assert!(a < b, "i più recenti in alto");
        assert!(!r.contains("CODICESEGRETO") && !r.contains(&key), "niente codice né chiave");
        assert_ne!(key_tag("a"), key_tag("b"));
        assert_eq!(key_tag(&key).len(), 4);
    }

    #[test]
    fn short_ids_are_stable_and_short() {
        assert_eq!(short("abc"), short("abc"));
        assert_ne!(short("abc"), short("abd"));
        assert_eq!(short("abc").len(), 4);
        assert_eq!(short(""), "----");
    }
}
