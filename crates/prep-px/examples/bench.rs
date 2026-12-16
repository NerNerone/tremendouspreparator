//! Tempo per quadro: `cargo run --release -p prep-px --example bench`.
use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, prop_items, skin_item, Cache, SkinOpt};
use prep_px::models::SKINS;
use prep_px::scene::{background, Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::track::Env;
use std::time::Instant;

fn main() {
    for (w, h) in [(160usize, 120usize), (180, 320), (320, 180)] {
        for env in Env::ALL {
            let wd = World::new(env, Sky::Day);
            let mut cache = Cache::default();
            let mut fr = Frame::new(w, h);
            let (mut tot, mut max, mut first, mut bg) = (0f64, 0f64, 0f64, 0f64);
            let (mut rn, mut rmax) = (0usize, 0usize);
            let n: usize = std::env::var("N").map(|v| v.parse().unwrap()).unwrap_or(150);
            for k in 0..n {
                let t0 = Instant::now();
                let t = k as f64 / 30.0;
                let s = t * 290.0;
                let a = wd.t.at(s);
                let look = wd.t.at(s + 60.0);
                let f = (w as f64 * 0.95).min(h as f64 * 1.5);
                let cam = Camera::new(a.x, a.y, 14.0, look.h, f * 1.02, f, w, h, AZ0, EL0, 34.0, None);
                cache.begin_frame();
                let tb = Instant::now();
                background(&wd, &mut fr.px, &cam, t);
                bg += tb.elapsed().as_secs_f64() * 1000.0;
                let mut items = vec![];
                prop_items(&wd, &cam, &mut items, t);
                for i in 0..6 {
                    let b = wd.t.pt(s + 15.0 + i as f64 * 22.0, (i % 3) as f64 * 9.0 - 9.0);
                    let o = SkinOpt { skin: SKINS[(i * 5) % SKINS.len()], i: i as u32, ..Default::default() };
                    items.extend(skin_item(&cam, b.x, b.y, 0.0, b.h, o));
                }
                items.extend(skin_item(&cam, a.x, a.y, 0.0, a.h, SkinOpt { s: Some(1.0), ..Default::default() }));
                draw_all(&mut fr, &wd, &cam, &mut cache, &mut items, t);
                rn += cache.rendered;
                rmax = rmax.max(cache.rendered);
                let ms = t0.elapsed().as_secs_f64() * 1000.0;
                if k == 0 {
                    first = ms;
                } else {
                    tot += ms;
                    max = max.max(ms);
                }
            }
            println!(
                "{w}x{h} {:<10} primo {first:6.1} ms  medio {:5.2} ms  max {max:5.1} ms  cache {} ({} kB) sfondo {:5.2} nuovi {:.1}/{rmax}",
                env.name(),
                tot / (n - 1) as f64,
                cache.len(),
                cache.bytes() / 1024,
                bg / n as f64,
                rn as f64 / n as f64
            );
        }
    }
}
