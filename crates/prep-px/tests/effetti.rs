//! Gli effetti di gara su tutti i mezzi: si vedono, stanno nel loro spazio, non
//! lampeggiano troppo e lo stesso istante dà sempre lo stesso quadro.
use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, skin_item, Cache, Drawn, SkinOpt};
use prep_px::fx::{self, FxCar};
use prep_px::models::SKINS;
use prep_px::scene::{Camera, World, AZ0, EL0};
use prep_px::sol::Sky;
use prep_px::track::Env;
use std::sync::OnceLock;

const W: usize = 220;
const H: usize = 130;

fn mondo() -> &'static World {
    static M: OnceLock<World> = OnceLock::new();
    M.get_or_init(|| World::new(Env::Centro, Sky::Day))
}
/// Nome, bit, cortocircuito, paracadute.
const EFFETTI: [(&str, u32, bool, bool); 13] = [
    ("ritmo", fx::RITMO, false, false),
    ("gomme", fx::TYRES, false, false),
    ("focus", fx::FOCUS, false, false),
    ("fumo", fx::SMOKE, false, false),
    ("scia", fx::DRAFT, false, false),
    ("gialla", fx::YELLOW, false, false),
    ("piano", fx::PLAN, false, false),
    ("record", fx::PB, false, false),
    ("oro", fx::GOLD, false, false),
    ("più", fx::UP, false, false),
    ("meno", fx::DOWN, false, false),
    ("corto", 0, true, false),
    ("freno", 0, false, true),
];

/// Un mezzo da solo sul fondo vuoto, a scala `s`, con la cinepresa ferma.
fn quadro(ca: &mut Cache, skin: &'static str, e: (u32, bool, bool), s: f64, t: f64, yaw: f64) -> (Frame, Vec<Drawn>) {
    let w = mondo();
    let p = w.t.at(900.0);
    let f = 190.0;
    let cam = Camera::new(p.x, p.y, 14.0, p.h, f / s, f, W, H, AZ0, EL0, 34.0, Some((0.0, 10.0)));
    let mut fr = Frame::new(W, H);
    fr.px.fill(0xff60_6a70);
    let c = 0x2b8fd6;
    let o = SkinOpt { skin, c, tag: 1, yaw, ..Default::default() };
    let mut items: Vec<_> = skin_item(&cam, p.x, p.y, 0.0, p.h, o).into_iter().collect();
    let car = FxCar {
        tag: 1,
        skin,
        x: p.x,
        y: p.y,
        h: p.h,
        yaw,
        c,
        pos: 900.0 + t * 90.0,
        fx: e.0,
        zap: e.1,
        chute: e.2,
        level: 1.0,
        plan: 1.0,
        ..Default::default()
    };
    ca.begin_frame();
    let cars = [car];
    fx::items(&cam, &cars, t, &mut items);
    let d = draw_all(&mut fr, w, &cam, ca, &mut items, t);
    fx::overlays(&mut fr, &cam, &cars, &d, t);
    (fr, d)
}
fn diversi(a: &Frame, b: &Frame) -> Vec<(i64, i64)> {
    (0..W * H).filter(|i| a.px[*i] != b.px[*i]).map(|i| ((i % W) as i64, (i / W) as i64)).collect()
}

#[test]
fn ogni_effetto_si_vede_su_ogni_mezzo_e_sta_al_suo_posto() {
    let mut ca = Cache::exact();
    let mut guai = vec![];
    for skin in SKINS {
        for (s, minimo) in [(1.0, 90), (0.5, 24), (0.25, 7)] {
            for (n, b, zap, chute) in EFFETTI {
                let mut visti = 0;
                for t in [2.3, 2.75, 3.1] {
                    let (a, d) = quadro(&mut ca, skin, (0, false, false), s, t, 0.0);
                    let (f, _) = quadro(&mut ca, skin, (b, zap, chute), s, t, 0.0);
                    let px = diversi(&a, &f);
                    visti = visti.max(px.len());
                    // ampio, ma attorno al mezzo
                    let (x0, y0, x1, y1) = d[0].bounds();
                    let m = (74.0 * s) as i64 + 6;
                    if let Some(p) = px.iter().find(|p| p.0 < x0 - m || p.0 > x1 + m || p.1 < y0 - m || p.1 > y1 + m) {
                        guai.push(format!("{skin} {n} s={s} t={t}: arriva in {p:?}, mezzo {:?}", d[0].bounds()));
                    }
                    // il mezzo resta riconoscibile: l'effetto non ne copre più di metà
                    let dentro = px.iter().filter(|p| p.0 >= x0 && p.0 < x1 && p.1 >= y0 && p.1 < y1);
                    let tot = ((x1 - x0) * (y1 - y0)) as usize;
                    let sopra = dentro.count();
                    if n != "record" && sopra * 100 > tot * 65 {
                        guai.push(format!("{skin} {n} s={s} t={t}: copre {sopra} di {tot}"));
                    }
                }
                if visti < minimo {
                    guai.push(format!("{skin} {n} s={s}: solo {visti} pixel"));
                }
            }
        }
    }
    assert!(guai.is_empty(), "{} guai\n{}", guai.len(), guai.join("\n"));
}

/// La faccia del pilota (la parte alta del mezzo, vicino al centro) resta quasi tutta scoperta.
#[test]
fn il_pilota_si_vede() {
    let mut ca = Cache::exact();
    let mut guai = vec![];
    for skin in SKINS {
        for (n, b, zap, chute) in EFFETTI {
            if zap {
                continue;
            }
            for t in [2.3, 2.75] {
                let (a, d) = quadro(&mut ca, skin, (0, false, false), 1.0, t, 0.0);
                let (f, _) = quadro(&mut ca, skin, (b, zap, chute), 1.0, t, 0.0);
                let (x, y0) = (d[0].x as i64, d[0].bounds().1);
                let fondo = a.px[0];
                let testa = |p: &(i64, i64)| {
                    (p.0 - x).abs() < 12 && p.1 >= y0 && p.1 < y0 + 14 && a.px[p.1 as usize * W + p.0 as usize] != fondo
                };
                let tot = (0..W * H).filter(|i| testa(&((i % W) as i64, (i / W) as i64))).count().max(1);
                let coperti = diversi(&a, &f).iter().filter(|p| testa(p)).count();
                if coperti * 100 > tot * 35 {
                    guai.push(format!("{skin} {n} t={t}: testa coperta {coperti}/{tot}"));
                }
            }
        }
    }
    assert!(guai.is_empty(), "{} guai\n{}", guai.len(), guai.join("\n"));
}

/// La corona si vede tutta anche nell'app: tra la testa e il nome c'è un pixel solo, e nel posto del
/// nome (che la coprirebbe) non arriva oro.
#[test]
fn la_corona_non_finisce_sotto_il_nome() {
    let mut ca = Cache::exact();
    let mut guai = vec![];
    for skin in SKINS {
        for s in [1.0, 0.7, 0.5, 0.25] {
            // di muso no: lì dietro il mezzo si vede, in prospettiva, il tappeto d'oro
            for yaw in [0.0, 1.0, 2.2] {
                let (a, d) = quadro(&mut ca, skin, (0, false, false), s, 2.45, yaw);
                let (f, _) = quadro(&mut ca, skin, (fx::GOLD, false, false), s, 2.45, yaw);
                let (x, y0) = (d[0].x as i64, d[0].bounds().1);
                let n =
                    diversi(&a, &f).iter().filter(|p| (p.0 - x).abs() < 14 && p.1 < y0 - 1 && p.1 > y0 - 12).count();
                // un petalo o una moneta che passa è ammesso, la corona no
                if n > 6 {
                    guai.push(format!("{skin} s={s} yaw={yaw}: {n} pixel nel posto del nome"));
                }
            }
        }
    }
    assert!(guai.is_empty(), "{} guai\n{}", guai.len(), guai.join("\n"));
}

/// Con molti effetti insieme, da vicino e da lontano, nessuno sparisce: togliendone uno il quadro
/// cambia.
#[test]
fn insieme_non_ne_sparisce_nessuno() {
    let mut ca = Cache::exact();
    let mut guai = vec![];
    let corsa = fx::RITMO | fx::TYRES | fx::FOCUS | fx::DRAFT | fx::PLAN | fx::GOLD;
    for skin in SKINS {
        for (s, minimo) in [(1.0, 20), (0.5, 7), (0.25, 2)] {
            for tutti in [corsa, corsa | fx::SMOKE | fx::YELLOW] {
                for (n, b, ..) in EFFETTI.into_iter().filter(|e| e.1 & tutti != 0) {
                    let visti = [2.3, 2.75, 3.1].map(|t| {
                        let (a, _) = quadro(&mut ca, skin, (tutti, false, false), s, t, 0.0);
                        let (f, _) = quadro(&mut ca, skin, (tutti & !b, false, false), s, t, 0.0);
                        diversi(&a, &f).len()
                    });
                    let m = visti.into_iter().max().unwrap();
                    if m < minimo {
                        guai.push(format!("{skin} {n} s={s} insieme a {}: {m} pixel", tutti.count_ones() - 1));
                    }
                }
            }
        }
    }
    assert!(guai.is_empty(), "{} guai\n{}", guai.len(), guai.join("\n"));
}

/// Quanta parte del mezzo coprono gli effetti, in per cento (il mezzo si riconosce dai pixel che
/// cambiano quando c'è).
fn coperto(ca: &mut Cache, skin: &'static str, b: u32, s: f64, t: f64, yaw: f64) -> f64 {
    let (a, d) = quadro(ca, skin, (0, false, false), s, t, yaw);
    let (f, _) = quadro(ca, skin, (b, false, false), s, t, yaw);
    let d = &d[0];
    let (mut tot, mut via) = (0, 0);
    for y in 0..d.spr.h {
        for x in 0..d.spr.w {
            let (sx, sy) = (d.sx + x as i64, d.sy + y as i64);
            if d.spr.px[y * d.spr.w + x] != 0 && sx >= 0 && sy >= 0 && sx < W as i64 && sy < H as i64 {
                let i = sy as usize * W + sx as usize;
                tot += 1;
                via += (a.px[i] != f.px[i]) as usize;
            }
        }
    }
    via as f64 * 100.0 / tot.max(1) as f64
}

/// Con ritmo al massimo, concentrazione e oro insieme il mezzo resta riconoscibile.
#[test]
fn insieme_il_mezzo_si_riconosce() {
    let mut ca = Cache::exact();
    let mut guai = vec![];
    for skin in SKINS {
        for s in [1.0, 0.5, 0.25] {
            for yaw in [0.0, -1.0, 2.2] {
                let v = [2.3, 2.6, 2.9, 3.2];
                let v = v.map(|t| coperto(&mut ca, skin, fx::RITMO | fx::FOCUS | fx::GOLD, s, t, yaw));
                let m = v.iter().sum::<f64>() / 4.0;
                // da lontanissimo un pixel di corona pesa molto
                if m > if s < 0.3 { 32.0 } else { 22.0 } {
                    guai.push(format!("{skin} s={s} yaw={yaw}: coperto al {m:.0}%"));
                }
            }
        }
    }
    assert!(guai.is_empty(), "{} guai\n{}", guai.len(), guai.join("\n"));
}

/// Il fuoco del ritmo sta addosso: sopra le ginocchia ogni macchia tocca il mezzo, in ogni posa e da
/// ogni lato. A terra ci sono i passi e la colata.
#[test]
fn il_fuoco_non_si_stacca() {
    let mut ca = Cache::exact();
    let mut guai = vec![];
    for skin in SKINS {
        for yaw in [0.0, -1.0, 1.9, 3.1] {
            for q in 0..8 {
                let t = 2.0 + q as f64 * 0.17;
                let (a, d) = quadro(&mut ca, skin, (0, false, false), 1.0, t, yaw);
                let (f, _) = quadro(&mut ca, skin, (fx::RITMO, false, false), 1.0, t, yaw);
                let (x0, y0, x1, y1) = d[0].bounds();
                let corpo = |x: i64, y: i64| {
                    let (u, v) = (x - d[0].sx, y - d[0].sy);
                    let p = &d[0].spr;
                    u >= 0 && v >= 0 && u < p.w as i64 && v < p.h as i64 && p.px[v as usize * p.w + u as usize] != 0
                };
                let mut px: std::collections::HashSet<_> = diversi(&a, &f).into_iter().collect();
                while let Some(&p) = px.iter().next() {
                    px.remove(&p);
                    let (mut pila, mut n, mut tocca, mut su) = (vec![p], 0, false, false);
                    while let Some((x, y)) = pila.pop() {
                        n += 1;
                        su |= y < y1 - (y1 - y0) / 3;
                        for b in -2..=2 {
                            for a in -2..=2 {
                                tocca |= corpo(x + a, y + b);
                                if px.remove(&(x + a, y + b)) {
                                    pila.push((x + a, y + b));
                                }
                            }
                        }
                    }
                    // le braci sono scintille di pochi pixel (qualcuna vicina all'altra)
                    if su && !tocca && n > 16 {
                        guai.push(format!("{skin} yaw={yaw} t={t:.2}: {n} pixel staccati da {:?}", (x0, y0, x1, y1)));
                    }
                }
            }
        }
    }
    assert!(guai.is_empty(), "{} guai\n{}", guai.len(), guai.join("\n"));
}

/// In curva il mezzo si vede di muso, di coda e dall'altro fianco: l'effetto c'è e sta al suo posto.
#[test]
fn anche_coi_mezzi_girati() {
    let mut ca = Cache::exact();
    let mut guai = vec![];
    for skin in SKINS {
        for yaw in [-1.2, -0.6, 0.7, 1.6, 3.1] {
            for (n, b, zap, chute) in EFFETTI {
                let mut visti = 0;
                for t in [2.3, 2.75, 3.1] {
                    let (a, d) = quadro(&mut ca, skin, (0, false, false), 1.0, t, yaw);
                    let (f, _) = quadro(&mut ca, skin, (b, zap, chute), 1.0, t, yaw);
                    let px = diversi(&a, &f);
                    visti = visti.max(px.len());
                    let (x0, y0, x1, y1) = d[0].bounds();
                    if px.iter().any(|p| p.0 < x0 - 130 || p.0 > x1 + 130 || p.1 < y0 - 90 || p.1 > y1 + 90) {
                        guai.push(format!("{skin} {n} yaw={yaw} t={t}: troppo largo"));
                    }
                }
                if visti < 40 {
                    guai.push(format!("{skin} {n} yaw={yaw}: solo {visti} pixel"));
                }
            }
        }
    }
    assert!(guai.is_empty(), "{} guai\n{}", guai.len(), guai.join("\n"));
}

#[test]
fn stesso_istante_stesso_quadro() {
    let tutti = EFFETTI.iter().fold(0, |a, e| a | e.1);
    for skin in ["kart", "cavallo", "lumaca", "ufo"] {
        let (a, _) = quadro(&mut Cache::exact(), skin, (tutti, true, true), 1.0, 4.2, 0.0);
        // dopo aver disegnato altro: nessuno stato
        let mut ca = Cache::exact();
        quadro(&mut ca, skin, (tutti, true, true), 0.5, 9.0, 0.0);
        let (b, _) = quadro(&mut ca, skin, (tutti, true, true), 1.0, 4.2, 0.0);
        assert!(a.px == b.px, "{skin}");
    }
}

/// Più di tre lampeggi in questa serie di luminanze?
fn lampeggia(s: &[f64]) -> bool {
    let (mut giri, mut verso, mut est) = (0, 0.0, s[0]);
    for &l in s {
        let d = l - est;
        if d.abs() >= 0.1 && l.min(est) < 0.8 && verso != d.signum() {
            (giri, verso, est) = (giri + 1, d.signum(), l);
        } else if d * verso > 0.0 {
            est = l;
        }
    }
    giri > 6
}

/// Niente lampeggi pericolosi (WCAG 2.3.1): si guarda la luminanza media a tessere di 12 pixel, 30
/// quadri al secondo; un lampeggio è un su e giù di almeno il 10% col lato scuro sotto 0,8. Le
/// tessere con più di tre lampeggi in un secondo devono essere meno di un quarto del campo
/// visivo centrale (341×256 punti: con 2,5 punti a pixel del gioco, 24 tessere).
#[test]
fn niente_lampeggi() {
    let lum = |p: u32| {
        let c = |v: u32| {
            let v = (v & 255) as f64 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * c(p) + 0.7152 * c(p >> 8) + 0.0722 * c(p >> 16)
    };
    // il metro funziona: cinque al secondo sì, due no
    let onda =
        |hz: f64| (0..31).map(|q| 0.4 + 0.2 * (q as f64 / 30.0 * hz * std::f64::consts::TAU).sin()).collect::<Vec<_>>();
    assert!(lampeggia(&onda(5.0)) && !lampeggia(&onda(2.0)));
    let mut ca = Cache::exact();
    let (nx, ny) = (W / 12, H / 12);
    for skin in ["kart", "carletto", "papera", "ufo"] {
        let insieme = ("insieme", fx::RITMO | fx::FOCUS | fx::GOLD, false, false);
        for (n, b, zap, chute) in EFFETTI.into_iter().chain([insieme]) {
            let mut serie = vec![vec![]; nx * ny];
            for q in 0..31 {
                let (f, _) = quadro(&mut ca, skin, (b, zap, chute), 1.0, 2.0 + q as f64 / 30.0, 0.0);
                for (i, s) in serie.iter_mut().enumerate() {
                    let (tx, ty) = (i % nx * 12, i / nx * 12);
                    let m: f64 = (0..144).map(|k| lum(f.px[(ty + k / 12) * W + tx + k % 12])).sum();
                    s.push(m / 144.0);
                }
            }
            let brutte = serie.iter().filter(|s| lampeggia(s)).count();
            assert!(brutte < 24, "{skin} {n}: {brutte} tessere lampeggiano");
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
            let car = FxCar {
                skin,
                x: p.x,
                y: p.y,
                h: p.h,
                fx: 2047,
                zap: true,
                chute: true,
                level: 1.0,
                plan: 1.0,
                ..Default::default()
            };
            fx::items(&cam, std::slice::from_ref(&car), 1.0, &mut out);
            if ww > 0 {
                draw_all(&mut Frame::new(ww, hh), w, &cam, &mut Cache::exact(), &mut out, 1.0);
            }
        }
    }
}
