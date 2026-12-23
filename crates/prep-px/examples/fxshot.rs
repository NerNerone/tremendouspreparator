//! Un quadro di prova con tutti gli effetti: `cargo run -p prep-px --example fxshot -- out.png`.
use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, prop_items, skin_item, Cache, SkinOpt};
use prep_px::fx;
use prep_px::scene::{background, Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::track::Env;

fn main() {
    let out = std::env::args().nth(1).unwrap_or("fx.png".into());
    let (w, h) = (200usize, 150usize);
    let wd = World::new(Env::Circuito, Sky::Day);
    let s: f64 = std::env::var("S").ok().and_then(|v| v.parse().ok()).unwrap_or(900.0);
    let t = 2.3;
    let a = wd.t.at(s);
    let look = wd.t.at(s + 60.0);
    let f = (w as f64 * 0.95).min(h as f64 * 1.5);
    let cam = Camera::new(a.x, a.y, 14.0, look.h, f * 1.02, f, w, h, AZ0, EL0, 34.0, None);
    let mut fr = Frame::new(w, h);
    let mut cache = Cache::default();
    cache.begin_frame();
    background(&wd, &mut fr.px, &cam, t);
    let mut items = vec![];
    prop_items(&wd, &cam, &mut items, t);
    let sets = [
        fx::RITMO | fx::GOLD | fx::UP | fx::TYRES,
        fx::FOCUS | fx::PB,
        fx::SMOKE | fx::DRAFT | fx::PLAN,
        fx::YELLOW | fx::DOWN,
    ];
    let mut fxc = vec![];
    for (i, set) in sets.iter().enumerate() {
        let b = wd.t.pt(s + 20.0 + i as f64 * 26.0, [-20.0, 20.0, -20.0, 20.0][i]);
        let tag = i as u32 + 1;
        let col = [0xe53935, 0x2b8fd6, 0x1f9d55, 0xffb13b][i];
        items.extend(skin_item(&cam, b.x, b.y, 0.0, b.h, SkinOpt { c: col, tag, i: i as u32, ..Default::default() }));
        let (chute, zap) = (i == 1, i == 3);
        let fx = fx::gate(*set, true, false, chute, zap);
        let (x, y, h) = (b.x, b.y, b.h);
        fxc.push(fx::FxCar {
            tag,
            i: i as u32,
            x,
            y,
            h,
            c: col,
            fx,
            zap,
            chute,
            level: 1.0,
            plan: 0.8,
            seed: i as u32,
            ..Default::default()
        });
    }
    fx::items(&cam, &fxc, t, &mut items);
    let drawn = draw_all(&mut fr, &wd, &cam, &mut cache, &mut items, t);
    fx::overlays(&mut fr, &cam, &fxc, &drawn, t);
    let k = 4u32;
    let mut im = image::RgbImage::new(w as u32 * k, h as u32 * k);
    for (i, v) in fr.px.iter().enumerate() {
        for dy in 0..k {
            for dx in 0..k {
                im.put_pixel(
                    (i % w) as u32 * k + dx,
                    (i / w) as u32 * k + dy,
                    image::Rgb([*v as u8, (*v >> 8) as u8, (*v >> 16) as u8]),
                );
            }
        }
    }
    im.save(out).unwrap();
}
