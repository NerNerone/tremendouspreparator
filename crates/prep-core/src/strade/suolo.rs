//! ESA WorldCover a 80 m: dove la mappa tace, che cosa c'è nei campi accanto alla strada. Sono
//! GeoTIFF sul cloud: si leggono solo i blocchi toccati.

use super::raccolta::{Richiesta, Servizi};
use std::collections::{BTreeSet, HashMap};
use std::io::Read;

const URL: &str = "https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/ESA_WorldCover_10m_2021_v200_";
/// quale riduzione del file: 3 = 80 m
const LIV: u32 = 3;
/// caselle per grado
const R: i64 = 12_000 >> LIV;

#[derive(Default)]
pub struct Suolo {
    file: HashMap<String, Option<Indice>>,
    bl: HashMap<(String, i64), Option<Vec<u8>>>,
}

#[derive(Clone)]
struct Indice {
    dove: Vec<u32>,
    quanti: Vec<u32>,
}

fn u32_(b: &[u8], p: usize) -> Option<u32> {
    let end = p.checked_add(4)?;
    Some(u32::from_le_bytes(b.get(p..end)?.try_into().ok()?))
}
fn u16_(b: &[u8], p: usize) -> Option<usize> {
    let end = p.checked_add(2)?;
    Some(u16::from_le_bytes(b.get(p..end)?.try_into().ok()?).into())
}

fn indice(b: &[u8]) -> Option<Indice> {
    let mut o = u32_(b, 4)? as usize;
    for _ in 0..LIV {
        let off = u16_(b, o)?.checked_mul(12)?.checked_add(2)?.checked_add(o)?;
        o = u32_(b, off)? as usize;
    }
    let mut campi = HashMap::new();
    for j in 0..u16_(b, o)? {
        let e = j.checked_mul(12)?.checked_add(2)?.checked_add(o)?;
        campi.insert(u16_(b, e)?, (u32_(b, e.checked_add(8)?)?, u32_(b, e.checked_add(4)?)?));
    }
    let lista = |k: usize| {
        let (v, n) = *campi.get(&k)?;
        if n < 2 {
            return Some(vec![v]);
        }
        Some((0..n.min(4096) as usize).map_while(|i| u32_(b, (v as usize).checked_add(i.checked_mul(4)?)?)).collect())
    };
    Some(Indice { dove: lista(324)?, quanti: lista(325)? })
}

fn posto(la: f64, lo: f64) -> ((String, i64), usize) {
    let (b, l) = ((la / 3.0).floor() as i64 * 3, (lo / 3.0).floor() as i64 * 3);
    let n = format!("{}{:02}{}{:03}", if b < 0 { "S" } else { "N" }, b.abs(), if l < 0 { "W" } else { "E" }, l.abs());
    let r = (((b + 3) as f64 - la) * R as f64).floor().clamp(0.0, (R * 3 - 1) as f64) as i64;
    let c = ((lo - l as f64) * R as f64).floor().clamp(0.0, (R * 3 - 1) as f64) as i64;
    let file = (r >> 10) * (R * 3 + 1023).div_euclid(1024) + (c >> 10);
    ((n, file), ((r & 1023) * 1024 + (c & 1023)) as usize)
}

impl Suolo {
    /// Prende i blocchi attorno ai punti; `false` se il servizio non ha dato niente.
    pub async fn carica(&mut self, punti: &[[f64; 2]], s: &dyn Servizi) -> bool {
        let mut serve = BTreeSet::new();
        for [a, o] in punti {
            serve.insert(posto(a - 0.0012, o - 0.0016).0);
            serve.insert(posto(a + 0.0012, o + 0.0016).0);
        }
        serve.retain(|k| !self.bl.contains_key(k));
        let nomi: BTreeSet<String> = serve.iter().map(|k| k.0.clone()).filter(|n| !self.file.contains_key(n)).collect();
        let url = |n: &str| format!("{URL}{n}_Map.tif");
        let v = s.prendi(nomi.iter().map(|n| Richiesta::pezzo(url(n), 0, 32_767)).collect()).await;
        for (n, b) in nomi.into_iter().zip(v) {
            self.file.insert(n, b.and_then(|b| indice(&b)));
        }
        let mut lista = vec![];
        let mut ok = true;
        for k in serve {
            let Some(Some(f)) = self.file.get(&k.0) else {
                ok = false;
                self.file.remove(&k.0);
                continue;
            };
            let i = k.1 as usize;
            match (f.dove.get(i), f.quanti.get(i)) {
                (Some(o), Some(l)) if *l > 0 => {
                    lista
                        .push((k.clone(), Richiesta::pezzo(url(&k.0), (*o).into(), u64::from(*o) + u64::from(*l) - 1)));
                }
                _ => {
                    self.bl.insert(k, None);
                }
            }
        }
        let (chiavi, chieste): (Vec<_>, Vec<_>) = lista.into_iter().unzip();
        for (k, b) in chiavi.into_iter().zip(s.prendi(chieste).await) {
            let Some(b) = b else {
                ok = false;
                continue;
            };
            let mut v = vec![];
            // un blocco aperto è 1024 × 1024 byte
            let letto = flate2::read::ZlibDecoder::new(&b[..]).take(1 << 20).read_to_end(&mut v);
            self.bl.insert(k, letto.ok().map(|_| v));
        }
        ok
    }

    pub fn qui(&self, [la, lo]: [f64; 2]) -> &'static str {
        let (k, i) = posto(la, lo);
        let v = self.bl.get(&k).and_then(|b| b.as_ref()?.get(i).copied()).unwrap_or(0);
        match v {
            10 => "bosco",
            20 => "macchia",
            30 => "prato",
            40 => "campo",
            50 => "costruito",
            60 => "terra",
            80 => "acqua",
            90 => "palude",
            _ => "",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{indice, u16_, u32_};

    #[test]
    fn truncated_and_overflow_offsets_return_none() {
        assert_eq!(u32_(&[1, 2, 3], 0), None);
        assert_eq!(u32_(&[1, 2, 3, 4], usize::MAX - 1), None);
        assert_eq!(u16_(&[1], 0), None);
        assert_eq!(u16_(&[1, 2], usize::MAX), None);
        let mut buf = vec![0u8; 8];
        buf[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(indice(&buf).is_none());
    }
}
