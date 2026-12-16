//! I modelli in Rust disegnano gli stessi pixel dei mockup approvati (golden prodotti con il
//! motore JavaScript vero, `tests/golden/casi.json`). Si tollera qualche pixel diverso sui bordi:
//! seni e coseni non sono identici bit per bit fra le piattaforme.

use prep_px::models::model;
use prep_px::sol::{render, Sky};
use std::path::Path;

#[test]
fn modelli_come_nei_mockup() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    let casi: Vec<serde_json::Value> =
        serde_json::from_str(&std::fs::read_to_string(dir.join("casi.json")).unwrap()).unwrap();
    let mut falliti = vec![];
    let mut mancano = std::collections::BTreeSet::new();
    for c in &casi {
        let id = c["id"].as_str().unwrap();
        let Some(m) = model(id) else {
            mancano.insert(id.to_string());
            continue;
        };
        let col = u32::from_str_radix(&c["C"].as_str().unwrap()[1..], 16).unwrap();
        let num = |k: &str| c[k].as_f64().unwrap();
        let sky = match c["sky"].as_str().unwrap() {
            "night" => Sky::Night,
            "sunset" => Sky::Sunset,
            _ => Sky::Day,
        };
        let d = std::f64::consts::PI / 180.0;
        let s = render(&m(col, num("f") as u32, num("v") as u32), num("a") * d, num("e") * d, num("s"), sky);
        let png = image::open(dir.join(c["png"].as_str().unwrap())).unwrap().to_rgba8();
        let nome = c["png"].as_str().unwrap();
        if (s.w as u32, s.h as u32, s.ox, s.oy) != (png.width(), png.height(), num("ox") as i32, num("oy") as i32) {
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
    assert!(falliti.is_empty(), "{}", falliti.join("\n"));
    assert!(mancano.is_empty(), "modelli non ancora portati: {mancano:?}");
}
