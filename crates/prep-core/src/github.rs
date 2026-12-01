//! Client minimale per l'API REST di GitHub (solo ciò che serve all'app).

#[cfg(not(target_arch = "wasm32"))]
use base64::Engine;
use serde::Deserialize;
#[cfg(not(target_arch = "wasm32"))]
use std::time::Duration;
#[cfg(not(target_arch = "wasm32"))]
use ureq::Agent;

#[derive(Debug, Clone)]
pub struct RepoConfig {
    pub api_base: String,
    pub owner: String,
    pub repo: String,
    pub token: String,
}

#[derive(Debug)]
pub enum GhError {
    /// nessuna connessione / timeout
    Network(String),
    /// token non valido o senza permessi
    Auth(u16, String),
    Http(u16, String),
    Parse(String),
}

impl std::fmt::Display for GhError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GhError::Network(e) => write!(f, "rete non disponibile: {e}"),
            GhError::Auth(401, m) => {
                write!(f, "token non valido o scaduto (401): creane uno nuovo. {m}")
            }
            GhError::Auth(c, m) => write!(f, "accesso negato ({c}): controlla il token. {m}"),
            GhError::Http(c, m) => write!(f, "errore GitHub {c}: {m}"),
            GhError::Parse(e) => write!(f, "risposta non valida: {e}"),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct TreeEntry {
    pub path: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub sha: String,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct Tree {
    #[serde(default)]
    tree: Vec<TreeEntry>,
    #[serde(default)]
    truncated: bool,
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Deserialize)]
struct RepoInfo {
    default_branch: String,
    /// i dati (progressi, elenco dei gruppi con i loro codici) vanno solo in un repository privato
    #[serde(default)]
    private: bool,
    /// GitHub Enterprise `internal` imposta `private: true` ma `visibility: "internal"`
    #[serde(default)]
    visibility: String,
}

/// Messaggio per un repository dei dati pubblico.
pub const PUBLIC_REPO: &str = "il repository è pubblico: rendilo privato (Settings › General › Danger Zone › \
Change visibility). Contiene progressi e codici dei gruppi, che non devono essere visibili a tutti";

/// File allegato a una release.
#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseAsset {
    pub id: u64,
    pub name: String,
    #[serde(default)]
    pub size: u64,
}

/// Release del repository (solo i campi usati dall'aggiornamento dell'app).
#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    #[serde(default)]
    pub draft: bool,
    #[serde(default)]
    pub prerelease: bool,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub assets: Vec<ReleaseAsset>,
}

#[derive(Debug, PartialEq)]
pub enum PutOutcome {
    Created,
    /// il file esiste già (commit già fatto in precedenza)
    AlreadyExists,
}

/// Client dell'API GitHub (rete bloccante: non disponibile nel browser).
#[cfg(not(target_arch = "wasm32"))]
pub struct GitHub {
    cfg: RepoConfig,
    agent: Agent,
}

/// Nel browser non c'è rete bloccante: lo stesso client risponde sempre «non disponibile»
/// (la versione web si aggiorna con il pacchetto e tra i propri dispositivi).
#[cfg(target_arch = "wasm32")]
pub struct GitHub;

#[cfg(target_arch = "wasm32")]
impl GitHub {
    fn off<T>() -> Result<T, GhError> {
        Err(GhError::Network("GitHub non è disponibile nella versione web".into()))
    }
    pub fn new(_: RepoConfig) -> GitHub {
        GitHub
    }
    pub fn default_branch(&self) -> Result<String, GhError> {
        Self::off()
    }
    pub fn branches(&self) -> Result<Vec<String>, GhError> {
        Self::off()
    }
    pub fn tree(&self, _: &str) -> Result<Vec<TreeEntry>, GhError> {
        Self::off()
    }
    pub fn blob(&self, _: &str) -> Result<Vec<u8>, GhError> {
        Self::off()
    }
    pub fn create_file(&self, _: &str, _: &[u8], _: &str, _: &str) -> Result<PutOutcome, GhError> {
        Self::off()
    }
    pub fn create_issue(&self, _: &str, _: &str, _: &[&str]) -> Result<u64, GhError> {
        Self::off()
    }
    pub fn publish_branch(&self, _: &str, _: &[(String, Vec<u8>)], _: &str, _: Option<&str>) -> Result<(), GhError> {
        Self::off()
    }
    pub fn create_branch(&self, _: &str, _: &str) -> Result<(), GhError> {
        Err(GhError::Network("non disponibile nel browser".into()))
    }
    pub fn ensure_private(&self) -> Result<(), GhError> {
        Err(GhError::Network("non disponibile nel browser".into()))
    }
    pub fn releases(&self, _: u32) -> Result<Vec<Release>, GhError> {
        Self::off()
    }
    pub fn latest_release(&self) -> Result<Release, GhError> {
        Self::off()
    }
    pub fn download_asset(&self, _: u64, _: &std::path::Path) -> Result<(), GhError> {
        Self::off()
    }
}

/// sha di un blob git, per riconoscere i file che abbiamo già
pub fn git_blob_sha(bytes: &[u8]) -> String {
    let mut h = sha1_smol::Sha1::new();
    h.update(format!("blob {}\0", bytes.len()).as_bytes());
    h.update(bytes);
    h.digest().to_string()
}

#[cfg(not(target_arch = "wasm32"))]
fn enc_path(p: &str) -> String {
    p.split('/')
        .map(|seg| {
            seg.bytes()
                .map(|b| {
                    if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                        (b as char).to_string()
                    } else {
                        format!("%{:02X}", b)
                    }
                })
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("/")
}

#[cfg(not(target_arch = "wasm32"))]
impl GitHub {
    pub fn new(cfg: RepoConfig) -> GitHub {
        let https_only = !(cfg!(test) && cfg.api_base.starts_with("http://127.0.0.1"));
        let agent: Agent = Agent::config_builder()
            .https_only(https_only)
            .timeout_global(Some(Duration::from_secs(40)))
            .http_status_as_error(false)
            .user_agent("tremendouspreparator-app")
            .build()
            .into();
        GitHub { cfg, agent }
    }

    fn url(&self, tail: &str) -> String {
        format!("{}/repos/{}/{}{}", self.cfg.api_base.trim_end_matches('/'), self.cfg.owner, self.cfg.repo, tail)
    }

    fn check(status: u16, body: String) -> Result<String, GhError> {
        match status {
            200..=299 => Ok(body),
            401 | 403 => Err(GhError::Auth(status, short(&body))),
            _ => Err(GhError::Http(status, short(&body))),
        }
    }

    fn get(&self, url: &str, accept: &str) -> Result<(u16, Vec<u8>), GhError> {
        let mut resp = self
            .agent
            .get(url)
            .header("Authorization", &format!("Bearer {}", self.cfg.token))
            .header("Accept", accept)
            .header("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(|e| GhError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let bytes = resp
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()
            .map_err(|e| GhError::Network(e.to_string()))?;
        Ok((status, bytes))
    }

    pub fn default_branch(&self) -> Result<String, GhError> {
        let (st, b) = self.get(&self.url(""), "application/vnd.github+json")?;
        if st == 404 {
            // per GitHub un repository privato senza accesso "non esiste"
            return Err(GhError::Http(
                404,
                format!(
                    "repository {}/{} non trovato: controlla proprietario e nome, e che il token \
                     abbia accesso a questo repository (Repository access)",
                    self.cfg.owner, self.cfg.repo
                ),
            ));
        }
        let body = Self::check(st, String::from_utf8_lossy(&b).into_owned())?;
        let info: RepoInfo = serde_json::from_str(&body).map_err(|e| GhError::Parse(e.to_string()))?;
        Ok(info.default_branch)
    }

    /// Il repository dei dati deve essere privato: altrimenti errore (niente sincronizzazione).
    pub fn ensure_private(&self) -> Result<(), GhError> {
        let (st, b) = self.get(&self.url(""), "application/vnd.github+json")?;
        if st == 404 {
            return Err(GhError::Http(
                404,
                format!(
                    "repository {}/{} non trovato: controlla proprietario e nome, e che il token \
                     abbia accesso a questo repository (Repository access)",
                    self.cfg.owner, self.cfg.repo
                ),
            ));
        }
        let body = Self::check(st, String::from_utf8_lossy(&b).into_owned())?;
        let info: RepoInfo = serde_json::from_str(&body).map_err(|e| GhError::Parse(e.to_string()))?;
        let truly_private = info.private && (info.visibility.is_empty() || info.visibility == "private");
        if truly_private {
            Ok(())
        } else {
            Err(GhError::Http(403, PUBLIC_REPO.into()))
        }
    }

    /// Elenco ricorsivo dei file del branch. Repository vuoto → lista vuota.
    /// Rami del repository (al massimo 100): uno per esame, o più versioni dello stesso esame.
    pub fn branches(&self) -> Result<Vec<String>, GhError> {
        let (st, b) = self.get(&self.url("/branches?per_page=100"), "application/vnd.github+json")?;
        let body = Self::check(st, String::from_utf8_lossy(&b).into_owned())?;
        let v: Vec<serde_json::Value> = serde_json::from_str(&body).map_err(|e| GhError::Parse(e.to_string()))?;
        Ok(v.iter().filter_map(|b| b["name"].as_str().map(str::to_string)).collect())
    }

    pub fn tree(&self, branch: &str) -> Result<Vec<TreeEntry>, GhError> {
        let (st, b) = self
            .get(&self.url(&format!("/git/trees/{}?recursive=1", enc_path(branch))), "application/vnd.github+json")?;
        if st == 409 {
            // repository vuoto
            return Ok(vec![]);
        }
        if st == 404 {
            return Err(GhError::Http(
                404,
                format!("branch \"{branch}\" non trovato (lascia vuoto il campo Branch per usare quello predefinito)"),
            ));
        }
        let body = Self::check(st, String::from_utf8_lossy(&b).into_owned())?;
        let t: Tree = serde_json::from_str(&body).map_err(|e| GhError::Parse(e.to_string()))?;
        if t.truncated {
            return Err(GhError::Parse("albero troncato (troppi file)".into()));
        }
        Ok(t.tree)
    }

    pub fn blob(&self, sha: &str) -> Result<Vec<u8>, GhError> {
        if sha.len() != 40 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(GhError::Parse("sha blob non valido".into()));
        }
        let (st, b) = self.get(&self.url(&format!("/git/blobs/{sha}")), "application/vnd.github.raw+json")?;
        if (200..300).contains(&st) {
            Ok(b)
        } else {
            Self::check(st, String::from_utf8_lossy(&b).into_owned()).map(|_| vec![])
        }
    }

    /// Crea un file con un commit sul branch indicato.
    pub fn create_file(&self, path: &str, bytes: &[u8], message: &str, branch: &str) -> Result<PutOutcome, GhError> {
        let body = serde_json::json!({
            "message": message,
            "content": base64::engine::general_purpose::STANDARD.encode(bytes),
            "branch": branch,
        })
        .to_string();
        let mut resp = self
            .agent
            .put(&self.url(&format!("/contents/{}", enc_path(path))))
            .header("Authorization", &format!("Bearer {}", self.cfg.token))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Content-Type", "application/json")
            .send(body.as_bytes())
            .map_err(|e| GhError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        match status {
            200 | 201 => Ok(PutOutcome::Created),
            // "sha wasn't supplied": il file c'è già → già committato
            422 if text.contains("sha") => Ok(PutOutcome::AlreadyExists),
            409 if text.contains("empty") => {
                Err(GhError::Http(status, "repository vuoto: serve almeno un commit sul branch".into()))
            }
            _ => Self::check(status, text).map(|_| PutOutcome::Created),
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl GitHub {
    fn post_json(&self, tail: &str, body: &serde_json::Value) -> Result<String, GhError> {
        let mut resp = self
            .agent
            .post(&self.url(tail))
            .header("Authorization", &format!("Bearer {}", self.cfg.token))
            .header("Accept", "application/vnd.github+json")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .header("Content-Type", "application/json")
            .send(body.to_string().as_bytes())
            .map_err(|e| GhError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        let text = resp.body_mut().read_to_string().unwrap_or_default();
        Self::check(status, text)
    }

    /// Commit in cima al ramo `branch`, se esiste.
    fn branch_head(&self, branch: &str) -> Result<Option<String>, GhError> {
        let (st, b) =
            self.get(&self.url(&format!("/git/ref/heads/{}", enc_path(branch))), "application/vnd.github+json")?;
        if st == 404 {
            return Ok(None);
        }
        let body = Self::check(st, String::from_utf8_lossy(&b).into_owned())?;
        let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| GhError::Parse(e.to_string()))?;
        Ok(v["object"]["sha"].as_str().map(str::to_string))
    }

    /// Nuovo ramo `branch` che parte da `from` (es. il ramo modello con guida e strumenti).
    pub fn create_branch(&self, branch: &str, from: &str) -> Result<(), GhError> {
        if self.branch_head(branch)?.is_some() {
            return Err(GhError::Http(422, format!("il ramo «{branch}» esiste già")));
        }
        let sha = self
            .branch_head(from)?
            .ok_or_else(|| GhError::Http(404, format!("il ramo modello «{from}» non c'è nel repository")))?;
        self.post_json("/git/refs", &serde_json::json!({ "ref": format!("refs/heads/{branch}"), "sha": sha }))?;
        Ok(())
    }

    /// Crea il ramo `branch` con questi file in un solo commit: serve per salvare in un ramo
    /// nuovo un esame importato da un pacchetto. Con `base` (se quel ramo esiste) il commit
    /// parte dai suoi file, per esempio il modello con guida, strumenti e direttive per l'AI;
    /// altrimenti il ramo non ha storia in comune con gli altri. I file vanno in più alberi
    /// successivi, così nessuna richiesta è troppo grande.
    pub fn publish_branch(
        &self,
        branch: &str,
        files: &[(String, Vec<u8>)],
        message: &str,
        base: Option<&str>,
    ) -> Result<(), GhError> {
        use base64::engine::general_purpose::STANDARD;
        if self.branch_head(branch)?.is_some() {
            return Err(GhError::Http(422, format!("il ramo «{branch}» esiste già")));
        }
        let parent = match base {
            Some(b) => self.branch_head(b)?,
            None => None,
        };
        let mut tree: Option<String> = None;
        if let Some(c) = &parent {
            let (st, b) = self.get(&self.url(&format!("/git/commits/{c}")), "application/vnd.github+json")?;
            let body = Self::check(st, String::from_utf8_lossy(&b).into_owned())?;
            let v: serde_json::Value = serde_json::from_str(&body).map_err(|e| GhError::Parse(e.to_string()))?;
            tree = v["tree"]["sha"].as_str().map(str::to_string);
        }
        let mut batch: Vec<serde_json::Value> = Vec::new();
        let mut size = 0usize;
        let flush = |tree: &mut Option<String>, batch: &mut Vec<serde_json::Value>| -> Result<(), GhError> {
            if batch.is_empty() {
                return Ok(());
            }
            let mut body = serde_json::json!({ "tree": batch });
            if let Some(t) = tree.as_ref() {
                body["base_tree"] = serde_json::Value::String(t.clone());
            }
            let text = self.post_json("/git/trees", &body)?;
            let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| GhError::Parse(e.to_string()))?;
            *tree = v["sha"].as_str().map(str::to_string);
            batch.clear();
            Ok(())
        };
        for (path, bytes) in files {
            let entry = match std::str::from_utf8(bytes) {
                Ok(text) => serde_json::json!({ "path": path, "mode": "100644", "type": "blob", "content": text }),
                Err(_) => {
                    let text = self.post_json(
                        "/git/blobs",
                        &serde_json::json!({ "content": STANDARD.encode(bytes), "encoding": "base64" }),
                    )?;
                    let v: serde_json::Value =
                        serde_json::from_str(&text).map_err(|e| GhError::Parse(e.to_string()))?;
                    serde_json::json!({ "path": path, "mode": "100644", "type": "blob", "sha": v["sha"] })
                }
            };
            size += bytes.len();
            batch.push(entry);
            if size > 4 << 20 || batch.len() >= 400 {
                flush(&mut tree, &mut batch)?;
                size = 0;
            }
        }
        flush(&mut tree, &mut batch)?;
        let tree = tree.ok_or_else(|| GhError::Parse("nessun file da salvare".into()))?;
        let parents: Vec<String> = parent.into_iter().collect();
        let text = self
            .post_json("/git/commits", &serde_json::json!({ "message": message, "tree": tree, "parents": parents }))?;
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| GhError::Parse(e.to_string()))?;
        let commit = v["sha"].as_str().ok_or_else(|| GhError::Parse("commit senza sha".into()))?;
        self.post_json("/git/refs", &serde_json::json!({ "ref": format!("refs/heads/{branch}"), "sha": commit }))?;
        Ok(())
    }

    /// Apre una issue; restituisce il numero. Serve il permesso «Issues: Read and write».
    pub fn create_issue(&self, title: &str, body: &str, labels: &[&str]) -> Result<u64, GhError> {
        let text = self.post_json("/issues", &serde_json::json!({ "title": title, "body": body, "labels": labels }))?;
        let v: serde_json::Value = serde_json::from_str(&text).map_err(|e| GhError::Parse(e.to_string()))?;
        v.get("number").and_then(|n| n.as_u64()).ok_or_else(|| GhError::Parse("numero della issue mancante".into()))
    }

    /// Le release più recenti (al massimo `n`, dalla più nuova).
    pub fn releases(&self, n: u32) -> Result<Vec<Release>, GhError> {
        let (st, b) = self.get(&self.url(&format!("/releases?per_page={n}")), "application/vnd.github+json")?;
        let body = Self::check(st, String::from_utf8_lossy(&b).into_owned())?;
        serde_json::from_str(&body).map_err(|e| GhError::Parse(e.to_string()))
    }

    /// Ultima release pubblicata (non bozza, non pre-release).
    pub fn latest_release(&self) -> Result<Release, GhError> {
        let (st, b) = self.get(&self.url("/releases/latest"), "application/vnd.github+json")?;
        let body = Self::check(st, String::from_utf8_lossy(&b).into_owned())?;
        serde_json::from_str(&body).map_err(|e| GhError::Parse(e.to_string()))
    }

    /// Scarica un allegato di release in `dest` (passando da un file temporaneo). GitHub
    /// risponde con un rinvio a un altro host: il token non viene inoltrato.
    pub fn download_asset(&self, id: u64, dest: &std::path::Path) -> Result<(), GhError> {
        let mut resp = self
            .agent
            .get(&self.url(&format!("/releases/assets/{id}")))
            .header("Authorization", &format!("Bearer {}", self.cfg.token))
            .header("Accept", "application/octet-stream")
            .header("X-GitHub-Api-Version", "2022-11-28")
            .call()
            .map_err(|e| GhError::Network(e.to_string()))?;
        let status = resp.status().as_u16();
        if !(200..300).contains(&status) {
            let text = resp.body_mut().read_to_string().unwrap_or_default();
            return Self::check(status, text).map(|_| ());
        }
        let tmp = dest.with_extension("part");
        if let Some(dir) = dest.parent() {
            std::fs::create_dir_all(dir).map_err(|e| GhError::Network(e.to_string()))?;
        }
        let mut file = std::fs::File::create(&tmp).map_err(|e| GhError::Network(e.to_string()))?;
        let mut reader = resp.body_mut().with_config().limit(512 * 1024 * 1024).reader();
        std::io::copy(&mut reader, &mut file).map_err(|e| GhError::Network(e.to_string()))?;
        drop(file);
        std::fs::rename(&tmp, dest).map_err(|e| GhError::Network(e.to_string()))
    }
}

/// Versione da un tag di release (`v0.2.71` → `0.2.71`).
pub fn tag_version(tag: &str) -> &str {
    tag.trim().trim_start_matches('v')
}

/// versionCode Android di una versione `a.b.c` (lo stesso calcolo di cargo-apk).
pub fn version_code(version: &str) -> Option<u32> {
    let mut it = version.split(['.', '-', '+']).map(|p| p.parse::<u8>().ok());
    let (a, b, c) = (it.next()??, it.next()??, it.next()??);
    Some(1 << 24 | (a as u32) << 16 | (b as u32) << 8 | c as u32)
}

/// Manifest firmato di una release (`UPDATE_MANIFEST.json`): lega versione, canale
/// (`stable` o `beta`) e digest SHA-256 di ogni pacchetto allegato alla chiave del progetto.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ReleaseManifest {
    pub version: String,
    pub channel: String,
    pub assets: std::collections::BTreeMap<String, String>,
}

fn release_manifest_digest(manifest_bytes: &[u8]) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(b"tp-release-manifest-v1\0");
    h.update(manifest_bytes);
    h.finalize().into()
}

fn decode_hex_fixed<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
    if s.len() != N * 2 {
        return None;
    }
    let mut out = [0u8; N];
    for (i, chunk) in s.as_bytes().chunks_exact(2).enumerate() {
        let hi = (chunk[0] as char).to_digit(16)? as u8;
        let lo = (chunk[1] as char).to_digit(16)? as u8;
        out[i] = (hi << 4) | lo;
    }
    Some(out)
}

fn encode_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write;
        let _ = write!(s, "{b:02x}");
    }
    s
}

/// Genera una nuova coppia di chiavi BIP-340 Schnorr `(sk_hex, pk_hex)` per la firma delle release.
pub fn keygen_release() -> (String, String) {
    crate::group::new_admin_keypair()
}

/// Firma i byte di `UPDATE_MANIFEST.json` con la chiave privata di rilascio (64 hex).
pub fn sign_release_manifest(manifest_bytes: &[u8], sk_hex: &str) -> Option<String> {
    let sk_bytes = decode_hex_fixed::<32>(sk_hex)?;
    let sk = k256::schnorr::SigningKey::from_bytes(&k256::FieldBytes::from(sk_bytes)).ok()?;
    let mut aux = [0u8; 32];
    getrandom::getrandom(&mut aux).ok()?;
    let digest = release_manifest_digest(manifest_bytes);
    let sig = sk.sign_raw(&digest, &aux).ok()?;
    Some(encode_hex(&sig.to_bytes()))
}

/// Verifica la firma BIP-340 Schnorr di `UPDATE_MANIFEST.json` rispetto alla chiave pubblica
/// pinnata (`pk_hex`, 64 hex) e restituisce il manifest validato.
pub fn verify_release_manifest(
    manifest_bytes: &[u8],
    sig_hex: &str,
    pk_hex: &str,
) -> Result<ReleaseManifest, String> {
    use k256::schnorr::signature::hazmat::PrehashVerifier;
    let pk_bytes = decode_hex_fixed::<32>(pk_hex)
        .ok_or_else(|| "chiave pubblica di rilascio non valida".to_string())?;
    let sig_bytes = decode_hex_fixed::<64>(sig_hex)
        .ok_or_else(|| "firma del manifest non valida".to_string())?;
    let vk = k256::schnorr::VerifyingKey::from_bytes(&k256::FieldBytes::from(pk_bytes))
        .map_err(|_| "chiave pubblica di rilascio non valida".to_string())?;
    let sig = k256::schnorr::Signature::try_from(sig_bytes.as_slice())
        .map_err(|_| "firma del manifest non valida".to_string())?;
    let digest = release_manifest_digest(manifest_bytes);
    vk.verify_prehash(&digest, &sig)
        .map_err(|_| "firma crittografica del manifest non valida".to_string())?;
    let m: ReleaseManifest =
        serde_json::from_slice(manifest_bytes).map_err(|e| format!("manifest di rilascio non leggibile: {e}"))?;
    if m.version.trim().is_empty() || (m.channel != "stable" && m.channel != "beta") {
        return Err("manifest di rilascio incompleto o canale non valido".into());
    }
    if m.assets.is_empty()
        || m.assets.values().any(|h| h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()))
    {
        return Err("manifest di rilascio con digest non validi".into());
    }
    Ok(m)
}

#[cfg(not(target_arch = "wasm32"))]
fn short(s: &str) -> String {
    let msg = serde_json::from_str::<serde_json::Value>(s)
        .ok()
        .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(|m| m.to_string()))
        .unwrap_or_else(|| s.chars().take(160).collect());
    msg
}

#[cfg(test)]
mod tests {
    #[test]
    fn release_versions() {
        use super::*;
        assert_eq!(tag_version("v0.2.71"), "0.2.71");
        assert!(version_code("0.3.0").unwrap() > version_code("0.2.255").unwrap());
        assert!(version_code("0.2.72+72-abc").unwrap() > version_code("0.2.71").unwrap());
        assert_eq!(version_code("x"), None);
        let r: Release =
            serde_json::from_str(r#"{"tag_name":"v0.2.80","assets":[{"id":7,"name":"SemestreAperto.apk","size":10}]}"#)
                .unwrap();
        assert_eq!(r.assets[0].id, 7);
    }

    #[test]
    fn blob_sha() {
        // `printf 'hello\n' | git hash-object --stdin`
        assert_eq!(super::git_blob_sha(b"hello\n"), "ce013625030ba8dba906f756967f9e9ca394464a");
    }

    #[test]
    fn path_encoding() {
        assert_eq!(super::enc_path("progress/a b.json"), "progress/a%20b.json");
    }

    #[test]
    fn release_manifest_sign_and_verify() {
        use super::*;
        let (sk, pk) = keygen_release();
        let (_, other_pk) = keygen_release();
        let mut assets = std::collections::BTreeMap::new();
        assets.insert("TremendousPreparator-x86_64.flatpak".into(), "a".repeat(64));
        let m = ReleaseManifest { version: "0.3.0".into(), channel: "stable".into(), assets };
        let bytes = serde_json::to_vec_pretty(&m).unwrap();
        let sig = sign_release_manifest(&bytes, &sk).unwrap();
        assert_eq!(verify_release_manifest(&bytes, &sig, &pk).unwrap(), m);
        // chiave pubblica sbagliata rifiutata
        assert!(verify_release_manifest(&bytes, &sig, &other_pk).is_err());
        // manomissione rifiutata
        let mut tampered = bytes.clone();
        tampered[0] ^= 0x01;
        assert!(verify_release_manifest(&tampered, &sig, &pk).is_err());
    }
}
