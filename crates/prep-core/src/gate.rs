//! Ingresso nei gruppi su approvazione: crittografia.
//!
//! Il codice del gruppo apre solo la stanza (la «sala d'attesa»): chi lo ha può chiedere di
//! entrare (`JoinReq`, firmata con una chiave sua) ma non legge niente. Stati, schede, avvisi e
//! impostazioni viaggiano sigillati con la **chiave del gruppo**, che hanno solo i membri
//! accettati. L'amministratore la manda a chi accetta in una `Grant`: cifrata con uno scambio
//! di chiavi (ECDH su secp256k1, chiave effimera) verso la chiave pubblica della richiesta e
//! firmata con la chiave dell'amministratore. Quando toglie qualcuno cambia la chiave (nuova
//! «epoca») e la manda ai membri rimasti in un `Rekey`.

use base64::Engine as _;
use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use k256::elliptic_curve::point::AffineCoordinates;
use k256::schnorr::{SigningKey, VerifyingKey};
use sha2::{Digest, Sha256};

pub(crate) fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub(crate) fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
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

/// Nuova coppia di chiavi `(privata, pubblica)` in esadecimale (BIP-340, pubblica x-only).
pub fn keypair() -> (String, String) {
    loop {
        let b: [u8; 32] = random();
        if let Ok(sk) = SigningKey::from_bytes(&k256::FieldBytes::from(b)) {
            return (hex(&b), hex(&sk.verifying_key().to_bytes()));
        }
    }
}

/// Chiave pubblica di una privata (esadecimale).
pub fn public_of(sk_hex: &str) -> Option<String> {
    let sk = signing(sk_hex)?;
    Some(hex(&sk.verifying_key().to_bytes()))
}

/// Nuova chiave di gruppo (32 byte casuali, esadecimale).
pub fn new_group_key() -> String {
    hex(&random::<32>())
}

fn signing(sk_hex: &str) -> Option<SigningKey> {
    let b: [u8; 32] = unhex(sk_hex)?;
    SigningKey::from_bytes(&k256::FieldBytes::from(b)).ok()
}

fn verifying(pk_hex: &str) -> Option<VerifyingKey> {
    let b: [u8; 32] = unhex(pk_hex)?;
    VerifyingKey::from_bytes(&k256::FieldBytes::from(b)).ok()
}

/// Segreto condiviso: coordinata x di `sk · PK`. Con le chiavi x-only (BIP-340) entrambe le
/// parti usano il punto con y pari, quindi il risultato coincide dai due lati.
fn ecdh(sk_hex: &str, pk_hex: &str) -> Option<[u8; 32]> {
    let sk = signing(sk_hex)?;
    let pk = verifying(pk_hex)?;
    let p = (k256::ProjectivePoint::from(*pk.as_affine()) * sk.as_nonzero_scalar().as_ref()).to_affine();
    let x = p.x();
    let mut out = [0u8; 32];
    out.copy_from_slice(x.as_slice());
    Some(out)
}

pub(crate) fn sign(sk_hex: &str, digest: &[u8; 32]) -> Option<String> {
    let sk = signing(sk_hex)?;
    let aux: [u8; 32] = random();
    Some(hex(&sk.sign_raw(digest, &aux).ok()?.to_bytes()))
}

pub(crate) fn verify(pk_hex: &str, digest: &[u8; 32], sig_hex: &str) -> bool {
    use k256::schnorr::signature::hazmat::PrehashVerifier;
    let (Some(pk), Some(sig)) = (verifying(pk_hex), unhex::<64>(sig_hex)) else {
        return false;
    };
    let Ok(sig) = k256::schnorr::Signature::try_from(sig.as_slice()) else {
        return false;
    };
    pk.verify_prehash(digest, &sig).is_ok()
}

/// Impronta di una sequenza di campi, con etichetta di dominio e lunghezze (niente ambiguità).
pub(crate) fn digest(label: &str, parts: &[&[u8]]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(label.as_bytes());
    h.update([0u8]);
    for p in parts {
        h.update((p.len() as u32).to_be_bytes());
        h.update(p);
    }
    h.finalize().into()
}

fn seal_with(key: &[u8; 32], plain: &[u8]) -> String {
    let nonce: [u8; 24] = random();
    let ct = XChaCha20Poly1305::new(key.into()).encrypt(XNonce::from_slice(&nonce), plain).expect("cifratura");
    base64::engine::general_purpose::STANDARD.encode([nonce.as_slice(), &ct].concat())
}

fn open_with(key: &[u8; 32], sealed: &str) -> Option<Vec<u8>> {
    let raw = base64::engine::general_purpose::STANDARD.decode(sealed.trim()).ok()?;
    if raw.len() < 24 + 16 {
        return None;
    }
    let (nonce, ct) = raw.split_at(24);
    XChaCha20Poly1305::new(key.into()).decrypt(XNonce::from_slice(nonce), ct).ok()
}

/// Chiave di cifratura dei messaggi del gruppo per un'epoca (dalla chiave del gruppo).
fn group_cipher(code: &str, key_hex: &str, epoch: u32) -> Option<[u8; 32]> {
    let key: [u8; 32] = unhex(key_hex)?;
    Some(digest("tp-group-seal-v1", &[code.as_bytes(), &key, &epoch.to_be_bytes()]))
}

/// Sigilla un messaggio per i membri (chi ha la chiave del gruppo di quell'epoca).
pub fn seal(code: &str, key_hex: &str, epoch: u32, plain: &[u8]) -> Option<String> {
    Some(seal_with(&group_cipher(code, key_hex, epoch)?, plain))
}

/// Apre un messaggio sigillato; `None` se non è di questo gruppo, di questa epoca o è alterato.
pub fn open(code: &str, key_hex: &str, epoch: u32, sealed: &str) -> Option<Vec<u8>> {
    open_with(&group_cipher(code, key_hex, epoch)?, sealed)
}

// ---------- richiesta di ingresso ----------

/// Impronta firmata di una richiesta: lega codice, chiave, utente, nome, foto e istante.
pub fn join_digest(code: &str, pk: &str, uid: &str, name: &str, photo: &str, at: i64) -> [u8; 32] {
    digest(
        "tp-join-req-v1",
        &[code.as_bytes(), pk.as_bytes(), uid.as_bytes(), name.as_bytes(), photo.as_bytes(), &at.to_be_bytes()],
    )
}

pub fn sign_join(sk: &str, code: &str, uid: &str, name: &str, photo: &str, at: i64) -> Option<(String, String)> {
    let pk = public_of(sk)?;
    let sig = sign(sk, &join_digest(code, &pk, uid, name, photo, at))?;
    Some((pk, sig))
}

#[allow(clippy::too_many_arguments)]
pub fn verify_join(code: &str, pk: &str, uid: &str, name: &str, photo: &str, at: i64, sig: &str) -> bool {
    verify(pk, &join_digest(code, pk, uid, name, photo, at), sig)
}

// ---------- chiave del gruppo verso un membro ----------

/// La chiave del gruppo cifrata per un solo destinatario (`to`, chiave pubblica della sua
/// richiesta): `eph` è la chiave pubblica effimera dello scambio.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct KeyBox {
    pub to: String,
    pub eph: String,
    pub data: String,
}

fn box_cipher(code: &str, to: &str, eph: &str, epoch: u32, shared: &[u8; 32]) -> [u8; 32] {
    digest("tp-group-keybox-v1", &[code.as_bytes(), to.as_bytes(), eph.as_bytes(), &epoch.to_be_bytes(), shared])
}

/// Cifra la chiave del gruppo `key_hex` (epoca `epoch`) per `to`.
pub fn key_box(code: &str, to: &str, epoch: u32, key_hex: &str) -> Option<KeyBox> {
    verifying(to)?;
    let (esk, eph) = keypair();
    let shared = ecdh(&esk, to)?;
    let data = seal_with(&box_cipher(code, to, &eph, epoch, &shared), key_hex.as_bytes());
    Some(KeyBox { to: to.to_string(), eph, data })
}

/// Apre una `KeyBox` con la propria chiave privata: la chiave del gruppo.
pub fn open_box(code: &str, my_sk: &str, epoch: u32, b: &KeyBox) -> Option<String> {
    let me = public_of(my_sk)?;
    if me != b.to {
        return None;
    }
    let shared = ecdh(my_sk, &b.eph)?;
    let plain = open_with(&box_cipher(code, &b.to, &b.eph, epoch, &shared), &b.data)?;
    let key = String::from_utf8(plain).ok()?;
    unhex::<32>(&key).map(|_| key)
}

/// Impronta firmata dall'amministratore per consegnare la chiave (a uno o a più membri):
/// lega codice, epoca, istante e ogni scatola.
pub fn boxes_digest(code: &str, epoch: u32, at: i64, boxes: &[KeyBox]) -> [u8; 32] {
    let mut parts: Vec<Vec<u8>> =
        vec![code.as_bytes().to_vec(), epoch.to_be_bytes().to_vec(), at.to_be_bytes().to_vec()];
    for b in boxes {
        parts.push(b.to.as_bytes().to_vec());
        parts.push(b.eph.as_bytes().to_vec());
        parts.push(b.data.as_bytes().to_vec());
    }
    let refs: Vec<&[u8]> = parts.iter().map(|p| p.as_slice()).collect();
    digest("tp-group-keys-v1", &refs)
}

pub fn sign_boxes(admin_sk: &str, code: &str, epoch: u32, at: i64, boxes: &[KeyBox]) -> Option<String> {
    sign(admin_sk, &boxes_digest(code, epoch, at, boxes))
}

pub fn verify_boxes(admin_pk: &str, code: &str, epoch: u32, at: i64, boxes: &[KeyBox], sig: &str) -> bool {
    verify(admin_pk, &boxes_digest(code, epoch, at, boxes), sig)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ecdh_agrees_for_many_random_keys() {
        // con chiavi x-only un errore di parità fallirebbe circa una volta su due
        for _ in 0..200 {
            let (a, apk) = keypair();
            let (b, bpk) = keypair();
            assert_eq!(ecdh(&a, &bpk), ecdh(&b, &apk));
        }
    }

    #[test]
    fn key_box_only_for_its_recipient() {
        let code = "ABCD-EFGH-JKMN-PQRS";
        let key = new_group_key();
        let (sk, pk) = keypair();
        let (other, _) = keypair();
        for _ in 0..50 {
            let b = key_box(code, &pk, 3, &key).unwrap();
            assert_eq!(open_box(code, &sk, 3, &b).as_deref(), Some(key.as_str()));
            // un'altra chiave, un'altra epoca o un altro gruppo non la aprono
            assert!(open_box(code, &other, 3, &b).is_none());
            assert!(open_box(code, &sk, 4, &b).is_none());
            assert!(open_box("ZZZZ-ZZZZ-ZZZZ-ZZZZ", &sk, 3, &b).is_none());
        }
    }

    #[test]
    fn signed_boxes_and_requests() {
        let code = "ABCD-EFGH-JKMN-PQRS";
        let (admin, admin_pk) = keypair();
        let (fake, _) = keypair();
        let (_, pk) = keypair();
        let boxes = vec![key_box(code, &pk, 1, &new_group_key()).unwrap()];
        let sig = sign_boxes(&admin, code, 1, 100, &boxes).unwrap();
        assert!(verify_boxes(&admin_pk, code, 1, 100, &boxes, &sig));
        assert!(!verify_boxes(&admin_pk, code, 2, 100, &boxes, &sig));
        assert!(!verify_boxes(&admin_pk, code, 1, 101, &boxes, &sig));
        let forged = sign_boxes(&fake, code, 1, 100, &boxes).unwrap();
        assert!(!verify_boxes(&admin_pk, code, 1, 100, &boxes, &forged));

        let (sk, _) = keypair();
        let (rpk, rsig) = sign_join(&sk, code, "u1", "Marco", "", 50).unwrap();
        assert!(verify_join(code, &rpk, "u1", "Marco", "", 50, &rsig));
        assert!(!verify_join(code, &rpk, "u2", "Marco", "", 50, &rsig));
        assert!(!verify_join("ZZZZ", &rpk, "u1", "Marco", "", 50, &rsig));
    }

    #[test]
    fn sealed_messages_need_key_and_epoch() {
        let code = "ABCD-EFGH-JKMN-PQRS";
        let key = new_group_key();
        let s = seal(code, &key, 2, b"ciao").unwrap();
        assert_eq!(open(code, &key, 2, &s).as_deref(), Some(b"ciao".as_slice()));
        assert!(open(code, &key, 3, &s).is_none());
        assert!(open(code, &new_group_key(), 2, &s).is_none());
    }
}
