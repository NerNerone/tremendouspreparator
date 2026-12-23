//! Il foglio dei circuiti della squadra visti dall'alto, a pixel, nelle misure dell'app, col nome
//! sotto e i riquadri delle etichette e dei pulsanti dell'app sopra:
//! `cargo run -p prep-px --example mappashot -- out.png [LxA] [membri] [giorno|notte|tramonto]
//! [ambiente|auto] [colonne] [circuito…]`.
use prep_core::group::{circuit, circuit_scale, circuits, track_samples};
use prep_px::canvas::{rgb, text_w, Frame};
use prep_px::draw::Cache;
use prep_px::mappa::{fit, Mappa};
use prep_px::sol::Sky;
use prep_px::track::Env;

/// Pixel logici per pixel della mappa (come nell'app).
const Q: f64 = 2.0;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let arg = |i: usize, d: &str| a.get(i).cloned().unwrap_or(d.into());
    let out = arg(1, "mappa.png");
    let size = arg(2, "344x294");
    let (vw, vh) = size.split_once('x').map(|(w, h)| (w.parse().unwrap(), h.parse().unwrap())).unwrap();
    let members: usize = arg(3, "1").parse().unwrap();
    let sky = match arg(4, "giorno").as_str() {
        "notte" => Sky::Night,
        "tramonto" => Sky::Sunset,
        _ => Sky::Day,
    };
    let env = Env::from_name(&arg(5, "auto"));
    let cols: usize = arg(6, "4").parse().unwrap();
    let mut list: Vec<usize> = a.iter().skip(7).map(|v| v.parse().unwrap()).collect();
    if list.is_empty() {
        list = (0..circuits()).collect();
    }
    let (w, h) = ((vw / Q) as usize, (vh / Q) as usize);
    let (cw, ch, k) = (w + 4, h + 14, Q as u32);
    let mut im = image::RgbImage::new((cw * cols) as u32 * k, (ch * list.len().div_ceil(cols)) as u32 * k);
    const COL: [u32; 6] = [0xe53935, 0x2b8fd6, 0x1f9d55, 0xffb13b, 0xa36bff, 0x00acc1];
    const SK: [&str; 6] = ["mono", "orsogufo", "taxi", "moto", "mucca", "ufo"];
    for (n, &i) in list.iter().enumerate() {
        let c = circuit(i);
        let scale = circuit_scale(members);
        let (pts, _) = track_samples(i);
        let m = Mappa::new(env.unwrap_or(Env::ALL[i % Env::ALL.len()]), sky, &pts, scale);
        let (th, u0, v0) = fit(vw, vh, c.aspect);
        let ppt = th / Q;
        let mut fr = Frame::new(w, h);
        m.ground(&mut fr, u0, v0, ppt, 0.0);
        m.props(&mut fr, &mut Cache::exact(), u0, v0, ppt, 0.0);
        let cs = m.car_scale(ppt);
        let lane = 0.33 * prep_px::mappa::SW / scale.sqrt();
        for j in 0..members.min(6) {
            let q = ((0.07 + j as f64 * 0.13) * pts.len() as f64) as usize % pts.len();
            let (p0, p1) = (pts[q], pts[(q + 2) % pts.len()]);
            let ang = (p1.1 - p0.1).atan2(p1.0 - p0.0);
            let off = lane * [-1.0, 0.0, 1.0][j % 3];
            let (x, y) = (p0.0 - ang.sin() * off, p0.1 + ang.cos() * off);
            let Some(sp) = prep_px::mappa::car_sprite(SK[j], COL[j], 0, ang, cs, sky) else { continue };
            let (sx, sy) = (((x - u0) * ppt) as i64 - sp.ox as i64, ((y - v0) * ppt) as i64 - sp.oy as i64);
            for (q, &v) in sp.px.iter().enumerate().filter(|(_, v)| **v != 0) {
                fr.put(sx + (q % sp.w) as i64, sy + (q / sp.w) as i64, rgb(v & 0xff_ffff));
            }
        }
        // sopra, come nell'app: nome, comandi, «Segui/Circuito», sfumatura
        let (wi, hi, dark) = (w as i64, h as i64, rgb(0x0d0f14));
        fr.rect(5, 5, 40, 12, dark);
        fr.rect(wi - 5 - 45, 4, 45, 14, dark);
        fr.rect(wi - 5 - 55, hi - 8 - 14, 55, 14, dark);
        fr.rect(0, hi - 7, wi, 7, rgb(0xf0f1f4));
        let (ox, oy) = ((n % cols) * cw, (n / cols) * ch);
        let mut lab = Frame::new(cw, 14);
        let name = format!("{i} {}", c.name.to_uppercase());
        lab.text(&name, (w as i64 - text_w(&name, 1)) / 2, 4, rgb(0xffffff), 1);
        for (f, fy) in [(&fr, 0), (&lab, h)] {
            for (q, v) in f.px.iter().enumerate() {
                let (x, y) = (((ox + q % f.w) as u32) * k, ((oy + fy + q / f.w) as u32) * k);
                for d in 0..k * k {
                    im.put_pixel(x + d % k, y + d / k, image::Rgb([*v as u8, (*v >> 8) as u8, (*v >> 16) as u8]));
                }
            }
        }
    }
    im.save(out).unwrap();
}
