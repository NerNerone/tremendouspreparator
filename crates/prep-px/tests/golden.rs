//! I modelli in Rust disegnano gli stessi pixel dei mockup approvati (golden prodotti con il
//! motore JavaScript vero, `tests/golden/casi.json`). Si tollera qualche pixel diverso sui bordi:
//! seni e coseni non sono identici bit per bit fra le piattaforme. Quando un modello cambia di
//! proposito (le andature, per esempio), i golden si rifanno con `AGGIORNA=1` (quel giro confronta
//! ancora le origini vecchie: si rilancia poi senza per controllare).

use prep_px::models::model;
use prep_px::sol::{render, Sky};
use std::path::Path;

/// Rifà il golden `nome` col disegno di adesso, solo se è cambiato: il PNG e, nel testo di
/// `casi.json` (lasciato com'è per il resto), l'origine e la mappa delle facce in su.
fn aggiorna_caso(dir: &Path, testo: &mut String, nome: &str, s: &prep_px::sol::Sprite) {
    let mut im = image::RgbaImage::new(s.w as u32, s.h as u32);
    for y in 0..s.h {
        for x in 0..s.w {
            if let Some(v) = s.at(x, y) {
                im.put_pixel(x as u32, y as u32, image::Rgba([(v >> 16) as u8, (v >> 8) as u8, v as u8, 255]));
            }
        }
    }
    let vecchio = image::open(dir.join(nome)).unwrap().to_rgba8();
    if vecchio.dimensions() != im.dimensions()
        || vecchio
            .pixels()
            .zip(im.pixels())
            .any(|(a, b)| a.0[3].min(1) != b.0[3].min(1) || (b.0[3] > 0 && a.0[..3] != b.0[..3]))
    {
        im.save(dir.join(nome)).unwrap();
    }
    let at = testo.find(&format!("\"png\": \"{nome}\"")).unwrap();
    let inizio = testo[..at].rfind('{').unwrap();
    let fine = at + testo[at..].find('}').unwrap();
    let mut caso = testo[inizio..fine].to_string();
    let up: String = s.up.iter().map(|u| char::from_digit(*u as u32, 10).unwrap_or('?')).collect();
    for (k, v) in [("ox", s.ox.to_string()), ("oy", s.oy.to_string()), ("up", format!("\"{up}\""))] {
        let chiave = format!("\"{k}\": ");
        if let Some(i) = caso.find(&chiave) {
            let j = i + chiave.len();
            let f = j + caso[j..].find([',', '\n']).unwrap();
            caso.replace_range(j..f, &v);
        }
    }
    testo.replace_range(inizio..fine, &caso);
}

fn num(c: &serde_json::Value, k: &str) -> f64 {
    c[k].as_f64().unwrap()
}

#[test]
fn modelli_come_nei_mockup() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let casi: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(dir.join("casi.json")).unwrap()).unwrap();
    let mut falliti = vec![];
    let mut mancano = std::collections::BTreeSet::new();
    let aggiorna = std::env::var("AGGIORNA").is_ok();
    let mut testo = std::fs::read_to_string(dir.join("casi.json")).unwrap();
    for c in &casi {
        let id = c["id"].as_str().unwrap();
        let Some(m) = model(id) else {
            mancano.insert(id.to_string());
            continue;
        };
        let col = u32::from_str_radix(&c["C"].as_str().unwrap()[1..], 16).unwrap();
        let sky = match c["sky"].as_str().unwrap() {
            "night" => Sky::Night,
            "sunset" => Sky::Sunset,
            _ => Sky::Day,
        };
        let d = std::f64::consts::PI / 180.0;
        let s =
            render(&m(col, num(c, "f") as u32, num(c, "v") as u64), num(c, "a") * d, num(c, "e") * d, num(c, "s"), sky);
        let nome = c["png"].as_str().unwrap().to_string();
        if aggiorna {
            aggiorna_caso(&dir, &mut testo, &nome, &s);
        }
        let png = image::open(dir.join(&nome)).unwrap().to_rgba8();
        if (s.w as u32, s.h as u32, s.ox, s.oy) != (png.width(), png.height(), num(c, "ox") as i32, num(c, "oy") as i32)
        {
            falliti.push(format!(
                "{nome}: misure {}x{} o({},{}) invece di {}x{}",
                s.w,
                s.h,
                s.ox,
                s.oy,
                png.width(),
                png.height()
            ));
            continue;
        }
        let (mut diversi, mut pieni) = (0usize, 0usize);
        for y in 0..s.h {
            for x in 0..s.w {
                let p = png.get_pixel(x as u32, y as u32).0;
                let atteso = (p[3] > 0).then(|| (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32);
                pieni += atteso.is_some() as usize;
                diversi += (s.at(x, y) != atteso) as usize;
            }
        }
        // il podio: la mappa delle facce in su (dove cadono le ombre di chi ci sta sopra)
        if let Some(up) = c["up"].as_str() {
            let got: String = s.up.iter().map(|u| char::from_digit(*u as u32, 10).unwrap_or('?')).collect();
            let diff = got.bytes().zip(up.bytes()).filter(|(a, b)| a != b).count();
            if got.len() != up.len() || diff > 3 + pieni / 200 {
                falliti.push(format!("{nome}: facce in su diverse in {diff} pixel"));
            }
        }
        if diversi > std::env::var("TOLL").map(|v| v.parse().unwrap()).unwrap_or(3 + pieni / 200) {
            falliti.push(format!("{nome}: {diversi} pixel diversi su {pieni}"));
        }
    }
    if aggiorna {
        std::fs::write(dir.join("casi.json"), testo).unwrap();
    }
    assert!(falliti.is_empty(), "{}", falliti.join("\n"));
    assert!(mancano.is_empty(), "modelli non ancora portati: {mancano:?}");
}

/// Il mezzo della notifica: fotogrammi quadrati, pieni (nessuna skin sparisce), appoggiati in
/// basso, col muso a destra (la monoposto ha l'alettone, alto, dietro: a sinistra).
#[test]
fn di_lato_per_la_notifica() {
    let lato = 96;
    for k in prep_px::models::SKINS {
        let fr = prep_px::models::di_lato(k, 0x2b8fd6, 0, 4, lato);
        assert_eq!(fr.len(), 5, "{k}");
        for f in &fr {
            assert_eq!(f.len(), lato * lato, "{k}");
            let pieni = f.iter().filter(|p| **p != 0).count();
            assert!(pieni > 150, "{k}: {pieni} pixel");
            // l'ultima riga occupata è nella parte bassa
            let basso = (0..lato).rev().find(|y| (0..lato).any(|x| f[y * lato + x] != 0)).unwrap();
            assert!(basso > lato * 3 / 4, "{k}: {basso}");
        }
    }
    // l'ultimo è da fermo: a piedi il pilota sta in piedi (più stretto che di corsa), e veste gli
    // abiti dell'armadietto; un mezzo da fermo è il primo fotogramma
    let largo = |f: &[u32]| (0..lato).filter(|&x| (0..lato).any(|y| f[y * lato + x] != 0)).count();
    let abiti = prep_px::models::abiti::Abiti::leggi("mago,smoking,mantello,eleganti,eleganti").variante();
    let nudo = prep_px::models::di_lato("carletto", 0x2b8fd6, 0, 4, lato);
    let vestito = prep_px::models::di_lato("carletto", 0x2b8fd6, abiti, 4, lato);
    assert!(largo(&vestito[4]) < largo(&vestito[0]));
    assert!(nudo.iter().zip(&vestito).all(|(a, b)| a != b));
    let kart = prep_px::models::di_lato("kart", 0x2b8fd6, abiti, 4, lato);
    assert_eq!(kart[0], kart[4]);
    // monoposto: la colonna più alta (l'alettone) sta nella metà sinistra
    let f = &prep_px::models::di_lato("mono", 0x2b8fd6, 0, 1, lato)[0];
    let alto = |x: usize| (0..lato).find(|y| f[y * lato + x] != 0).unwrap_or(lato);
    let piu_alta = (0..lato).min_by_key(|&x| alto(x)).unwrap();
    assert!(piu_alta < lato / 2, "alettone a {piu_alta}");
}

/// Ritagliato per la barra della notifica: proporzioni tra 1:2 e 2:1, mezzo che tocca i lati
/// lunghi e il fondo, stessi pixel del fotogramma quadrato.
#[test]
fn ritaglio_per_la_notifica() {
    let lato = 96;
    for k in prep_px::models::SKINS {
        let fr = prep_px::models::di_lato(k, 0x2b8fd6, 0, 4, lato);
        let (w, h, rit) = prep_px::models::ritaglia(&fr, lato);
        assert!(w > 0 && h > 0 && w <= 2 * h && h <= 2 * w, "{k}: {w}x{h}");
        assert_eq!(rit.len(), 5, "{k}");
        let pieni = |f: &[u32]| f.iter().filter(|p| **p != 0).count();
        for (a, b) in fr.iter().zip(&rit) {
            assert_eq!(b.len(), w * h, "{k}");
            assert_eq!(pieni(a), pieni(b), "{k}");
        }
        // il fondo è occupato da almeno un fotogramma, e così il lato più lungo
        let riga = |y: usize| rit.iter().any(|f| (0..w).any(|x| f[y * w + x] != 0));
        let col = |x: usize| rit.iter().any(|f| (0..h).any(|y| f[y * w + x] != 0));
        assert!(riga(h - 1), "{k}: fondo vuoto");
        if w >= h {
            assert!(col(0) || col(w - 1), "{k}: lati vuoti");
        } else {
            assert!(riga(0), "{k}: cima vuota");
        }
        // più grande di prima: il mezzo occupa almeno metà dell'altezza
        let alto = (0..h).filter(|&y| riga(y)).count();
        assert!(alto * 2 >= h, "{k}: {alto}/{h}");
    }
    assert_eq!(prep_px::models::ritaglia(&[vec![0; 16]], 4).0, 0);
}
