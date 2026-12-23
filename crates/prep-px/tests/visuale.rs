//! La vista della gara com'è montata nell'app: i mezzi non si attraversano, la cinepresa è costante,
//! i cartellini si leggono, le misure tornano. Fra parentesi quanto misurava il motore di prima.
mod regia;

use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, prop_items, skin_item, Cache, Item, SkinOpt};
use prep_px::fx;
use prep_px::models::{cadence, ingombro, SKINS};
use prep_px::scene::{Camera, World, AZ0, EL0};
use prep_px::schiera::{andatura, PIAZZOLA};
use prep_px::sol::Sky;
use prep_px::track::{Env, Kind};
use regia::*;

const TEL: Schermo = Schermo { w: 396.0, h: 330.0, sf: 2.625, piede: 0.0 };

fn branco(n: usize, ds: f64, molt: impl Fn(usize) -> f64) -> Vec<Uno> {
    const NOMI: [&str; 6] = ["Bea", "Marta", "Nicolò", "Alessandro", "Ivo", "Francesca"];
    (0..n)
        .map(|i| {
            let corsia = if i == 0 { 0.0 } else { [-1.0, 1.0][(i - 1) % 2] };
            let u = Uno::new(NOMI[i % 6], SKINS[(i * 7 + 5) % SKINS.len()], 3.2 - i as f64 * ds, molt(i), corsia);
            Uno { io: i == 0, ..u }
        })
        .collect()
}

/// `secondi` di gara a 30 quadri al secondo, coi dati una volta al secondo.
fn corri(
    env: Env,
    chi: &[Uno],
    segue: impl Fn(f64) -> Option<usize>,
    sc: &Schermo,
    secondi: f64,
    mut f: impl FnMut(f64, &Fatto),
) {
    let mut r = Regia::new(env, Sky::Day);
    for j in 0..(secondi * 30.0) as usize {
        let t = j as f64 / 30.0;
        f(t, &r.quadro(chi, segue(t), sc, t, (t - 0.05).floor()));
    }
}

fn gradi(d: f64) -> f64 {
    d.sin().atan2(d.cos()).to_degrees().abs()
}

/// In otto che si passano tutti insieme nessuno entra in un altro (41 unità) e nessuno torna
/// indietro sulla strada (18 unità a quadro).
#[test]
fn nei_sorpassi_nessuno_si_attraversa() {
    for env in Env::ALL {
        let (mut peggio, mut dentro, mut coppie) = (0.0f64, 0, 0);
        let mut prima: Vec<Option<Pianta>> = vec![None; 8];
        corri(
            env,
            &branco(8, 0.004, |i| 1.0 + i as f64 * 0.12),
            |_| None,
            &TEL,
            14.0,
            |t, f| {
                for (k, a) in f.visti.iter().enumerate() {
                    for b in &f.visti[k + 1..] {
                        let e = entra(&a.3, &b.3).0;
                        (peggio, coppie) = (peggio.max(e), coppie + 1);
                        dentro += (e > 1.0) as usize;
                    }
                    if let Some(p) = prima[a.0].replace(a.3) {
                        let avanti = (a.3.x - p.x) * a.3.h.cos() + (a.3.y - p.y) * a.3.h.sin();
                        assert!(avanti > -0.1, "{} a {t:.2}: indietro di {avanti:.1}", env.name());
                    }
                }
            },
        );
        assert!(peggio < 8.0 && dentro * 100 < coppie, "{}: {peggio:.1} unità, {dentro}/{coppie}", env.name());
    }
}

/// Quattro ai box insieme: ognuno la sua piazzola (prima tutti nello stesso punto).
#[test]
fn ai_box_ognuno_ha_la_sua_piazzola() {
    let mut chi = branco(5, 0.0, |_| 1.0);
    for (i, u) in chi.iter_mut().enumerate().skip(1) {
        (u.box_, u.corsia, u.lato) = (Some((2.0 + i as f64 * 0.3, 60.0)), 0.0, 1.0);
    }
    chi[0].molt = 0.02;
    for env in Env::ALL {
        corri(
            env,
            &chi,
            |_| None,
            &TEL,
            9.0,
            |t, f| {
                let v: Vec<_> = f.visti.iter().filter(|v| v.0 > 0).collect();
                for (k, a) in v.iter().enumerate().filter(|_| t > 6.0) {
                    for b in &v[k + 1..] {
                        let d = (a.3.x - b.3.x).hypot(a.3.y - b.3.y);
                        assert!(d > PIAZZOLA - 3.0, "{}: {d:.0} unità", env.name());
                    }
                }
            },
        );
    }
}

/// Il mezzo seguito sta fermo al suo posto e la cinepresa lo guarda sempre dalla stessa parte (20 gradi
/// di scarto a ×5), anche appena si cambia mezzo (82 gradi).
#[test]
fn la_ripresa_e_costante() {
    for env in Env::ALL {
        for (molt, secondi) in [(1.0, 5.0), (5.0, 9.0)] {
            let mut campo = [f64::MAX, f64::MIN];
            corri(
                env,
                &branco(1, 0.0, |_| molt),
                |_| None,
                &TEL,
                secondi,
                |t, f| {
                    let v = &f.visti[0];
                    campo = [campo[0].min(v.1.x), campo[1].max(v.1.x)];
                    let g = gradi(v.3.h - f.ch);
                    assert!(g < 11.0, "{} x{molt} a {t:.2}: {g:.1} gradi", env.name());
                },
            );
            assert!(campo[1] - campo[0] < 1.0, "{}: {campo:?}", env.name());
        }
        let segue = |t: f64| [None, Some(2), Some(3)][(t / 2.0) as usize % 3];
        corri(env, &branco(4, 0.06, |_| 1.0), segue, &TEL, 6.0, |t, f| {
            let v = f.visti.iter().find(|v| v.0 == segue(t).unwrap_or(0)).expect("il seguito si vede");
            let g = gradi(v.3.h - f.ch);
            assert!(g < 11.0, "{} a {t:.2}: {g:.1} gradi dopo il cambio", env.name());
        });
    }
}

/// I cartellini non si toccano, stanno nel quadro e fuori dai pannelli (fino al 77% coperti, 76%
/// tagliati), e da soli in pista non ballano (6 punti).
#[test]
fn i_cartellini_si_leggono() {
    let schermi = [
        TEL,
        Schermo { w: 304.0, h: 242.0, sf: 2.0, piede: 0.0 },
        Schermo { w: 1084.0, h: 330.0, sf: 1.0, piede: 0.0 },
        Schermo { w: 784.0, h: 76.0, sf: 1.0, piede: 0.0 },
        Schermo { w: 412.0, h: 892.0, sf: 2.625, piede: 230.0 },
    ];
    for (k, sc) in schermi.iter().enumerate() {
        for n in [1, 8, 20] {
            let chi = branco(n, 0.002, |i| 1.0 + i as f64 * 0.03);
            let segue = (n == 8).then_some(1);
            let mut messi = 0;
            let mut prima = None;
            corri(
                Env::ALL[k],
                &chi,
                |_| segue,
                sc,
                5.0,
                |t, f| {
                    let ca: Vec<Riq> = f.nomi.iter().map(|p| cartellino(p, chi[p.i].nome, chi[p.i].io)).collect();
                    messi += ca.len();
                    for (i, a) in ca.iter().enumerate() {
                        assert!(a[0] >= 0.0 && (a[0] + a[2] <= sc.w || sc.w < a[2]), "schermo {k}: {a:?}");
                        assert!(a[1] >= 0.0 && a[1] + a[3] <= sc.h - sc.piede + 0.1, "schermo {k}: {a:?}");
                        assert!(
                            ca[i + 1..].iter().chain(&pannelli(sc, segue.is_some())).all(|b| comune(a, b) < 1.0),
                            "{k}: {a:?}"
                        );
                    }
                    if let (1, Some(a)) = (n, ca.first()) {
                        let y: f64 = *prima.get_or_insert(a[1]);
                        assert!(t < 1.0 || (y - a[1]).abs() < 2.0, "schermo {k} a {t:.2}: balla da {y} a {}", a[1]);
                        prima = Some(a[1]);
                    }
                },
            );
            assert!(messi > 100 || k == 3, "schermo {k} in {n}: nessun cartellino");
        }
    }
}

/// Avvicinandosi un mezzo cresce a gradini piccoli (25%).
#[test]
fn chi_si_avvicina_cresce_piano() {
    let mut prima = std::collections::HashMap::new();
    corri(
        Env::Autostrada,
        &branco(4, 0.012, |i| 1.0 + i as f64 * 0.1),
        |_| None,
        &TEL,
        14.0,
        |_, f| {
            for (i, d, ..) in &f.visti {
                if let Some(s) = prima.insert(*i, d.s) {
                    let g = (d.s / s).max(s / d.s);
                    assert!(g < 1.14 || d.s < 0.3, "da {s} a {}", d.s);
                }
            }
        },
    );
}

/// Una posizione che non è un numero toglie quel mezzo e basta: gli altri restano dove sarebbero.
#[test]
fn una_posizione_rotta_toglie_solo_quel_mezzo() {
    let sani = branco(5, 0.004, |_| 1.0);
    for v in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut rotti = sani.clone();
        rotti.push(Uno::new("Rotto", "taxi", v, 1.0, 1.0));
        let (mut a, mut b) = (vec![], vec![]);
        corri(
            Env::Mare,
            &sani,
            |_| None,
            &TEL,
            2.0,
            |_, f| a.push(f.visti.iter().map(|v| (v.0, v.1.x, v.1.y)).collect::<Vec<_>>()),
        );
        corri(
            Env::Mare,
            &rotti,
            |_| None,
            &TEL,
            2.0,
            |_, f| b.push(f.visti.iter().map(|v| (v.0, v.1.x, v.1.y)).collect::<Vec<_>>()),
        );
        assert_eq!(a, b);
        // rotta la propria, o rotta a metà gara: la scena resta
        rotti[0].f0 = v;
        corri(
            Env::Mare,
            &rotti,
            |t| (t > 1.0).then_some(5),
            &TEL,
            2.0,
            |_, f| {
                assert!(f.cam.cam.iter().chain(&f.cam.f3).all(|x| x.is_finite()));
            },
        );
    }
}

/// Le gambe vanno con la strada: ferme da fermi, a un giro al minuto mai più lente del ritmo di
/// sempre, e mai così svelte da sfarfallare.
#[test]
fn il_passo_segue_la_strada() {
    for id in SKINS {
        let c = cadence(id);
        for env in Env::ALL {
            let v = World::new(env, Sky::Day).t.l / 60.0;
            assert!(andatura(id, v) >= c * 0.93, "{id} {}: {:.1} invece di {c}", env.name(), andatura(id, v));
        }
        let mut prima = 0.0;
        for v in 0..60 {
            let a = andatura(id, v as f64 * 20.0);
            assert!(a >= prima - 1e-9 && a <= c * 1.61, "{id} a {v}: {a}");
            prima = a;
        }
    }
    assert_eq!(andatura("mucca", 0.0), 0.0);
    assert_eq!(andatura("mono", -5.0), 0.0);
}

/// L'ombra è larga quanto il mezzo (prima da 0,5 a 1,6 volte).
#[test]
fn l_ombra_e_quella_del_mezzo() {
    let wd = World::new(Env::Natura, Sky::Day);
    let (w, h) = (300usize, 200usize);
    let cam = Camera::new(0.0, 0.0, 14.0, 0.0, 306.0, 300.0, w, h, AZ0, EL0, 34.0, None);
    for skin in SKINS {
        let mut fr = Frame::new(w, h);
        fr.px.fill(0xffff_ffff);
        let mut it: Vec<Item> =
            skin_item(&cam, 0.0, 0.0, 0.0, 0.0, SkinOpt { skin, a: 0.0, s: Some(1.0), ..Default::default() })
                .into_iter()
                .collect();
        // solo l'ombra: alzato di tanto, il mezzo esce dal quadro
        it.clear();
        it.extend(skin_item(
            &cam,
            0.0,
            0.0,
            0.0,
            0.0,
            SkinOpt { skin, s: Some(1.0), at: Some((-900.0, -900.0)), ..Default::default() },
        ));
        draw_all(&mut fr, &wd, &cam, &mut Cache::exact(), &mut it, 0.0);
        let col: Vec<usize> = (0..w).filter(|x| (0..h).any(|y| fr.px[y * w + x] != 0xffff_ffff)).collect();
        let largo = (col[col.len() - 1] - col[0]) as f64;
        let (l, b) = ingombro(skin);
        let k = largo / (l * AZ0.sin()).hypot(b * AZ0.cos());
        // (quella del disco volante esce da sotto il raggio)
        let k = if skin == "ufo" { k / 1.3 } else { k };
        assert!((0.85..1.2).contains(&k), "{skin}: {k:.2}");
    }
}

/// Il palo del portale dalla parte di chi guarda sta davanti a chi ci passa sotto.
#[test]
fn il_palo_vicino_del_portale_sta_davanti() {
    let mut visti = 0;
    for env in Env::ALL {
        let w = World::new(env, Sky::Day);
        for o in w.props.iter().filter(|o| matches!(o.k, Kind::Gantry { .. })) {
            let a = w.t.at(o.s);
            let cam = Camera::new(a.x, a.y, 14.0, a.h, 306.0, 300.0, 300, 200, AZ0, EL0, 34.0, None);
            let p = w.t.pt(o.s, -w.t.hw - 8.0);
            let Some(p) = cam.proj(p.x, p.y, 0.0) else { continue };
            let quadro = |auto: bool| {
                let mut fr = Frame::new(300, 200);
                let mut it = vec![];
                prop_items(&w, &cam, &mut it, 0.0);
                if auto {
                    for ds in [-40.0, 0.0, 40.0] {
                        let b = w.t.pt(o.s + ds, -w.t.hw * 0.5);
                        it.extend(skin_item(
                            &cam,
                            b.x,
                            b.y,
                            0.0,
                            b.h,
                            SkinOpt { skin: "furgone", ..Default::default() },
                        ));
                    }
                }
                draw_all(&mut fr, &w, &cam, &mut Cache::exact(), &mut it, 0.0);
                fr
            };
            let (senza, con) = (quadro(false), quadro(true));
            let x = p.x.round() as i64;
            if !(1..299).contains(&x) || !(60.0..199.0).contains(&p.y) {
                continue;
            }
            for y in p.y as usize - 40..p.y as usize - 4 {
                let i = y * 300 + x as usize;
                assert_eq!(senza.px[i], con.px[i], "{} {}", env.name(), o.s);
            }
            visti += 1;
        }
    }
    assert!(visti > 0);
}

/// Da lontano il lampione resta un pezzo solo (palo, braccio e lampada si staccavano).
#[test]
fn il_lampione_non_resta_per_aria() {
    let w = World::new(Env::Circuito, Sky::Day);
    let lampioni = w.props.iter().enumerate().filter(|(_, o)| matches!(o.k, Kind::Solid { id: "lampione", .. }));
    for (i, o) in lampioni.step_by(5).take(12) {
        for dist in [330.0, 500.0, 700.0, 1000.0, 1500.0] {
            let cam = Camera::new(o.x, o.y, 28.0, 0.7, dist, 300.0, 120, 120, AZ0, EL0, 0.0, None);
            let mut fr = Frame::new(120, 120);
            fr.px.fill(0xffff_ffff);
            let p = cam.proj(o.x, o.y, 0.0).unwrap();
            draw_all(&mut fr, &w, &cam, &mut Cache::exact(), &mut [Item::prop(i as u32, p)], 0.0);
            let mut resta: Vec<usize> = (0..120 * 120).filter(|&i| fr.px[i] != 0xffff_ffff).collect();
            let mut pila = vec![resta.pop().unwrap()];
            while let Some(a) = pila.pop() {
                resta.retain(|&b| {
                    let vicino = (a % 120).abs_diff(b % 120) <= 1 && (a / 120).abs_diff(b / 120) <= 1;
                    if vicino {
                        pila.push(b);
                    }
                    !vicino
                });
            }
            assert!(resta.is_empty(), "lampione {i} a scala {:.2}: {} pixel staccati", p.s, resta.len());
        }
    }
}

/// Con le animazioni ridotte ogni quadro è già a posto: niente scivolate, niente mezzi addosso.
#[test]
fn con_le_animazioni_ridotte_e_tutto_al_suo_posto() {
    let mut chi = branco(8, 0.001, |_| 1.0);
    chi[3].box_ = Some((0.0, 90.0));
    for env in Env::ALL {
        let mut r = Regia::new(env, Sky::Night);
        r.fermo = true;
        for t in [5.0, 40.0] {
            // (lo stesso istante due volte: lo stesso quadro)
            let v = [r.quadro(&chi, None, &TEL, t, t), r.quadro(&chi, None, &TEL, t, t)].map(|f| {
                for (k, a) in f.visti.iter().enumerate() {
                    for b in &f.visti[k + 1..] {
                        assert!(entra(&a.3, &b.3).0 < 6.0, "{} a {t}", env.name());
                    }
                }
                f.visti.iter().map(|v| (v.0, v.1.x, v.1.y)).collect::<Vec<_>>()
            });
            assert_eq!(v[0], v[1], "{} a {t}", env.name());
        }
    }
}

/// Chi si segue ha sempre la sua foto, sopra il mezzo e fuori dalla targhetta (spariva del tutto).
#[test]
fn chi_si_segue_ha_il_suo_cartellino() {
    for env in Env::ALL {
        let chi = branco(4, 0.06, |_| 1.0);
        let mut r = Regia::new(env, Sky::Day);
        for j in 0..150 {
            let t = j as f64 / 30.0;
            let segue = (t >= 1.0).then_some(if t < 3.0 { 2 } else { 3 });
            let f = r.quadro(&chi, segue, &TEL, t, t);
            let seg = segue.unwrap_or(0);
            let p = f.nomi.iter().find(|p| p.i == seg);
            let p = p.unwrap_or_else(|| panic!("{} a {t:.1}: chi si segue è senza cartellino", env.name()));
            let c = cartellino(p, chi[seg].nome, chi[seg].io);
            let cima = f.visti.iter().find(|v| v.0 == seg).unwrap().1.bounds().1 as f64 * f.k / TEL.sf;
            assert!(
                c[1] + c[3] < cima + 9.0,
                "{} a {t:.1}: foto fino a {:.0}, mezzo da {cima:.0}",
                env.name(),
                c[1] + c[3]
            );
        }
    }
}

/// Le scaglie della concentrazione arrivano da tutte le parti ma non da sotto terra, e con tanti
/// effetti la scia di chi vola lascia vedere il fuoco.
#[test]
fn gli_effetti_restano_attorno_al_mezzo() {
    let wd = World::new(Env::Natura, Sky::Day);
    let (w, h) = (300usize, 200usize);
    let cam = Camera::new(0.0, 0.0, 14.0, 0.0, 306.0, 300.0, w, h, AZ0, EL0, 34.0, None);
    let suolo = cam.proj(0.0, 0.0, 0.0).unwrap().y;
    let disegna = |skin: &'static str, fx: u32, t: f64| {
        let mut fr = Frame::new(w, h);
        fr.px.fill(0xffff_ffff);
        let car = fx::FxCar { skin, s: Some(1.0), fx, level: 1.0, plan: 0.5, ..Default::default() };
        let mut it = vec![];
        fx::items(&cam, &[car], t, &mut it);
        draw_all(&mut fr, &wd, &cam, &mut Cache::exact(), &mut it, t);
        fr
    };
    for skin in SKINS.into_iter().filter(|k| fx::famiglia(k) == fx::Famiglia::Vola) {
        for j in 0..24 {
            let fr = disegna(skin, fx::FOCUS, j as f64 * 0.11);
            let giu = (0..w * h).rfind(|i| fr.px[*i] != 0xffff_ffff).unwrap() / w;
            assert!((giu as f64) < suolo + 7.0, "{skin}: scaglie {:.0} px sotto terra", giu as f64 - suolo);
        }
    }
    let largo = |fx: u32| disegna("ufo", fx, 1.0).px.iter().filter(|p| **p != 0xffff_ffff).count();
    // la scia da sola è piena; quinta in graduatoria si assottiglia
    let sola = largo(fx::DRAFT);
    let tanti = fx::RITMO | fx::FOCUS | fx::GOLD | fx::PLAN;
    let con = largo(tanti | fx::DRAFT).saturating_sub(largo(tanti));
    assert!(con * 2 < sola, "scia: {sola} px da sola, {con} in più con gli altri");
}
