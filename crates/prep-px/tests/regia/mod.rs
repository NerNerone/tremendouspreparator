//! La gara come la monta l'app (`prep-app/src/app/pixel.rs`, `px_tick`), senza interfaccia: le stesse
//! posizioni, distanze, soste, cinepresa ed effetti, quadro per quadro, più le misure di quello
//! che si vede. La usano `examples/controlla.rs` e `tests/visuale.rs`.
#![allow(dead_code)]

use prep_px::canvas::Frame;
use prep_px::draw::{draw_all, prop_items, skin_item, Cache, Drawn, SkinOpt};
use prep_px::fx;
use prep_px::griglia::Segui;
use prep_px::models::ingombro;
use prep_px::ripresa::{largo_nome, Cartellini, Nome, Posato, Ripresa, MINIMO, TARGHETTA};
use prep_px::scene::{background, Camera, World};
use prep_px::schiera::{Corre, Schiera};
use prep_px::sol::Sky;
use prep_px::sosta::{sosta, sosta_mezzo, Fermo, Mezzo, Sosta, RIPARTE};
use prep_px::track::Env;

/// Uno in gara, come arriva dalla squadra.
#[derive(Clone, Debug)]
pub struct Uno {
    pub nome: &'static str,
    pub skin: &'static str,
    pub c: u32,
    pub v: u64,
    /// giri fatti a tempo zero e moltiplicatore
    pub f0: f64,
    pub molt: f64,
    pub corsia: f64,
    pub lato: f64,
    /// livello della piazzola (quante ce n'è già nello stesso punto)
    pub fila: f64,
    pub io: bool,
    pub fx: u32,
    pub zap: bool,
    pub chute: bool,
    /// ai box da, a (secondi)
    pub box_: Option<(f64, f64)>,
    pub livello: f64,
}

impl Uno {
    pub fn new(nome: &'static str, skin: &'static str, f0: f64, molt: f64, corsia: f64) -> Uno {
        Uno {
            nome,
            skin,
            c: 0x2b8fd6,
            v: 0,
            f0,
            molt,
            corsia,
            lato: 1.0,
            fila: 0.0,
            io: false,
            fx: 0,
            zap: false,
            chute: false,
            box_: None,
            livello: 1.0,
        }
    }
    pub fn io(mut self) -> Uno {
        self.io = true;
        self
    }
    fn pit(&self, t: f64) -> bool {
        self.box_.is_some_and(|(a, b)| t >= a && t < b)
    }
    /// giri fatti a `t`, fermi ai box
    pub fn f(&self, t: f64) -> f64 {
        let fermo = self.box_.map_or(0.0, |(a, b)| (t.min(b) - a).max(0.0));
        self.f0 + self.molt / 60.0 * (t - fermo)
    }
}

/// Lo schermo: misura del riquadro (punti), pixel per punto, piede coperto, e i pixel del quadro.
#[derive(Clone, Copy, Debug)]
pub struct Schermo {
    pub w: f64,
    pub h: f64,
    pub sf: f64,
    pub piede: f64,
}

impl Schermo {
    /// Pixel dello schermo per ogni pixel del quadro, e misura del quadro (come `px_tick`).
    pub fn quadro(&self) -> (f64, usize, usize) {
        const CAP: f64 = 46_000.0;
        let (pw, ph) = (self.w * self.sf, self.h * self.sf);
        let mut k = (2.0 * self.sf).round().max(1.0);
        while (pw / k).ceil() * (ph / k).ceil() > CAP {
            k += 1.0;
        }
        (k, (pw / k).ceil() as usize, (ph / k).ceil() as usize)
    }
}

/// La pianta di un mezzo in pista: centro, direzione, mezza lunghezza e mezza larghezza.
#[derive(Clone, Copy, Debug)]
pub struct Pianta {
    pub x: f64,
    pub y: f64,
    pub h: f64,
    pub a: f64,
    pub b: f64,
}

/// Quanto due piante entrano una nell'altra (unità di pista, ≤ 0 = staccate) e l'asse che le separa di più.
pub fn entra(p: &Pianta, q: &Pianta) -> (f64, [f64; 2]) {
    let ax = |r: &Pianta| [[r.h.cos(), r.h.sin()], [-r.h.sin(), r.h.cos()]];
    let (dx, dy) = (q.x - p.x, q.y - p.y);
    let mezzo = |r: &Pianta, n: [f64; 2]| {
        let [u, v] = ax(r);
        r.a * (u[0] * n[0] + u[1] * n[1]).abs() + r.b * (v[0] * n[0] + v[1] * n[1]).abs()
    };
    let mut best = (f64::MAX, [1.0, 0.0]);
    for n in ax(p).into_iter().chain(ax(q)) {
        let d = dx * n[0] + dy * n[1];
        let e = mezzo(p, n) + mezzo(q, n) - d.abs();
        if e < best.0 {
            best = (e, if d < 0.0 { [-n[0], -n[1]] } else { n });
        }
    }
    best
}

/// Un quadro fatto: quello che serve a misurarlo.
pub struct Fatto {
    pub cam: Camera,
    pub k: f64,
    pub ch: f64,
    pub cs: f64,
    /// per ogni mezzo disegnato: indice, disegno, scala vera della prospettiva, pianta, profondità
    pub visti: Vec<(usize, Drawn, f64, Pianta, f64)>,
    /// i cartellini: `i` è l'indice del mezzo
    pub nomi: Vec<Posato>,
    pub ms: f64,
    pub nuovi: usize,
}

struct AiBox {
    dal: f64,
    base: f64,
    via: Option<f64>,
    /// già ai box aprendo la vista
    gia: bool,
}

pub struct Regia {
    pub w: World,
    pub cache: Cache,
    pub fr: Frame,
    cars: Vec<Option<Segui>>,
    soste: Vec<Option<AiBox>>,
    schiera: Schiera,
    ripresa: Ripresa,
    cartellini: Cartellini,
    last: Option<f64>,
    /// animazioni ridotte
    pub fermo: bool,
}

impl Regia {
    pub fn new(env: Env, sky: Sky) -> Regia {
        Regia {
            w: World::new(env, sky),
            cache: Cache::default(),
            fr: Frame::new(0, 0),
            cars: vec![],
            soste: vec![],
            schiera: Schiera::default(),
            ripresa: Ripresa::default(),
            cartellini: Cartellini::default(),
            last: None,
            fermo: false,
        }
    }

    /// Un quadro all'istante `t` (secondi da quando si guarda); `dato` = quando la gara ha calcolato
    /// le posizioni; `segue` = chi si segue se non sé.
    pub fn quadro(&mut self, chi: &[Uno], segue: Option<usize>, sc: &Schermo, t: f64, dato: f64) -> Fatto {
        let t0 = std::time::Instant::now();
        let (k, aw, ah) = sc.quadro();
        self.fr.resize(aw, ah);
        let dt = self.last.map_or(0.0, |l| t - l).clamp(0.0, 0.5);
        self.last = Some(t);
        let n = chi.len();
        self.cars.resize_with(n, || None);
        self.soste.resize_with(n, || None);
        let w = &self.w;
        let tr = &w.t;
        let box_d = |c: &Uno| c.lato * (tr.hw + 20.0);
        let mut fermi: Vec<Option<Mezzo>> = vec![None; n];
        let ids: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        let mut corre: Vec<Corre> = vec![];
        for (i, c) in chi.iter().enumerate() {
            let visto = self.cars[i].is_some();
            let pit = c.pit(dato);
            let (df, dv) = (c.f(dato), if pit { 0.0 } else { c.molt / 60.0 });
            let f = self.cars[i].get_or_insert_with(|| Segui::new(df, dv, dato, t)).passo(df, dv, dato, t);
            if pit {
                let b = self.soste[i].get_or_insert(AiBox {
                    dal: t,
                    base: if visto { 0.0 } else { 20.0 },
                    via: None,
                    gia: !visto,
                });
                if b.via.take().is_some() {
                    (b.dal, b.base) = (t, 0.0);
                }
            } else if let Some(b) = &mut self.soste[i] {
                let via = *b.via.get_or_insert(t);
                if t - via >= RIPARTE {
                    self.soste[i] = None;
                }
            }
            let b = self.soste[i].as_ref();
            fermi[i] = b.map(|b| sosta_mezzo(c.skin, c.v, b.base + t - b.dal, b.via.map(|v| t - v)));
            corre.push(Corre {
                id: &ids[i],
                skin: c.skin,
                s: f * tr.l,
                v: dv * tr.l,
                corsia: c.corsia,
                ai_box: pit,
                box_d: box_d(c),
                dentro: fermi[i].map_or(0.0, |m| m.dentro),
                via: b.and_then(|b| b.via).map(|v| t - v),
                gia: b.is_some_and(|b| b.gia),
            });
        }
        let posti = self.schiera.passo(&corre, tr, dt, self.fermo);
        let io = chi.iter().position(|c| c.io);
        let seg = segue.or(io).unwrap_or(0);
        let segui_me = segue.is_none();
        let cs = posti[seg].s;
        let giu = if segui_me { 0.0 } else { TARGHETTA * sc.sf / k };
        let q = self.ripresa.passo(
            tr,
            &ids[seg],
            (cs, posti[seg].d),
            (aw, ah.saturating_sub(giu as usize)),
            dt,
            self.fermo,
        );
        let ch = q.h;
        let cam = q.cinepresa(tr, aw, ah, sc.piede * sc.sf / k / 2.0 - giu);
        self.cache.begin_frame();
        background(w, &mut self.fr.px, &cam, t);
        let mut items = vec![];
        prop_items(w, &cam, &mut items, t);
        let mut fxc = vec![];
        let mut piante = vec![None; n];
        for (i, c) in chi.iter().enumerate() {
            let m = fermi[i];
            let strada = posti[i].s;
            if !strada.is_finite() {
                continue;
            }
            let a = tr.posa(strada, posti[i].d);
            let tag = i as u32 + 1;
            let s = (c.io && segui_me).then_some(q.misura);
            // troppo lontano: una macchia
            if s.is_none() && cam.proj(a.x, a.y, 0.0).is_none_or(|p| p.s < MINIMO) {
                continue;
            }
            if let Some(b) = &self.soste[i] {
                let q = tr.posa(posti[i].piazzola, box_d(c));
                let car = Fermo {
                    skin: c.skin,
                    i: i as u32,
                    v: c.v,
                    s,
                    big: true,
                    x: q.x,
                    y: q.y,
                    h: q.h,
                    c: c.c,
                    seed: i as u32,
                    ..Default::default()
                };
                let da = b.base + t - b.dal;
                sosta(&cam, w, &Sosta { car, da, via: b.via.map(|v| t - v) }, &mut items);
            }
            let v = m.map_or(c.v, |m| m.v);
            let fr = m.and_then(|m| m.fr).or(Some(posti[i].fr));
            let o = SkinOpt {
                skin: c.skin,
                c: c.c,
                v,
                fr,
                i: i as u32,
                s,
                big: true,
                shade: if c.zap { fx::zap_shade(t, i as u32) } else { 0.0 },
                tag,
                ..Default::default()
            };
            if let Some(it) = skin_item(&cam, a.x, a.y, m.map_or(0.0, |m| m.z), a.h, o) {
                items.push(it);
                let (l, b) = ingombro(c.skin);
                piante[i] = Some(Pianta { x: a.x, y: a.y, h: a.h, a: l / 2.0, b: b / 2.0 });
                let corre = !c.pit(dato);
                fxc.push(fx::FxCar {
                    tag,
                    skin: c.skin,
                    i: i as u32,
                    v,
                    fr,
                    s,
                    x: a.x,
                    y: a.y,
                    h: a.h,
                    big: true,
                    pos: strada,
                    c: c.c,
                    fx: fx::gate(c.fx, corre, false, c.chute, c.zap),
                    zap: c.zap,
                    chute: c.chute,
                    level: c.livello,
                    plan: c.livello,
                    seed: i as u32,
                    ..Default::default()
                });
            }
        }
        fx::items(&cam, &fxc, t, &mut items);
        let drawn = draw_all(&mut self.fr, w, &cam, &mut self.cache, &mut items, t);
        fx::overlays(&mut self.fr, &cam, &fxc, &drawn, t);
        let kl = k / sc.sf;
        let nomi: Vec<Nome> = drawn
            .iter()
            .enumerate()
            .filter(|(_, d)| d.tag > 0)
            .map(|(j, d)| {
                let i = d.tag as usize - 1;
                let io = chi[i].io;
                // il nome di chi si segue è già nella targhetta
                let largo = if io || i == seg { 0.0 } else { largo_nome(chi[i].nome) };
                Nome { id: &ids[i], d: j, largo, foto: if io { 28.0 } else { 24.0 }, primo: i == seg }
            })
            .collect();
        let pa = pannelli(sc, segue.is_some());
        let mut posati = self.cartellini.passo(&drawn, &nomi, kl, (sc.w, sc.h), &pa, dt);
        for p in &mut posati {
            p.i = drawn[nomi[p.i].d].tag as usize - 1;
        }
        let ms = t0.elapsed().as_secs_f64() * 1000.0;
        let visti = drawn
            .into_iter()
            .filter(|d| d.tag > 0)
            .filter_map(|d| {
                let i = d.tag as usize - 1;
                let q = piante[i]?;
                let p = cam.proj(q.x, q.y, 0.0)?;
                Some((i, d, p.s, q, p.d))
            })
            .collect();
        Fatto { cam, k, ch, cs, visti, nomi: posati, ms, nuovi: self.cache.rendered }
    }

    pub fn salva(&self, file: &str, zoom: u32) {
        salva(&self.fr, file, zoom);
    }
}

pub fn salva(fr: &Frame, file: &str, zoom: u32) {
    let (w, h) = (fr.w as u32, fr.h as u32);
    let mut im = image::RgbImage::new(w * zoom, h * zoom);
    for (x, y, p) in im.enumerate_pixels_mut() {
        let v = fr.px[((y / zoom) * w + x / zoom) as usize];
        *p = image::Rgb([v as u8, (v >> 8) as u8, (v >> 16) as u8]);
    }
    im.save(file).unwrap();
}

/// Il cartellino di un mezzo sullo schermo, in punti: x, y, larghezza, altezza (come `PixelRace`
/// in `group.slint`).
pub type Riq = [f64; 4];

pub fn cartellino(p: &Posato, nome: &str, io: bool) -> Riq {
    let (w, h) = match (io, p.nome) {
        (true, _) => (28.0, 28.0),
        (_, true) => (24f64.max(largo_nome(nome)), 47.0),
        _ => (24.0, 24.0),
    };
    [p.x - w / 2.0, p.y - h, w, h]
}

/// Tabellone in alto a sinistra, LIVE in alto a destra, Segui/Circuito in basso a destra, chi si segue.
pub fn pannelli(sc: &Schermo, segue: bool) -> Vec<Riq> {
    let mut v =
        vec![[10.0, 10.0, 150.0, 24.0], [sc.w - 64.0, 11.0, 54.0, 22.0], [sc.w - 140.0, sc.h - 44.0, 130.0, 28.0]];
    if segue {
        v.push([10.0, 40.0, 170.0, 28.0]);
    }
    v
}

pub fn comune(a: &Riq, b: &Riq) -> f64 {
    let x = (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]);
    let y = (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]);
    x.max(0.0) * y.max(0.0)
}
