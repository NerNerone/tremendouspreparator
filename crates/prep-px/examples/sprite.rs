//! Gli 8 fotogrammi di una skin con lo sfondo trasparente:
//! `cargo run -p prep-px --example sprite -- skin colore azimut° elevazione° scala prefisso`
//! (scrive prefisso_0.png … prefisso_7.png). Per i mockup e le anteprime.
use prep_px::sol::{render, Sky};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let skin = a.get(1).map(String::as_str).unwrap_or("mono");
    let c = a.get(2).and_then(|v| u32::from_str_radix(v.trim_start_matches('#'), 16).ok()).unwrap_or(0xe53935);
    let az: f64 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(-90.0);
    let el: f64 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(10.0);
    let s: f64 = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(0.5);
    let out = a.get(6).cloned().unwrap_or("sprite".into());
    let Some(m) = prep_px::models::model(skin) else {
        eprintln!("skin sconosciuta: {skin}");
        std::process::exit(1);
    };
    for f in 0..8 {
        let sp = render(&m(c, f, 0), az.to_radians(), el.to_radians(), s, Sky::Day);
        let mut im = image::RgbaImage::new(sp.w as u32, sp.h as u32);
        for y in 0..sp.h {
            for x in 0..sp.w {
                if let Some(p) = sp.at(x, y) {
                    im.put_pixel(x as u32, y as u32, image::Rgba([(p >> 16) as u8, (p >> 8) as u8, p as u8, 255]));
                }
            }
        }
        im.save(format!("{out}_{f}.png")).unwrap();
    }
}
