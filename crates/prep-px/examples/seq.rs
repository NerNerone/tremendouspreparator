//! Quadri consecutivi con la telecamera che segue una monoposto come nell'app (30 al secondo):
//! `cargo run -p prep-px --example seq -- cartella [ambiente] [quadri]`. Serve a vedere se la
//! scena resta ferma mentre ci si muove.
use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, prop_items, skin_item, Cache, SkinOpt};
use prep_px::scene::{background, Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::track::Env;

fn main() {
    let dir = std::env::args().nth(1).unwrap_or("seq".into());
    let env = std::env::args().nth(2).and_then(|n| Env::from_name(&n)).unwrap_or(Env::Natura);
    let n: usize = std::env::args().nth(3).and_then(|v| v.parse().ok()).unwrap_or(12);
    std::fs::create_dir_all(&dir).unwrap();
    let (w, h) = (190usize, 120usize);
    let wd = World::new(env, Sky::Day);
    let mut cache = Cache::default();
    // un giro al minuto
    let v = wd.t.l / 60.0;
    for i in 0..n {
        let t = 2.0 + i as f64 / 30.0;
        let s = 1200.0 + v * t;
        let me = wd.t.at(s);
        let look = wd.t.at(s + 60.0);
        let fo = (w as f64 * 0.95).min(h as f64 * 1.5);
        let cam = Camera::new(me.x, me.y, 14.0, look.h, fo * 1.02, fo, w, h, AZ0, EL0, 34.0, None);
        let mut fr = Frame::new(w, h);
        cache.begin_frame();
        background(&wd, &mut fr.px, &cam, t);
        let mut items = vec![];
        prop_items(&wd, &cam, &mut items, t);
        let o = SkinOpt { skin: "mono", c: 0x2b8fd6, s: Some(1.0), tag: 1, ..Default::default() };
        items.extend(skin_item(&cam, me.x, me.y, 0.0, me.h, o));
        draw_all(&mut fr, &wd, &cam, &mut cache, &mut items, t);
        let mut im = image::RgbImage::new(w as u32, h as u32);
        for (j, p) in fr.px.iter().enumerate() {
            im.put_pixel((j % w) as u32, (j / w) as u32, image::Rgb([*p as u8, (*p >> 8) as u8, (*p >> 16) as u8]));
        }
        im.save(format!("{dir}/f{i:03}.png")).unwrap();
    }
}
