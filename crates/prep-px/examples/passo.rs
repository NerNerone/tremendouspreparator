//! Il passo di una skin: gli 8 fotogrammi di fila, di fianco: `cargo run -p prep-px --example passo -- drago out.png`.
use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, skin_item, Cache, SkinOpt};
use prep_px::scene::{background, Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::track::Env;

fn main() {
    let skin = std::env::args().nth(1).unwrap_or("orsogufo".into());
    let out = std::env::args().nth(2).unwrap_or("skin.png".into());
    let (w, h) = (560usize, 100usize);
    let wd = World::new(Env::Natura, Sky::Day);
    let a = wd.t.at(600.0);
    let f = w as f64 * 0.9;
    let cam = Camera::new(a.x, a.y, 14.0, a.h, 260.0, f, w, h, AZ0, EL0, 34.0, None);
    let mut fr = Frame::new(w, h);
    let mut cache = Cache::default();
    cache.begin_frame();
    background(&wd, &mut fr.px, &cam, 1.0);
    let mut items = vec![];
    for i in 0..8 {
        let b = wd.t.pt(600.0, 0.0);
        let o = SkinOpt {
            skin: prep_px::draw::skin_id(&skin),
            c: 0xe53935,
            fr: Some(i),
            at: Some((36.0 + i as f64 * 68.0, 80.0)),
            gat: Some((36.0 + i as f64 * 68.0, 80.0)),
            s: Some(prep_px::draw::lod2(1.0)),
            ..Default::default()
        };
        items.extend(skin_item(&cam, b.x, b.y, 0.0, b.h, o));
    }
    draw_all(&mut fr, &wd, &cam, &mut cache, &mut items, 1.0);
    let k = 3u32;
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
