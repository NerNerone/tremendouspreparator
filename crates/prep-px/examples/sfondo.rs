//! Disegna uno sfondo di prova in PNG (per confrontarlo coi mockup).
use prep_px::scene::{background, Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::track::Env;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let env = Env::from_name(&a[1]).unwrap();
    let sky = match a[2].as_str() {
        "night" => Sky::Night,
        "sunset" => Sky::Sunset,
        _ => Sky::Day,
    };
    let n = |i: usize| a[i].parse::<f64>().unwrap();
    let (s, h, f, t) = (n(3), n(4), n(5), n(6));
    let (w, hh) = (160usize, 120usize);
    let wo = World::new(env, sky);
    let me = wo.t.at(s);
    let cam = Camera::new(me.x, me.y, 14.0, h, f * 1.02, f, w, hh, AZ0, EL0, 34.0, None);
    let mut buf = vec![0u32; w * hh];
    background(&wo, &mut buf, &cam, t);
    let mut im = image::RgbImage::new(w as u32, hh as u32);
    for (i, v) in buf.iter().enumerate() {
        im.put_pixel(
            (i % w) as u32,
            (i / w) as u32,
            image::Rgb([(*v & 255) as u8, (*v >> 8 & 255) as u8, (*v >> 16 & 255) as u8]),
        );
    }
    im.save(&a[7]).unwrap();
}
