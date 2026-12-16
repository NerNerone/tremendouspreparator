//! La scena in Rust è quella dei mockup: stesse piste, stessi oggetti lungo la pista, stesso
//! sfondo pixel per pixel (golden prodotti con `scene3.js`, `tests/golden/scena`).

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
