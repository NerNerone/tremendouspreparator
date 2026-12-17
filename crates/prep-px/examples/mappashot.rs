//! Il foglio dei circuiti della squadra visti dall'alto, a pixel, nelle misure dell'app:
//! `cargo run -p prep-px --example mappashot -- out.png [telefono|desktop] [giorno|notte]`.
use prep_core::group::{circuit, circuits, track_samples};
use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, Cache};
use prep_px::mappa::Mappa;
use prep_px::sol::Sky;
use prep_px::track::Env;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let out = a.get(1).cloned().unwrap_or("mappa.png".into());
    let desk = a.get(2).is_some_and(|v| v == "desktop");
    let sky = match a.get(3).map(|s| s.as_str()) {
        Some("notte") => Sky::Night,
        Some("tramonto") => Sky::Sunset,
        _ => Sky::Day,
    };
    // riquadro della gara nell'app (px logici) e pixel logici per pixel della mappa
    let (vw, vh, lp) = if desk { (700.0, 420.0, 2.0) } else { (368.0, 300.0, 2.0) };
    let n = circuits();
    let cols = if desk { 2 } else { 3 };
    let (w, h) = ((vw / lp) as usize, (vh / lp) as usize);
    let k = lp as u32;
    let rows = n.div_ceil(cols);
    let mut im = image::RgbImage::new((w * cols) as u32 * k, (h * rows) as u32 * k);
    let mut cache = Cache::exact();
    const COL: [u32; 6] = [0xe53935, 0x2b8fd6, 0x1f9d55, 0xffb13b, 0xa36bff, 0x00acc1];
    const SK: [&str; 6] = ["mono", "orsogufo", "taxi", "moto", "mucca", "ufo"];
    for i in 0..n {
        let env = Env::ALL[i % Env::ALL.len()];
        let c = circuit(i);
        let members = 1 + i;
        let scale = prep_core::group::circuit_scale(members);
        let (pts, _) = track_samples(i);
        let m = Mappa::new(env, sky, &pts, scale);
        // come `fit-th` di RaceView (paddock flottante), vista d'insieme
        let th = ((vw - 110.0) / c.aspect).min((vh - 40.0) / 1.2);
        let ppt = th / lp;
        let u0 = c.aspect / 2.0 - vw / 2.0 / th;
        let v0 = 0.5 - (vh / 2.0 + 12.0) / th;
        let mut fr = Frame::new(w, h);
        m.ground(&mut fr, u0, v0, ppt, 0.0);
        let mut items = vec![];
        m.prop_items(&fr, u0, v0, ppt, &mut items);
        let cs = m.car_scale(ppt);
        let lane = 0.33 * prep_px::mappa::SW / scale.sqrt();
        for j in 0..members.min(6) {
            let f = 0.07 + j as f64 * 0.13;
            let q = (f * pts.len() as f64) as usize % pts.len();
            let (p0, p1) = (pts[q], pts[(q + 2) % pts.len()]);
            let ang = (p1.1 - p0.1).atan2(p1.0 - p0.0);
            let off = lane * [-1.0, 0.0, 1.0][j % 3];
            let (x, y) = (p0.0 - ang.sin() * off, p0.1 + ang.cos() * off);
            let (sx, sy) = ((x - u0) * ppt, (y - v0) * ppt);
            items.extend(m.car_item(&fr, sx, sy, ang, SK[j], COL[j], cs, j as u32));
        }
        let cam = prep_px::scene::Camera::new(
            0.0,
            0.0,
            0.0,
            0.0,
            1e7,
            1.0,
            w,
            h,
            -std::f64::consts::FRAC_PI_2,
            prep_px::mappa::EL,
            0.0,
            None,
        );
        draw_all(&mut fr, &m.world, &cam, &mut cache, &mut items, 0.0);
        let label = format!("{} {}", i, env.name());
        fr.rect(1, 1, prep_px::canvas::text_w(&label, 1) + 4, 9, prep_px::canvas::rgb(0x0d0f14));
        fr.text(&label, 3, 3, prep_px::canvas::rgb(0xffffff), 1);
        let (ox, oy) = ((i % cols) * w, (i / cols) * h);
        for (q, v) in fr.px.iter().enumerate() {
            for dy in 0..k {
                for dx in 0..k {
                    let (x, y) = ((ox + q % w) as u32 * k + dx, (oy + q / w) as u32 * k + dy);
                    im.put_pixel(x, y, image::Rgb([*v as u8, (*v >> 8) as u8, (*v >> 16) as u8]));
                }
            }
        }
    }
    im.save(out).unwrap();
}
