//! Una gara con più mezzi, distanziati come nell'app (`griglia`), con la telecamera che segue la
//! propria: `cargo run -p prep-px --example gara -- cartella [ambiente] [quadri] [larghezza]
//! [altezza] [prima]`. Con `prima` i mezzi stanno nella posizione vera, senza distanze (per
//! confronto). Quadri a 30 al secondo. In `cartella/tag.txt` una riga per quadro con, per ogni
//! mezzo visibile, `n x y` (indice, centro e bordo alto dello sprite): per le etichette.
use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, prop_items, skin_item, Cache, SkinOpt};
use prep_px::griglia::{arretra, Auto, Scivola};
use prep_px::scene::{background, Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::track::Env;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dir = a.get(1).cloned().unwrap_or("gara".into());
    let env = a.get(2).and_then(|n| Env::from_name(n)).unwrap_or(Env::Natura);
    let n: usize = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(1);
    let w: usize = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(190);
    let h: usize = a.get(5).and_then(|v| v.parse().ok()).unwrap_or(120);
    let prima = a.get(6).is_some_and(|v| v == "prima");
    let notte = a.get(7).is_some_and(|v| v == "notte");
    std::fs::create_dir_all(&dir).unwrap();
    let wd = World::new(env, if notte { Sky::Night } else { Sky::Day });
    let tr = &wd.t;
    let mut cache = Cache::default();
    // (skin, colore, corsia, distacco iniziale, velocità relativa): un gruppetto attorno alla
    // propria (la prima), con chi sorpassa e chi resta indietro
    let cars: [(&str, u32, i32, f64, f64); 7] = [
        ("mono", 0x2b8fd6, 0, 0.0, 1.0),
        ("furgone", 0xe53935, -1, 6.0, 0.985),
        ("spazzaneve", 0xfb8c00, 1, -4.0, 1.02),
        ("ufo", 0x8e24aa, -1, 30.0, 0.99),
        ("gabbiano", 0x43a047, 1, 40.0, 0.975),
        ("drago", 0x00acc1, 0, 70.0, 0.99),
        ("orsogufo", 0x6d4c41, -1, -60.0, 1.03),
    ];
    let v = tr.l / 60.0;
    let mut gap = vec![0.0; cars.len()];
    let mut sc: Vec<Option<Scivola>> = vec![None; cars.len()];
    let mut tags = String::new();
    for i in 0..n {
        let t = 2.0 + i as f64 / 30.0;
        let pos: Vec<f64> = cars.iter().map(|c| 1200.0 + c.3 + v * t * c.4).collect();
        let auto: Vec<Auto> = cars
            .iter()
            .zip(&pos)
            .map(|(c, s)| {
                let (lungo, largo) = prep_px::models::ingombro(c.0);
                Auto { s: *s, corsia: c.2, lungo, largo }
            })
            .collect();
        let want = arretra(&auto, tr.l, tr.hw * 0.55);
        for ((g, d), s) in gap.iter_mut().zip(want).zip(sc.iter_mut()) {
            *g = if prima { 0.0 } else { s.get_or_insert(Scivola::new(d)).passo(d, 1.0 / 30.0) };
        }
        let cs = pos[0] + gap[0];
        let me = tr.at(cs);
        let look = tr.at(cs + 60.0);
        let fo = (w as f64 * 0.95).min(h as f64 * 1.5);
        let cam = Camera::new(me.x, me.y, 14.0, look.h, fo * 1.02, fo, w, h, AZ0, EL0, 34.0, None);
        let mut fr = Frame::new(w, h);
        cache.begin_frame();
        background(&wd, &mut fr.px, &cam, t);
        let mut items = vec![];
        prop_items(&wd, &cam, &mut items, t);
        for (k, c) in cars.iter().enumerate() {
            let p = tr.pt(pos[k] + gap[k], c.2 as f64 * tr.hw * 0.55);
            let o = SkinOpt {
                skin: c.0,
                c: c.1,
                i: k as u32,
                s: (k == 0).then_some(1.0),
                tag: k as u32 + 1,
                ..Default::default()
            };
            items.extend(skin_item(&cam, p.x, p.y, 0.0, p.h, o));
        }
        let dr = draw_all(&mut fr, &wd, &cam, &mut cache, &mut items, t);
        for d in &dr {
            if d.tag > 0 {
                let b = d.bounds();
                tags += &format!("{} {:.0} {} ", d.tag - 1, d.x, b.1);
            }
        }
        tags += "\n";
        let mut im = image::RgbImage::new(w as u32, h as u32);
        for (j, p) in fr.px.iter().enumerate() {
            im.put_pixel((j % w) as u32, (j / w) as u32, image::Rgb([*p as u8, (*p >> 8) as u8, (*p >> 16) as u8]));
        }
        im.save(format!("{dir}/f{i:03}.png")).unwrap();
    }
    std::fs::write(format!("{dir}/tag.txt"), tags).unwrap();
}
