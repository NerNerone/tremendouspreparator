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
            render(&m(col, num(c, "f") as u32, num(c, "v") as u32), num(c, "a") * d, num(c, "e") * d, num(c, "s"), sky);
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
