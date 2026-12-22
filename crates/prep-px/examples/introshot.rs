//! Il foglio delle intro in prima persona, tutte le skin:
//! `cargo run -p prep-px --example introshot -- out.png [secondi] [LxA] [skin,skin…]`.
use prep_px::canvas::{rgb, Frame};
use prep_px::draw::{draw_all, prop_items, skin_item, Cache, SkinOpt};
use prep_px::intro;
use prep_px::models::SKINS;
use prep_px::scene::{background, World};
use prep_px::sol::Sky;
use prep_px::track::Env;

fn main() {
    let out = std::env::args().nth(1).unwrap_or("intro.png".into());
    let u: f64 = std::env::args().nth(2).and_then(|v| v.parse().ok()).unwrap_or(1.75);
    let (w, h) = std::env::args()
        .nth(3)
        .and_then(|v| v.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))))
        .unwrap_or((200usize, 150usize));
    let scelte: Vec<&str> = match std::env::args().nth(4) {
        Some(v) => SKINS.iter().copied().filter(|s| v.split(',').any(|x| x == *s)).collect(),
        None => SKINS.to_vec(),
    };
    let cols = if w > h { 2.min(scelte.len()) } else { 6.min(scelte.len()) };
    let k = (700 / w.max(h)).clamp(1, 4) as u32;
    let rows = scelte.len().div_ceil(cols);
    let mut im = image::RgbImage::new((w * cols) as u32 * k, (h * rows) as u32 * k);
    let worlds: Vec<World> = Env::ALL.iter().map(|e| World::new(*e, Sky::Day)).collect();
    let mut cache = Cache::default();
    const COL: [u32; 6] = [0xe53935, 0x2b8fd6, 0x1f9d55, 0xffb13b, 0xa36bff, 0x00acc1];
    for (n, sk) in scelte.iter().enumerate() {
        let wd = &worlds[n % worlds.len()];
        let s0 = 300.0 + n as f64 * 137.0 + intro::advance(u);
        let a = wd.t.pt(s0, -wd.t.hw * 0.3);
        let cam = intro::camera(a.x, a.y, a.h, sk, w, h, 0.0);
        let mut fr = Frame::new(w, h);
        cache.begin_frame();
        background(wd, &mut fr.px, &cam, u);
        let mut items = vec![];
        prop_items(wd, &cam, &mut items, u);
        for j in 0..2 {
            let b = wd.t.pt(s0 + 70.0 + j as f64 * 40.0 - intro::advance(u) * 0.5, wd.t.hw * (0.4 - j as f64 * 0.7));
            let o = SkinOpt {
                skin: SKINS[(n + j + 1) % SKINS.len()],
                c: COL[(n + j) % 6],
                i: j as u32,
                ..Default::default()
            };
            items.extend(skin_item(&cam, b.x, b.y, 0.0, b.h, o));
        }
        draw_all(&mut fr, wd, &cam, &mut cache, &mut items, u);
        intro::overlay(&mut fr, &mut intro::Cockpit::default(), sk, COL[n % 6], 0, u, u, &cam, Sky::Day);
        fr.rect(1, 1, prep_px::canvas::text_w(sk, 1) + 4, 9, rgb(0x0d0f14));
        fr.text(sk, 3, 3, rgb(0xffffff), 1);
        let (ox, oy) = ((n % cols) * w, (n / cols) * h);
        for (i, v) in fr.px.iter().enumerate() {
            for dy in 0..k {
                for dx in 0..k {
                    let (x, y) = ((ox + i % w) as u32 * k + dx, (oy + i / w) as u32 * k + dy);
                    im.put_pixel(x, y, image::Rgb([*v as u8, (*v >> 8) as u8, (*v >> 16) as u8]));
                }
            }
        }
    }
    im.save(out).unwrap();
}
