//! Il revisore della vista a pixel: percorre casi normali e casi limite e misura con numeri quello
//! che si vede (quote, ombre, salti, compenetrazioni, scale, ordine, cartellini, passo).
//! `cargo run --release -p prep-px --example controlla -- modelli|gara|effetti|limiti|seq …`
#[path = "../tests/regia/mod.rs"]
mod regia;

use prep_px::canvas::Frame;
use prep_px::draw::SkinOpt;
use prep_px::draw::{draw_all, skin_item, Cache};
use prep_px::fx;
use prep_px::models::abiti::Abiti;
use prep_px::models::{agganci::agganci, cadence, ingombro, model, SKINS};
use prep_px::scene::{Camera, World, AZ0, EL0};
use prep_px::sol::{render, Sky};
use prep_px::track::Env;
use regia::*;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("modelli") => modelli(),
        Some("gara") => gara(a.get(2).cloned()),
        Some("effetti") => effetti(),
        Some("limiti") => limiti(),
        Some("seq") => seq(&a[2..]),
        Some("pose") => pose(),
        Some("isole") => isole(),
        Some("mezzi") => mezzi(&a[2..]),
        _ => eprintln!("modelli | gara [caso] | effetti | limiti | seq caso ambiente cartella da quadri passo"),
    }
}

/// Riga più bassa e più alta di pixel pieni di uno sprite visto di lato, in unità dal suolo.
fn quote(id: &str, f: u32, v: u64) -> (f64, f64) {
    let s = 4.0;
    let sp = render(&model(id).unwrap()(0x888888, f, v), -std::f64::consts::FRAC_PI_2, 0.0, s, Sky::Day);
    let righe: Vec<usize> = (0..sp.h).filter(|y| (0..sp.w).any(|x| sp.at(x, *y).is_some())).collect();
    let q = |y: usize| (sp.oy as f64 - y as f64) / s;
    // (il contorno aggiunge un pixel sopra e uno sotto)
    (q(*righe.last().unwrap()), q(righe[0] + 1))
}

/// Velocità a terra dei piedi appoggiati (unità al secondo), dal modello.
fn piedi(id: &str) -> Option<f64> {
    let a = agganci(id);
    if a.ruote || a.volo > 0.0 {
        return None;
    }
    let (mut d, mut n) = (0.0, 0);
    for f in 0..8 {
        let (p, q) = (&a.pose[f], &a.pose[(f + 1) % 8]);
        for (x, y) in p.terra.iter().zip(&q.terra) {
            if x.tocca && y.tocca && y.p[0] < x.p[0] - 0.05 {
                d += x.p[0] - y.p[0];
                n += 1;
            }
        }
    }
    (n > 0).then(|| d / n as f64 * cadence(id))
}

fn modelli() {
    println!("mezzo        z min..max    cima balla | ombra L A (mezza) pianta L A  rapporto | cartellino balla px | piedi u/s  terra ×1  ×5");
    let wd = World::new(Env::Natura, Sky::Day);
    let vel = wd.t.l / 60.0;
    for id in SKINS {
        let q: Vec<(f64, f64)> = (0..8).map(|f| quote(id, f, 0)).collect();
        let m = |g: fn(&(f64, f64)) -> f64| {
            (q.iter().map(g).fold(f64::MAX, f64::min), q.iter().map(g).fold(f64::MIN, f64::max))
        };
        let ((z0, z1), (c0, c1)) = (m(|x| x.0), m(|x| x.1));
        let (l, b) = ingombro(id);
        let (sa, ca) = AZ0.sin_cos();
        // mezza larghezza e mezza altezza della pianta sullo schermo a scala 1
        let (pl, pa) = ((l / 2.0 * sa).hypot(b / 2.0 * ca), (l / 2.0 * ca).hypot(b / 2.0 * sa) * EL0.sin());
        let (ol, oa) = ombra(id);
        // il cartellino segue la riga più alta dello sprite
        let (mut y0, mut y1) = (i64::MAX, i64::MIN);
        for f in 0..8 {
            let sp = render(&model(id).unwrap()(0x888888, f, 0), AZ0, 0.21, 1.0, Sky::Day);
            let y = (0..sp.h).find(|y| (0..sp.w).any(|x| sp.at(x, *y).is_some())).unwrap() as i64 - sp.oy as i64;
            (y0, y1) = (y0.min(y), y1.max(y));
        }
        println!(
            "{id:<11} {z0:6.2} {z1:5.2} {:7.2} | {ol:4.1} {oa:4.1}  {pl:5.1} {pa:4.1}  {:4.2} {:4.2} | {} | {}",
            c1 - c0,
            ol / pl,
            oa / pa,
            y1 - y0,
            piedi(id).map_or("-".into(), |p| format!("{p:5.0}  ×{:.1} ×{:.1}", vel / p, vel * 5.0 / p))
        );
    }
}

/// Mezza larghezza e mezza altezza dell'ombra disegnata sotto un mezzo a scala 1.
fn ombra(id: &'static str) -> (f64, f64) {
    let wd = World::new(Env::Natura, Sky::Day);
    let (w, h) = (300usize, 200usize);
    let cam = Camera::new(0.0, 0.0, 14.0, 0.0, 306.0, 300.0, w, h, AZ0, EL0, 34.0, None);
    // l'ombra da sola: il mezzo quasi trasparente non lascia segni
    let mut fr = Frame::new(w, h);
    fr.px.fill(0xffff_ffff);
    let o = SkinOpt { skin: id, s: Some(1.0), fr: Some(0), ..Default::default() };
    let mut it: Vec<_> = skin_item(&cam, 0.0, 0.0, 0.0, 0.0, o).into_iter().collect();
    let d = draw_all(&mut fr, &wd, &cam, &mut Cache::exact(), &mut it, 0.0);
    let d = &d[0];
    // le colonne e le righe scurite fuori dallo sprite, più quelle coperte in mezzo
    let (mut x0, mut x1, mut y0, mut y1) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN);
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let (u, v) = (x - d.sx, y - d.sy);
            let sopra = u >= 0
                && v >= 0
                && (u as usize) < d.spr.w
                && (v as usize) < d.spr.h
                && d.spr.px[v as usize * d.spr.w + u as usize] != 0;
            if !sopra && fr.px[y as usize * w + x as usize] != 0xffff_ffff {
                (x0, x1, y0, y1) = (x0.min(x), x1.max(x), y0.min(y), y1.max(y));
            }
        }
    }
    if x0 > x1 {
        return (0.0, 0.0);
    }
    ((d.x - x0 as f64).max(x1 as f64 - d.x).max(0.0), (d.y - y0 as f64).max(y1 as f64 - d.y).max(0.0))
}

const TEL: Schermo = Schermo { w: 396.0, h: 330.0, sf: 2.625, piede: 0.0 };
const SCHERMI: [(&str, Schermo); 9] = [
    ("320x568", Schermo { w: 304.0, h: 242.0, sf: 2.0, piede: 0.0 }),
    ("360x640", Schermo { w: 344.0, h: 287.0, sf: 3.0, piede: 0.0 }),
    ("412x892", TEL),
    ("700", Schermo { w: 684.0, h: 330.0, sf: 1.0, piede: 0.0 }),
    ("1100", Schermo { w: 1084.0, h: 330.0, sf: 1.0, piede: 0.0 }),
    ("1600", Schermo { w: 1584.0, h: 330.0, sf: 1.0, piede: 0.0 }),
    ("bassa", Schermo { w: 784.0, h: 76.0, sf: 1.0, piede: 0.0 }),
    ("pieno412", Schermo { w: 412.0, h: 892.0, sf: 2.625, piede: 230.0 }),
    ("pieno1600", Schermo { w: 1600.0, h: 900.0, sf: 1.0, piede: 230.0 }),
];

const TUTTI: u32 = fx::RITMO | fx::TYRES | fx::FOCUS | fx::DRAFT | fx::PLAN | fx::GOLD;
const NOMI: [&str; 20] = [
    "Bea",
    "Marta",
    "Iacopo",
    "Nicolò",
    "Ada",
    "Leo",
    "Francesca",
    "Edoardo",
    "Alessandro",
    "Gaia",
    "Ugo",
    "Sofia",
    "Ivo",
    "Chiara",
    "Edoardo",
    "Lia",
    "Pietro",
    "Emma",
    "Dario",
    "Zoe",
];

/// Un caso: chi corre, chi si segue nel tempo, quanti secondi, come arrivano i dati, che schermo.
struct Caso {
    nome: String,
    chi: Vec<Uno>,
    segue: fn(f64) -> Option<usize>,
    secondi: f64,
    /// secondi fra un dato e l'altro e ritardo
    dati: (f64, f64),
    sc: Schermo,
    /// quadri al secondo
    fps: f64,
}

fn branco(n: usize, ds: f64, molt: impl Fn(usize) -> f64) -> Vec<Uno> {
    (0..n)
        .map(|i| {
            let mut u = Uno::new(
                NOMI[i % 20],
                SKINS[(i * 7 + 5) % SKINS.len()],
                3.2 - i as f64 * ds,
                molt(i),
                if i == 0 { 0.0 } else { [-1.0, 1.0][(i - 1) % 2] },
            );
            u.c = [0x2b8fd6, 0xe53935, 0x43a047, 0xfb8c00, 0x8e24aa, 0x00acc1][i % 6];
            u.io = i == 0;
            u
        })
        .collect()
}

fn casi() -> Vec<Caso> {
    let c = |nome: &str, chi: Vec<Uno>, secondi: f64| Caso {
        nome: nome.into(),
        chi,
        segue: |_| None,
        secondi,
        dati: (1.0, 0.05),
        sc: TEL,
        fps: 30.0,
    };
    let mut v = vec![
        c("solo x1", branco(1, 0.0, |_| 1.0), 60.0),
        c("solo x0,5", branco(1, 0.0, |_| 0.5), 60.0),
        c("solo x3,5", branco(1, 0.0, |_| 3.5), 20.0),
        c("solo x5", branco(1, 0.0, |_| 5.0), 20.0),
        c("due stesso metro", branco(2, 0.0, |_| 1.0), 12.0),
        c("otto stesso metro", branco(8, 0.0, |_| 1.0), 12.0),
        c("venti stesso metro", branco(20, 0.0, |_| 1.0), 12.0),
        c(
            "otto sul traguardo",
            branco(8, 0.001, |_| 1.0).into_iter().map(|u| Uno { f0: u.f0 - 0.2, ..u }).collect(),
            12.0,
        ),
        c("sorpassi", branco(8, 0.004, |i| 1.0 + i as f64 * 0.12), 30.0),
        c(
            "costumi alti",
            branco(8, 0.01, |i| 1.0 + i as f64 * 0.1)
                .into_iter()
                .map(|u| Uno { v: Abiti::leggi("mago,,palloncino").variante(), ..u })
                .collect(),
            12.0,
        ),
        c(
            "doppiata",
            branco(3, 1.0, |i| [1.5, 1.0, 1.0][i])
                .into_iter()
                .enumerate()
                .map(|(i, u)| Uno { f0: u.f0 + 0.05 * i as f64, ..u })
                .collect(),
            12.0,
        ),
        c("branco x5", branco(6, 0.01, |i| 5.0 - i as f64 * 0.1), 15.0),
    ];
    let mut e = branco(6, 0.006, |i| 1.0 + i as f64 * 0.05);
    e.iter_mut().for_each(|u| u.fx = TUTTI);
    v.push(c("tutti gli effetti", e, 15.0));
    let mut b = branco(4, 0.004, |_| 1.0);
    b[0].box_ = Some((3.0, 9.0));
    v.push(c("box: io", b, 14.0));
    let mut b = branco(5, 0.0, |_| 1.0);
    for (i, u) in b.iter_mut().enumerate().skip(1) {
        u.box_ = Some((2.0 + i as f64 * 0.3, 9.0 + i as f64 * 0.4));
        u.corsia = 0.0;
        // come li sistema `pit_places`: piazzole nello stesso punto su file diverse
        u.lato = [1.0, -1.0][(i - 1) % 2];
        u.fila = ((i - 1) / 2) as f64;
    }
    b[0].molt = 0.02;
    // dal telefono di chi l'ha segnalato: il disco volante primo in classifica, con tutto addosso
    let mut disco = branco(1, 0.0, |_| 4.5);
    disco[0].skin = "ufo";
    disco[0].fx = std::env::var("FX").ok().and_then(|v| v.parse().ok()).unwrap_or(TUTTI | fx::PB);
    disco[0].livello = 1.0;
    v.push(c("disco volante", disco, 14.0));
    let mut da = c("ai box, seguendo uno di loro", b.clone(), 14.0);
    da.chi[0].molt = 3.0;
    da.segue = |_| Some(1);
    v.push(da);
    v.push(c("box: quattro insieme", b, 14.0));
    let mut s = c("cambio di chi si segue", branco(4, 0.06, |_| 1.0), 12.0);
    s.segue = |t| {
        if t < 4.0 {
            None
        } else if t < 8.0 {
            Some(2)
        } else {
            Some(3)
        }
    };
    v.push(s);
    let mut s = c("dati in ritardo x5", branco(3, 0.004, |_| 5.0), 20.0);
    s.dati = (3.0, 0.6);
    v.push(s);
    let mut s = c("10 quadri al secondo", branco(4, 0.004, |i| 1.0 + i as f64 * 0.1), 12.0);
    s.fps = 10.0;
    v.push(s);
    for (n, sc) in SCHERMI {
        let mut s = c(&format!("schermo {n}"), branco(8, 0.002, |i| 1.0 + i as f64 * 0.03), 8.0);
        s.sc = sc;
        v.push(s);
    }
    v
}

#[derive(Default, Debug)]
struct Misure {
    quadri: usize,
    /// salto del mezzo seguito sullo schermo fra due quadri (punti dello schermo) e quanto gira
    salto: f64,
    campo: [f64; 4],
    /// cinepresa: giro massimo in un quadro (gradi) e salto di avanzamento oltre il previsto
    giro: f64,
    strappo: f64,
    /// salti di posizione degli altri mezzi oltre quanto si muovono di solito (punti)
    altri: f64,
    /// coppie·quadro compenetrate e peggiore (unità)
    dentro: usize,
    coppie: usize,
    peggio: f64,
    /// passo più lungo all'indietro sulla strada in un quadro (unità)
    indietro: f64,
    /// ordine sbagliato fra mezzi che si coprono
    ordine: usize,
    /// quadri·mezzo con cartellino sopra un altro cartellino, sopra un pannello, fuori in alto
    cart: usize,
    visti: usize,
    /// cartellini messi
    nomi: usize,
    pann: usize,
    fuori: usize,
    /// cartellini che compaiono, spariscono o cambiano forma
    sfarfalla: usize,
    /// tremolio del cartellino (punti fra un quadro e l'altro)
    trema: f64,
    /// scala disegnata / scala vera
    scala: (f64, f64),
    gradino: f64,
    /// mezzo seguito: angolo del modello rispetto alla cinepresa, scarto massimo da quello di regola
    angolo: f64,
    ms: Vec<f64>,
    nuovi: usize,
    tutti: usize,
}

fn corri(c: &Caso, env: Env) -> Misure {
    let mut r = Regia::new(env, Sky::Day);
    let mut m = Misure { scala: (9.0, 0.0), campo: [9e9, -9e9, 9e9, -9e9], ..Default::default() };
    let n = (c.secondi * c.fps) as usize;
    let mut prima: Option<Fatto> = None;
    let mut moto: Vec<Option<(f64, f64)>> = vec![None; c.chi.len()];
    for j in 0..n {
        let t = j as f64 / c.fps;
        let ogni = c.dati.0;
        let dato = ((t - c.dati.1) / ogni).floor() * ogni;
        let segue = (c.segue)(t);
        let f = r.quadro(&c.chi, segue, &c.sc, t, dato);
        let kl = f.k / c.sc.sf;
        let seg = segue.unwrap_or(0);
        m.quadri += 1;
        m.ms.push(f.ms);
        m.nuovi = m.nuovi.max(f.nuovi);
        m.tutti += f.nuovi;
        let g = |d: f64| d.sin().atan2(d.cos()).to_degrees();
        for (i, d, s, q, _) in &f.visti {
            if let Some((.., p, _)) = prima.as_ref().and_then(|p| p.visti.iter().find(|v| v.0 == *i)) {
                let (dx, dy) = (q.x - p.x, q.y - p.y);
                m.indietro = m.indietro.max(-(dx * q.h.cos() + dy * q.h.sin()));
            }
            if *i == seg {
                let (x, y) = (d.x * kl, d.y * kl);
                m.campo = [m.campo[0].min(x), m.campo[1].max(x), m.campo[2].min(y), m.campo[3].max(y)];
                m.angolo = m.angolo.max(g(q.h - f.ch).abs());
            }
            let nel = d.x > 0.0 && d.x < f.cam.w as f64 && d.y > 0.0 && d.y < f.cam.h as f64;
            if !nel {
                moto[*i] = None;
                continue;
            }
            m.visti += 1;
            m.scala = (m.scala.0.min(d.s / s), m.scala.1.max(d.s / s));
            let vecchio = prima.as_ref().and_then(|p| p.visti.iter().find(|v| v.0 == *i));
            if let Some((_, e, ..)) = vecchio {
                m.gradino = m.gradino.max((d.s / e.s).max(e.s / d.s) - 1.0);
                let (vx, vy) = ((d.x - e.x) * kl, (d.y - e.y) * kl);
                if *i == seg {
                    m.salto = m.salto.max(vx.hypot(vy));
                } else if let Some((ax, ay)) = moto[*i] {
                    let sc = (vx - ax).hypot(vy - ay);
                    if sc > 9.0 && std::env::var("SPIA").is_ok() {
                        eprintln!(
                            "t {t:.2} {} scatto {} {sc:.0} pt, scala {:.2}, da ({ax:.1} {ay:.1}) a ({vx:.1} {vy:.1})",
                            env.name(),
                            c.chi[*i].nome,
                            d.s
                        );
                    }
                    m.altri = m.altri.max(sc);
                }
                moto[*i] = Some((vx, vy));
                let n = |f: &Fatto| f.nomi.iter().find(|p| p.i == *i).map(|p| (p.y, p.nome));
                if let (Some(a), Some(b)) = (n(&f), n(prima.as_ref().unwrap())) {
                    m.trema = m.trema.max((a.0 - b.0 - vy).abs());
                    if (a.0 - b.0 - vy).abs() > 8.0 && std::env::var("SPIA").is_ok() {
                        eprintln!(
                            "t {t:.2} {} salta {} di {:.0} {:?}>{:?}",
                            env.name(),
                            c.chi[*i].nome,
                            (a.0 - b.0 - vy).abs(),
                            b,
                            a
                        );
                    }
                    m.sfarfalla += (a.1 != b.1) as usize;
                } else {
                    m.sfarfalla += (n(&f).is_some() != n(prima.as_ref().unwrap()).is_some()) as usize;
                }
            }
        }
        if let Some(p) = &prima {
            m.giro = m.giro.max(g(f.ch - p.ch).abs());
            let atteso = c.chi[seg].molt / 60.0 * r.w.t.l / c.fps;
            m.strappo = m.strappo.max((f.cs - p.cs - atteso).abs() / r.w.t.l.min(1e9) * r.w.t.l);
        }
        // coppie: compenetrazione e ordine
        let v = &f.visti;
        for a in 0..v.len() {
            for b in a + 1..v.len() {
                let (e, ax) = entra(&v[a].3, &v[b].3);
                m.coppie += 1;
                if e > 1.0 && std::env::var("SPIA").is_ok() {
                    let (p, q) = (&v[a].3, &v[b].3);
                    let (dx, dy) = (q.x - p.x, q.y - p.y);
                    let (u, w) = (dx * p.h.cos() + dy * p.h.sin(), dy * p.h.cos() - dx * p.h.sin());
                    let (x, y) = (&c.chi[v[a].0], &c.chi[v[b].0]);
                    eprintln!(
                        "t {t:.2} {} {}({}) - {}({}) entra {e:.1} avanti {u:.1} lato {w:.1}",
                        env.name(),
                        x.nome,
                        x.corsia,
                        y.nome,
                        y.corsia
                    );
                }
                if e > 1.0 {
                    m.dentro += 1;
                    m.peggio = m.peggio.max(e);
                } else if tocca(&v[a].1, &v[b].1) {
                    // chi sta dalla parte della cinepresa va disegnato dopo
                    let fo = f.cam.f3;
                    let lontano_b = ax[0] * fo[0] + ax[1] * fo[1];
                    if lontano_b.abs() > 0.15 && (lontano_b > 0.0) != (v[b].4 > v[a].4) && v[a].2.min(v[b].2) > 0.45 {
                        m.ordine += 1;
                        if std::env::var("SPIA").is_ok() {
                            let (x, y) = (&v[a], &v[b]);
                            eprintln!("t {t:.2} {} ordine {} s{:.2} ({:.0},{:.0}) - {} s{:.2} ({:.0},{:.0}) asse {lontano_b:.2}", env.name(), c.chi[x.0].nome, x.2, x.1.x, x.1.y, c.chi[y.0].nome, y.2, y.1.x, y.1.y);
                        }
                    }
                }
            }
        }
        // cartellini
        let ca: Vec<Riq> = f.nomi.iter().map(|p| cartellino(p, c.chi[p.i].nome, c.chi[p.i].io)).collect();
        m.nomi += ca.len();
        let pa = pannelli(&c.sc, segue.is_some());
        for (i, a) in ca.iter().enumerate() {
            m.cart += ca.iter().enumerate().any(|(j, b)| i != j && comune(a, b) > 0.15 * a[2] * a[3]) as usize;
            m.pann += pa.iter().any(|b| comune(a, b) > 20.0) as usize;
            m.fuori += (a[1] < 0.0) as usize;
        }
        prima = Some(f);
    }
    m
}

/// Due mezzi si coprono sullo schermo (pixel pieni in comune).
fn tocca(a: &prep_px::draw::Drawn, b: &prep_px::draw::Drawn) -> bool {
    let (p, q) = (&a.spr, &b.spr);
    let (x0, x1) = (a.sx.max(b.sx), (a.sx + p.w as i64).min(b.sx + q.w as i64));
    let (y0, y1) = (a.sy.max(b.sy), (a.sy + p.h as i64).min(b.sy + q.h as i64));
    (y0..y1).any(|y| {
        (x0..x1).any(|x| {
            p.px[(y - a.sy) as usize * p.w + (x - a.sx) as usize] != 0
                && q.px[(y - b.sy) as usize * q.w + (x - b.sx) as usize] != 0
        })
    })
}

fn gara(solo: Option<String>) {
    println!("caso                       ambiente   | seguito: campo x  y  salto pt | cinepresa giro° angolo° strappo u | altri scatto pt | dentro% peggio u  ordine indietro u | cart% pann% fuori% trema pt messi% cambi/s | scala  gradino% | ms medio p99 max nuovi max medi");
    for c in casi() {
        if solo.as_ref().is_some_and(|s| !c.nome.contains(s.as_str())) {
            continue;
        }
        for env in Env::ALL {
            let r = catch_unwind(AssertUnwindSafe(|| corri(&c, env)));
            let Ok(mut m) = r else {
                println!("{:<26} {:<10} | PANICO", c.nome, env.name());
                continue;
            };
            m.ms.sort_by(f64::total_cmp);
            let pc = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
            println!(
                "{:<26} {:<10} | {:5.1} {:5.1} {:5.1} | {:5.2} {:5.1} {:6.1} | {:5.1} | {:5.1} {:5.1} {:4} {:4.1} | {:3.0} {:3.0} {:3.0} {:4.1} {:3.0} {:4.1} | {:.2}-{:.2} {:3.0} | {:5.2} {:5.1} {:5.1} {} {:.2}",
                c.nome,
                env.name(),
                m.campo[1] - m.campo[0],
                m.campo[3] - m.campo[2],
                m.salto,
                m.giro,
                m.angolo,
                m.strappo,
                m.altri,
                pc(m.dentro, m.coppie),
                m.peggio,
                m.ordine,
                m.indietro,
                pc(m.cart, m.nomi),
                pc(m.pann, m.nomi),
                pc(m.fuori, m.nomi),
                m.trema,
                pc(m.nomi, m.visti),
                m.sfarfalla as f64 / c.secondi,
                m.scala.0,
                m.scala.1,
                m.gradino * 100.0,
                m.ms.iter().sum::<f64>() / m.quadri as f64,
                m.ms[m.quadri * 99 / 100],
                m.ms[m.quadri - 1],
                m.nuovi,
                m.tutti as f64 / m.quadri as f64
            );
        }
    }
}

/// Effetto per effetto e mezzo per mezzo: quanto è grande rispetto al mezzo e quanto lo copre.
fn effetti() {
    const E: [(&str, u32); 14] = [
        ("ritmo", fx::RITMO),
        ("gomme", fx::TYRES),
        ("focus", fx::FOCUS),
        ("fumo", fx::SMOKE),
        ("scia", fx::DRAFT),
        ("gialla", fx::YELLOW),
        ("piano", fx::PLAN),
        ("record", fx::PB),
        ("oro", fx::GOLD),
        ("+1", fx::UP),
        ("-1", fx::DOWN),
        ("corto", 1 << 20),
        ("freno", 1 << 21),
        ("tutti", TUTTI),
    ];
    let wd = World::new(Env::Natura, Sky::Day);
    let (w, h) = (420usize, 300usize);
    let mut ca = Cache::exact();
    println!("effetto  scala | area/mezzo medio max (chi) | larghezza/mezzo max (chi) | mezzo coperto% medio max (chi) | sotto terra px max");
    for (nome, bit) in E {
        for s in [1.0, 0.58, 0.27] {
            let mut r = vec![];
            for id in SKINS {
                let (mut area, mut largo, mut cop) = (0.0f64, 0.0f64, 0.0f64);
                for q in 0..12 {
                    let t = 3.0 + q as f64 * 0.137;
                    let f = 400.0;
                    let cam = Camera::new(0.0, 0.0, 14.0, 0.0, f / s, f, w, h, AZ0, EL0, 34.0, None);
                    let mk = |e: bool, ca: &mut Cache| {
                        let mut fr = Frame::new(w, h);
                        fr.px.fill(0xff50_a050);
                        let o = SkinOpt { skin: id, tag: 1, ..Default::default() };
                        let mut it: Vec<_> = skin_item(&cam, 0.0, 0.0, 0.0, 0.0, o).into_iter().collect();
                        let car = fx::FxCar {
                            tag: 1,
                            skin: id,
                            pos: 1000.0 + t * 160.0,
                            c: 0xe53935,
                            fx: bit & 0xffff,
                            zap: bit == 1 << 20,
                            chute: bit == 1 << 21,
                            level: 1.0,
                            plan: 1.0,
                            seed: 1,
                            ..Default::default()
                        };
                        let cars = [car];
                        if e {
                            fx::items(&cam, &cars, t, &mut it);
                        }
                        let d = draw_all(&mut fr, &wd, &cam, ca, &mut it, t);
                        if e {
                            fx::overlays(&mut fr, &cam, &cars, &d, t);
                        }
                        (fr, d)
                    };
                    let (a, d) = mk(false, &mut ca);
                    let (b, _) = mk(true, &mut ca);
                    let d = &d[0];
                    let (mut n, mut x0, mut x1, mut su, mut mezzo) = (0usize, w, 0usize, 0usize, 0usize);
                    for y in 0..h {
                        for x in 0..w {
                            let (u, v) = (x as i64 - d.sx, y as i64 - d.sy);
                            let mio = u >= 0
                                && v >= 0
                                && (u as usize) < d.spr.w
                                && (v as usize) < d.spr.h
                                && d.spr.px[v as usize * d.spr.w + u as usize] != 0;
                            mezzo += mio as usize;
                            if a.px[y * w + x] != b.px[y * w + x] {
                                n += 1;
                                su += mio as usize;
                                (x0, x1) = (x0.min(x), x1.max(x));
                            }
                        }
                    }
                    let q = d.bounds();
                    area = area.max(n as f64 / mezzo.max(1) as f64);
                    largo = largo.max((x1.max(x0) - x0) as f64 / (q.2 - q.0).max(1) as f64);
                    cop = cop.max(su as f64 / mezzo.max(1) as f64);
                }
                r.push((id, area, largo, cop));
            }
            let me = |g: fn(&(&str, f64, f64, f64)) -> f64| r.iter().map(g).sum::<f64>() / r.len() as f64;
            let mx = |g: fn(&(&'static str, f64, f64, f64)) -> f64| {
                r.iter().max_by(|a, b| g(a).total_cmp(&g(b))).map(|x| (g(x), x.0)).unwrap()
            };
            let (a, l, c) = (mx(|x| x.1), mx(|x| x.2), mx(|x| x.3));
            println!(
                "{nome:<8} {s:4.2} | {:5.2} {:5.2} {:<11} | {:5.2} {:<11} | {:3.0} {:3.0} {}",
                me(|x| x.1),
                a.0,
                a.1,
                l.0,
                l.1,
                me(|x| x.3) * 100.0,
                c.0 * 100.0,
                c.1
            );
        }
    }
}

/// Casi impossibili: dt zero e negativi, posizioni enormi o non finite, quadri di ogni misura.
fn limiti() {
    let prova = |nome: String, f: &mut dyn FnMut() -> bool| match catch_unwind(AssertUnwindSafe(f)) {
        Ok(true) => println!("ok      {nome}"),
        Ok(false) => println!("MALE    {nome}"),
        Err(e) => {
            let m = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string()));
            println!("PANICO  {nome}: {}", m.unwrap_or_default());
        }
    };
    let finito = |f: &Fatto| {
        f.cam.cam.iter().chain(&f.cam.f3).all(|v| v.is_finite())
            && f.visti.iter().all(|v| v.1.x.is_finite() && v.1.y.is_finite())
    };
    let b8 = || {
        let mut b = branco(8, 0.003, |i| 1.0 + i as f64 * 0.1);
        b.iter_mut().for_each(|u| {
            u.fx = 0x7ff;
            u.zap = true;
            u.chute = true;
        });
        b
    };
    for (w, h) in [
        (1.0, 1.0),
        (1.0, 300.0),
        (300.0, 1.0),
        (3.0, 3.0),
        (20.0, 400.0),
        (4000.0, 20.0),
        (4000.0, 3000.0),
        (320.0, 40.0),
    ] {
        for piede in [0.0, 230.0, 2000.0] {
            for sf in [0.5, 1.0, 3.0] {
                prova(format!("quadro {w}x{h} piede {piede} sf {sf}"), &mut || {
                    let sc = Schermo { w, h, sf, piede };
                    let mut r = Regia::new(Env::Natura, Sky::Day);
                    (0..4).all(|j| finito(&r.quadro(&b8(), None, &sc, j as f64 / 30.0, 0.0)))
                });
            }
        }
    }
    type Tempi = &'static [f64];
    let tempi: [(&str, Tempi); 6] = [
        ("dt zero", &[1.0, 1.0, 1.0, 1.0]),
        ("dt minuscolo", &[1.0, 1.0 + 1e-9, 1.0 + 2e-9, 1.0 + 3e-9]),
        ("dt enorme", &[1.0, 20.0, 5000.0, 90000.0]),
        ("ritorno dopo ore", &[1.0, 1.03, 14400.0, 14400.03]),
        ("orologio indietro", &[10.0, 9.0, 3.0, 3.1]),
        ("sedici milioni di secondi", &[1.6e7, 1.6e7 + 0.03, 1.6e7 + 0.06, 1.6e7 + 0.1]),
    ];
    for (n, ts) in tempi {
        prova(n.into(), &mut || {
            let mut r = Regia::new(Env::Circuito, Sky::Night);
            ts.iter().all(|t| finito(&r.quadro(&b8(), None, &TEL, *t, *t)))
        });
    }
    for (n, f0) in [("negativa", -3.7), ("enorme", 1e9), ("non un numero", f64::NAN), ("infinita", f64::INFINITY)] {
        prova(format!("posizione {n}"), &mut || {
            let mut b = b8();
            b[1].f0 = f0;
            let mut r = Regia::new(Env::Mare, Sky::Sunset);
            (0..4).all(|j| finito(&r.quadro(&b, None, &TEL, j as f64 / 30.0, 0.0)))
        });
        prova(format!("posizione propria {n}"), &mut || {
            let mut b = b8();
            b[0].f0 = f0;
            let mut r = Regia::new(Env::Mare, Sky::Sunset);
            (0..4).all(|j| finito(&r.quadro(&b, None, &TEL, j as f64 / 30.0, 0.0)))
        });
    }
}

/// Quadri di fila di un caso: `seq caso ambiente cartella da quanti passo [zoom]`.
fn seq(a: &[String]) {
    let caso = casi().into_iter().find(|c| c.nome == a[0]).expect("caso");
    let env = Env::from_name(&a[1]).unwrap();
    let n = |i: usize, d: f64| a.get(i).and_then(|v| v.parse().ok()).unwrap_or(d);
    let (da, quanti, passo) = (n(3, 2.0), n(4, 6.0) as usize, n(5, 1.0));
    let sky = match a.get(7).map(|s| s.as_str()) {
        Some("notte") => Sky::Night,
        Some("tramonto") => Sky::Sunset,
        _ => Sky::Day,
    };
    std::fs::create_dir_all(&a[2]).unwrap();
    let mut r = Regia::new(env, sky);
    let j0 = (da * caso.fps) as usize;
    let mut testo = String::new();
    for j in 0..j0 + (quanti as f64 * passo) as usize {
        let t = j as f64 / caso.fps;
        let dato = ((t - caso.dati.1) / caso.dati.0).floor() * caso.dati.0;
        let segue = (caso.segue)(t);
        let f = r.quadro(&caso.chi, segue, &caso.sc, t, dato);
        if j >= j0 && (j - j0).is_multiple_of(passo as usize) {
            let i = (j - j0) / passo as usize;
            r.salva(&format!("{}/f{i:03}.png", a[2]), n(6, 2.0) as u32);
            // i cartellini, per disegnarli sopra: x y larghezza altezza nome
            for p in &f.nomi {
                let u = &caso.chi[p.i];
                let c = cartellino(p, u.nome, u.io);
                let kl = f.k / caso.sc.sf;
                let nome = if p.nome { u.nome } else { "-" };
                testo += &format!(
                    "{i} {:.1} {:.1} {:.1} {:.1} {nome} {:06x}\n",
                    c[0] / kl,
                    c[1] / kl,
                    c[2] / kl,
                    c[3] / kl,
                    u.c
                );
            }
        }
    }
    std::fs::write(format!("{}/cart.txt", a[2]), testo).unwrap();
}

/// Tutti i mezzi in fila come in gara, con la loro ombra: `mezzi uscita [scala] [v]`.
fn mezzi(a: &[String]) {
    let s: f64 = a.get(1).and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let v = a.get(2).map_or(0, |v| Abiti::leggi(v).variante());
    let wd = World::new(Env::Natura, Sky::Day);
    let (cw, ch, col) = (104usize, 96usize, 8usize);
    let mut im = Frame::new(cw * col, ch * SKINS.len().div_ceil(col));
    for (i, id) in SKINS.iter().enumerate() {
        let mut fr = Frame::new(cw, ch);
        fr.px.fill(0xff63_5d5a);
        let cam = Camera::new(0.0, 0.0, 14.0, 0.0, 306.0 / s, 300.0, cw, ch, AZ0, EL0, 34.0, Some((14.0, 12.0)));
        let o = SkinOpt { skin: id, s: Some(s), fr: Some(0), c: 0x2b8fd6, v, ..Default::default() };
        let mut it: Vec<_> = skin_item(&cam, 0.0, 0.0, 0.0, 0.0, o).into_iter().collect();
        draw_all(&mut fr, &wd, &cam, &mut Cache::exact(), &mut it, 0.0);
        let (x0, y0) = (i % col * cw, i / col * ch);
        for y in 0..ch {
            im.px[(y0 + y) * cw * col + x0..][..cw].copy_from_slice(&fr.px[y * cw..][..cw]);
        }
    }
    salva(&im, &a[0], 2);
}

/// Pezzi staccati che compaiono solo da lontano: quante isole di pixel ha ogni modello a ogni scala.
fn isole() {
    const FERMI: [&str; 14] = [
        "lampione",
        "casa",
        "campanile",
        "cascina",
        "tribuna",
        "podio",
        "faro",
        "ombrellone",
        "barca",
        "semaforo",
        "torre",
        "fontana",
        "villa",
        "chiesa",
    ];
    for id in SKINS.iter().chain(FERMI.iter()) {
        let Some(m) = model(id) else { continue };
        let conta = |s: f64| {
            let mut peggio = 0;
            for (a, f) in [(-0.96, 0), (-0.96, 3), (0.4, 5), (2.2, 6)] {
                let sp = render(&m(0x888888, f, 0), a, 0.26, s, Sky::Day);
                let mut visto = vec![false; sp.w * sp.h];
                let mut n = 0;
                for i in 0..sp.w * sp.h {
                    if visto[i] || sp.px[i] == 0 {
                        continue;
                    }
                    n += 1;
                    let mut pila = vec![i];
                    while let Some(j) = pila.pop() {
                        if visto[j] || sp.px[j] == 0 {
                            continue;
                        }
                        visto[j] = true;
                        let (x, y) = ((j % sp.w) as i64, (j / sp.w) as i64);
                        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
                            let (u, v) = (x + dx, y + dy);
                            if u >= 0 && v >= 0 && (u as usize) < sp.w && (v as usize) < sp.h {
                                pila.push(v as usize * sp.w + u as usize);
                            }
                        }
                    }
                }
                peggio = peggio.max(n);
            }
            peggio
        };
        let v: Vec<i32> = [2.0, 1.0, 0.7, 0.48, 0.33, 0.22, 0.15].iter().map(|s| conta(*s)).collect();
        if v.iter().any(|n| *n > v[0]) {
            println!("{id:<12} isole a 2 1 .7 .48 .33 .22 .15: {v:?}");
        }
    }
}

/// Quanto costa il profilo: primo quadro, quadri girando il mezzo e quadri di corsa (ms, al peggio).
fn pose() {
    use prep_px::posa::{Chi, Fuoco, Mira, Palco, Quadro};
    println!("mezzo        k | primo  gira medio max | corsa medio max");
    let mut tot = [0.0f64; 5];
    for (w, h, k) in [(360.0, 300.0, 0.5), (360.0, 300.0, 1.0), (560.0, 640.0, 0.5)] {
        for skin in SKINS {
            let chi = Chi::new(skin, 0xe53935, 0);
            let mut p = Palco::new(Env::Natura, Sky::Day);
            let mut fai = |corre: bool, j: u32, az: f64| {
                let mira = Mira::new(&chi, w, h, Fuoco::Tutti, corre);
                let q = Quadro { w, h, k, az, el: EL0, mira, f: j, passo: 8.0, corre, saluta: false, vivo: true };
                let t = std::time::Instant::now();
                p.disegna(&chi, &q);
                t.elapsed().as_secs_f64() * 1000.0
            };
            let uno = fai(false, 0, AZ0);
            let gira: Vec<f64> = (0..24).map(|j| fai(false, j, AZ0 + j as f64 * 0.13)).collect();
            let corsa: Vec<f64> = (0..24).map(|j| fai(true, j, AZ0)).collect();
            let m = |v: &[f64]| (v.iter().sum::<f64>() / v.len() as f64, v.iter().copied().fold(0.0, f64::max));
            let (a, b) = (m(&gira), m(&corsa));
            for (t, v) in tot.iter_mut().zip([uno, a.0, a.1, b.0, b.1]) {
                *t = t.max(v);
            }
            println!("{skin:<11} {w}x{h} {k} | {uno:5.1} {:5.1} {:5.1} | {:5.1} {:5.1}", a.0, a.1, b.0, b.1);
        }
    }
    println!("al peggio: {tot:.1?}");
}
