//! La scena in Rust è quella dei mockup: stesse piste, stessi oggetti lungo la pista, stesso
//! sfondo pixel per pixel (golden prodotti con `scene3.js`, `tests/golden/scena`).

use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, edges, prop_items, skin_id, skin_item, Cache, SkinOpt};
use prep_px::fx;
use prep_px::models::SKINS;
use prep_px::scene::{background, Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::track::{props, track, Env, Gen, Kind};
use serde_json::Value;
use std::path::{Path, PathBuf};

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/scena")
}

fn load(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir().join(name)).unwrap()).unwrap()
}

fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

#[test]
fn piste_come_nei_mockup() {
    let g = load("piste.json");
    for env in Env::ALL {
        let t = track(env);
        let e = &g[env.name()];
        assert_eq!(t.ns as u64, e["NS"].as_u64().unwrap(), "{}: campioni", env.name());
        assert!((t.l - f(&e["L"])).abs() < 1e-9);
        for s in e["S"].as_array().unwrap() {
            let i = s[0].as_u64().unwrap() as usize;
            assert!(
                (t.sx[i] - f(&s[1])).abs() < 1e-6 && (t.sy[i] - f(&s[2])).abs() < 1e-6,
                "{} campione {i}",
                env.name()
            );
        }
        let mut diverse = 0;
        for q in e["Q"].as_array().unwrap() {
            let (x, y) = (f(&q[0]), f(&q[1]));
            let got = t.query(x, y);
            let ok = match got {
                Some((qd, qs)) => q[2] == 1 && (qd - f(&q[3])).abs() < 1e-6 && (qs - f(&q[4])).abs() < 1e-6,
                None => q[2] == 0,
            };
            diverse += (!ok) as usize;
            assert_eq!(t.side(x, y), f(&q[5]));
        }
        assert_eq!(diverse, 0, "{}: query diverse", env.name());
    }
}

#[test]
fn oggetti_come_nei_mockup() {
    let g = load("oggetti.json");
    for env in Env::ALL {
        let t = track(env);
        let p = props(env, &t);
        let e = &g[env.name()];
        assert_eq!(p.len() as u64, e["n"].as_u64().unwrap(), "{}: quanti oggetti", env.name());
        for o in e["P"].as_array().unwrap() {
            let i = o[0].as_u64().unwrap() as usize;
            let q = &p[i];
            let kind = match &q.k {
                Kind::Solid { id, .. } => format!("solid:{id}"),
                Kind::Gen { g, .. } => format!(
                    "gen:{}",
                    match g {
                        Gen::Tree => "tree",
                        Gen::Pine => "pine",
                        Gen::Palm => "palm",
                        Gen::Umbrella => "umbrella",
                        Gen::Cipresso => "cipresso",
                        Gen::Olivo => "olivo",
                    }
                ),
                Kind::Rail { .. } => "rail".into(),
                Kind::Gantry { .. } => "gantry".into(),
                Kind::Sign { .. } => "sign".into(),
            };
            assert_eq!(kind, o[5].as_str().unwrap(), "{} oggetto {i}", env.name());
            for (a, b) in [(q.s, &o[1]), (q.d, &o[2]), (q.x, &o[3]), (q.y, &o[4])] {
                assert!((a - f(b)).abs() < 1e-6, "{} oggetto {i}: {a} invece di {b}", env.name());
            }
            if let Kind::Gen { hgt, .. } = q.k {
                assert!((hgt - f(&o[6])).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn sfondi_come_nei_mockup() {
    let m = load("sfondi.json");
    let mut falliti = vec![];
    for c in m.as_array().unwrap() {
        let env = Env::from_name(c["env"].as_str().unwrap()).unwrap();
        let sky = match c["sky"].as_str().unwrap() {
            "night" => Sky::Night,
            "sunset" => Sky::Sunset,
            _ => Sky::Day,
        };
        let w = World::new(env, sky);
        let png = image::open(dir().join(c["png"].as_str().unwrap())).unwrap().to_rgb8();
        let (pw, ph) = (png.width() as usize, png.height() as usize);
        let me = w.t.at(f(&c["s"]));
        let cam =
            Camera::new(me.x, me.y, 14.0, f(&c["hd"]), f(&c["f"]) * 1.02, f(&c["f"]), pw, ph, AZ0, EL0, 34.0, None);
        assert_eq!(cam.yh, c["yH"].as_i64().unwrap());
        let mut buf = vec![0u32; pw * ph];
        background(&w, &mut buf, &cam, f(&c["t"]));
        let mut diversi = 0;
        for (i, v) in buf.iter().enumerate() {
            let p = png.get_pixel((i % pw) as u32, (i / pw) as u32).0;
            diversi += ([(*v & 255) as u8, (*v >> 8 & 255) as u8, (*v >> 16 & 255) as u8] != p) as usize;
        }
        // seni e logaritmi non identici bit per bit: qualche pixel di confine
        if diversi > std::env::var("TOLL").map(|v| v.parse().unwrap()).unwrap_or(pw * ph / 400) {
            falliti.push(format!("{}: {diversi} pixel diversi", c["png"]));
        }
    }
    assert!(falliti.is_empty(), "{}", falliti.join("\n"));
}

fn hex(v: &Value) -> u32 {
    u32::from_str_radix(v.as_str().unwrap().trim_start_matches('#'), 16).unwrap()
}

fn sky_of(s: &str) -> Sky {
    match s {
        "night" => Sky::Night,
        "sunset" => Sky::Sunset,
        _ => Sky::Day,
    }
}

/// Un quadro intero come nei mockup: sfondo, oggetti, tre avversari e la propria skin.
#[test]
fn quadri_come_nei_mockup() {
    let m = load("quadri.json");
    let mut falliti = vec![];
    let mut cache = Cache::exact();
    for c in m.as_array().unwrap() {
        let env = Env::from_name(c["env"].as_str().unwrap()).unwrap();
        let w = World::new(env, sky_of(c["sky"].as_str().unwrap()));
        let png = image::open(dir().join(c["png"].as_str().unwrap())).unwrap().to_rgb8();
        let (pw, ph) = (png.width() as usize, png.height() as usize);
        let (t, s, fo) = (f(&c["t"]), f(&c["s"]), f(&c["f"]));
        let cam = Camera::new(f(&c["x"]), f(&c["y"]), 14.0, f(&c["lh"]), fo * 1.02, fo, pw, ph, AZ0, EL0, 34.0, None);
        let mut fr = Frame::new(pw, ph);
        cache.begin_frame();
        background(&w, &mut fr.px, &cam, t);
        let mut items = vec![];
        prop_items(&w, &cam, &mut items, t);
        for (i, o) in c["others"].as_array().unwrap().iter().enumerate() {
            let a = w.t.pt(s + f(&o["ds"]), f(&o["lane"]));
            let so = SkinOpt {
                skin: skin_id(o["skin"].as_str().unwrap()),
                c: hex(&o["c"]),
                i: i as u32 + 1,
                shade: o["shade"].as_f64().unwrap_or(0.0),
                ..Default::default()
            };
            items.extend(skin_item(&cam, a.x, a.y, o["z"].as_f64().unwrap_or(0.0), a.h, so));
        }
        let me = SkinOpt { skin: skin_id(c["me"].as_str().unwrap()), c: 0xe53935, s: Some(1.0), ..Default::default() };
        items.extend(skin_item(&cam, f(&c["x"]), f(&c["y"]), 0.0, f(&c["hd"]), me));
        let drawn = draw_all(&mut fr, &w, &cam, &mut cache, &mut items, t);
        assert!(!drawn.is_empty());
        edges(&mut fr);
        let mut diversi = 0;
        for (i, v) in fr.px.iter().enumerate() {
            let p = png.get_pixel((i % pw) as u32, (i / pw) as u32).0;
            diversi += ([(*v & 255) as u8, (*v >> 8 & 255) as u8, (*v >> 16 & 255) as u8] != p) as usize;
        }
        if diversi > std::env::var("TOLL").map(|v| v.parse().unwrap()).unwrap_or(10) {
            falliti.push(format!("{}: {diversi} pixel diversi", c["png"]));
        }
        // gli alberi hanno ormai una forma fissa per oggetto (nei mockup cambiava con l'altezza
        // e in movimento sfarfallava): i quadri di riferimento si rifanno con AGGIORNA=1
        if std::env::var("AGGIORNA").is_ok() {
            let mut im = image::RgbImage::new(pw as u32, ph as u32);
            for (i, v) in fr.px.iter().enumerate() {
                im.put_pixel(
                    (i % pw) as u32,
                    (i / pw) as u32,
                    image::Rgb([*v as u8, (*v >> 8) as u8, (*v >> 16) as u8]),
                );
            }
            im.save(dir().join(c["png"].as_str().unwrap())).unwrap();
        }
        if std::env::var("SALVA").is_ok() {
            let mut im = image::RgbImage::new(pw as u32, ph as u32);
            for (i, v) in fr.px.iter().enumerate() {
                im.put_pixel(
                    (i % pw) as u32,
                    (i / pw) as u32,
                    image::Rgb([*v as u8, (*v >> 8) as u8, (*v >> 16) as u8]),
                );
            }
            im.save(std::env::temp_dir().join(format!("rs_{}", c["png"].as_str().unwrap()))).unwrap();
        }
    }
    assert!(falliti.is_empty(), "{}", falliti.join("\n"));
}

/// Nessun panico in nessun caso: ogni ambiente, cielo, skin e misura (anche 0×0 e 1×1), con la
/// cache limitata come nell'app.
#[test]
fn nessun_panico() {
    let mut cache = Cache::new(3, 200_000);
    for (k, env) in Env::ALL.iter().enumerate() {
        for sky in [Sky::Day, Sky::Sunset, Sky::Night] {
            let w = World::new(*env, sky);
            for (j, (pw, ph)) in [(0usize, 0usize), (1, 1), (2, 300), (300, 2), (37, 61), (220, 140)].iter().enumerate()
            {
                let s = w.t.l * ((k * 7 + j) as f64 * 0.13 % 1.0);
                let a = w.t.at(s);
                let fo = (*pw as f64 * 0.95).min(*ph as f64 * 1.5);
                let cam = Camera::new(a.x, a.y, 14.0, a.h, fo * 1.02, fo, *pw, *ph, AZ0, EL0, 34.0, None);
                let mut fr = Frame::new(*pw, *ph);
                cache.begin_frame();
                assert!(cache.bytes() <= 200_000);
                background(&w, &mut fr.px, &cam, 3.0);
                let mut items = vec![];
                prop_items(&w, &cam, &mut items, 3.0);
                let mut fxc = vec![];
                for (i, sk) in SKINS.iter().enumerate() {
                    let b = w.t.pt(s + i as f64 * 9.0 - 40.0, (i % 5) as f64 * 6.0 - 12.0);
                    let tag = i as u32 + 1;
                    let o = SkinOpt { skin: sk, i: i as u32, shade: (i % 3) as f64 * 0.4, tag, ..Default::default() };
                    items.extend(skin_item(&cam, b.x, b.y, (i % 4) as f64 * 10.0, b.h, o));
                    fxc.push(fx::FxCar {
                        tag,
                        skin: sk,
                        i: i as u32,
                        v: 0,
                        s: None,
                        x: b.x,
                        y: b.y,
                        h: b.h,
                        pos: s + i as f64 * 9.0,
                        c: 0xe53935,
                        fx: 1 << (i % 11) | 1 << ((i + 3) % 11),
                        zap: i % 3 == 0,
                        chute: i % 4 == 0,
                        level: (i % 4) as f64 / 3.0,
                        plan: 0.5,
                        seed: i as u32,
                        ..Default::default()
                    });
                }
                fx::items(&cam, &fxc, 3.0, &mut items);
                let drawn = draw_all(&mut fr, &w, &cam, &mut cache, &mut items, 3.0);
                fx::overlays(&mut fr, &cam, &fxc, &drawn, 3.0);
                edges(&mut fr);
            }
        }
    }
}
