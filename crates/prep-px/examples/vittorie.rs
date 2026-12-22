//! Quadri delle premiazioni: `cargo run --release -p prep-px --example vittorie -- g|s|m cartella w h piede t…`
//! (variabili: SKIN = mezzo del primo, N = quanti).
use prep_px::models::abiti::Abiti;
use prep_px::vittoria::{Chi, Festa, Genere};

const CAST: [(&str, &str, u32, &str); 7] = [
    ("Giulia", "drago", 0xe53935, "cowboy,hawaii,,jeans,cowboy,,,olivastra"),
    ("Marco", "kart", 0x1f9d55, "berretto,felpa,cuffie,mimetici,ginnastica,,,ambrata"),
    ("Sara", "gabbiano", 0xffb13b, "mago,smoking,mantello,eleganti,eleganti,,,rosata"),
    ("Luca", "moto", 0x15b8a6, ",pelle,,jeans,,,,porcellana"),
    ("Anna", "unicorno", 0x8a4fc4, "corona,righe,ali,zampa,tacchi,,,bronzo"),
    ("Tu", "atos", 0x2b6fd6, "paglia,maglietta,,bermuda,infradito,,,olivastra"),
    ("Pietro", "trattore", 0xd8dce2, "cantiere,canotta,,larghi,gomma,,,mogano"),
];

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let n = |i: usize| a[i].parse::<f64>().unwrap();
    let g = match a[1].as_str() {
        "g" => Genere::Giorno,
        "s" => Genere::Settimana,
        _ => Genere::Mese,
    };
    let quanti = std::env::var("N").ok().and_then(|v| v.parse().ok()).unwrap_or(7);
    let primo = std::env::var("SKIN").ok();
    let chi = (0..quanti)
        .map(|i| {
            let (nome, skin, c, ab) = CAST[i % 7];
            let skin = primo.as_deref().filter(|_| i == 0).map_or(skin, prep_px::draw::skin_id);
            Chi { nome: nome.into(), skin, c, v: Abiti::leggi(ab).variante(), me: nome == "Tu" }
        })
        .collect();
    let mut f = Festa::new(g, chi);
    f.esatta();
    std::fs::create_dir_all(&a[2]).unwrap();
    for (k, t) in a[6..].iter().enumerate() {
        f.disegna(n(3) as usize, n(4) as usize, n(5), t.parse().unwrap());
        let px = f.fr.px.iter().flat_map(|p| p.to_le_bytes()[..3].to_vec()).collect();
        let im = image::RgbImage::from_raw(f.fr.w as u32, f.fr.h as u32, px).unwrap();
        im.save(format!("{}/{k:03}.png", a[2])).unwrap();
    }
}
