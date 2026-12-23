//! Il pit stop su tutti i mezzi: si vede da ogni distanza, entra, resta fermo e riparte.
use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, prop_items, skin_item, Cache, SkinOpt};
use prep_px::models::SKINS;
use prep_px::scene::{background, Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::sosta::{sosta, sosta_mezzo, Fermo, Sosta, RIPARTE};
use prep_px::track::Env;
use std::sync::OnceLock;

const W: usize = 220;
const H: usize = 130;

fn mondo() -> &'static World {
    static M: OnceLock<World> = OnceLock::new();
    M.get_or_init(|| World::new(Env::Centro, Sky::Day))
}

fn diversi(a: &Frame, b: &Frame) -> Vec<(i64, i64)> {
    (0..W * H).filter(|i| a.px[*i] != b.px[*i]).map(|i| ((i % W) as i64, (i / W) as i64)).collect()
}

fn ai_box(ca: &mut Cache, skin: &'static str, lato: f64, s: f64, da: f64, via: Option<f64>, scena: bool) -> Frame {
    let w = mondo();
    let p = w.t.pt(900.0, lato * (w.t.hw + 20.0));
    let f = 190.0;
    let cam = Camera::new(p.x, p.y, 14.0, p.h, f / s, f, W, H, AZ0, EL0, 34.0, Some((0.0, 10.0)));
    let mut fr = Frame::new(W, H);
    background(w, &mut fr.px, &cam, 0.0);
    let mut items = vec![];
    prop_items(w, &cam, &mut items, 0.0);
    let m = sosta_mezzo(skin, 0, da, via);
    let o = SkinOpt { skin, v: m.v, fr: m.fr.or(Some(0)), tag: 1, ..Default::default() };
    items.extend(skin_item(&cam, p.x, p.y, m.z, p.h, o));
    if scena {
        let car = Fermo { skin, x: p.x, y: p.y, h: p.h, c: 0xe53935, ..Default::default() };
        sosta(&cam, w, &Sosta { car, da, via }, &mut items);
    }
    ca.begin_frame();
    draw_all(&mut fr, w, &cam, ca, &mut items, 0.0);
    fr
}

#[test]
fn il_pit_stop_si_vede_su_ogni_mezzo() {
    let mut ca = Cache::exact();
    for skin in SKINS {
        for lato in [-1.0, 1.0] {
            for (s, minimo) in [(1.0, 1500), (0.5, 350), (0.25, 60)] {
                for (da, via) in [(3.0, None), (1200.0, None), (30.4, Some(0.4))] {
                    let a = ai_box(&mut ca, skin, lato, s, da, via, false);
                    let b = ai_box(&mut ca, skin, lato, s, da, via, true);
                    let n = diversi(&a, &b).len();
                    assert!(n >= minimo, "{skin} lato {lato} s={s} da={da}: {n} pixel");
                }
            }
        }
        // prima che cominci e dopo che è finita, niente
        for (da, via) in [(-0.1, None), (30.0, Some(RIPARTE))] {
            let a = ai_box(&mut ca, skin, 1.0, 1.0, da, via, false);
            assert!(a.px == ai_box(&mut ca, skin, 1.0, 1.0, da, via, true).px, "{skin} {da}");
        }
    }
}

#[test]
fn il_mezzo_entra_si_ferma_e_riparte() {
    for skin in SKINS {
        let v = 1 << 20;
        let m = |da, via| sosta_mezzo(skin, v, da, via);
        assert_eq!(m(0.0, None).dentro, 0.0);
        assert_eq!(m(5.0, None).dentro, 1.0);
        assert!(m(5.0, None).fr.is_some(), "{skin} corre da fermo");
        assert_eq!(m(9.0, Some(0.0)).dentro, 1.0);
        assert_eq!(m(9.0, Some(RIPARTE)).dentro, 0.0);
        // ripartito: di nuovo i suoi abiti, a terra, col passo di sempre
        let f = m(9.0, Some(RIPARTE));
        assert!(f.fr.is_none() && f.v == v && f.z == 0.0, "{skin}");
        // la quota non salta mai
        for q in 0..400 {
            let (a, b) = (m(q as f64 / 100.0, None).z, m((q + 1) as f64 / 100.0, None).z);
            assert!((a - b).abs() < 0.8, "{skin} {q}");
        }
    }
}

#[test]
fn quadri_piccolissimi() {
    let w = mondo();
    let p = w.t.at(900.0);
    for (ww, hh) in [(0, 0), (1, 1), (9, 3)] {
        let cam = Camera::new(p.x, p.y, 14.0, p.h, 190.0, 190.0, ww, hh, AZ0, EL0, 34.0, None);
        for skin in SKINS {
            let mut out = vec![];
            let car = Fermo { skin, x: p.x, y: p.y, h: p.h, ..Default::default() };
            sosta(&cam, w, &Sosta { car, da: 2.0, via: None }, &mut out);
            if ww > 0 {
                draw_all(&mut Frame::new(ww, hh), w, &cam, &mut Cache::exact(), &mut out, 1.0);
            }
        }
    }
}
