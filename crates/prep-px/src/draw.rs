//! La scena composta (`scene3.js`): oggetti lungo la pista e skin con la loro ombra, ordinati
//! dal più lontano al più vicino, sopra lo sfondo già nel quadro.

use std::collections::HashMap;
use std::rc::Rc;

use crate::canvas::{rgb, text_w, Frame};
use crate::gen::{gen, GenPal, Img};
use crate::js::round;
use crate::models::model;
use crate::scene::{tint, Camera, Proj, World};
use crate::sol::{render, Sky, Sprite, EM, PI};
use crate::track::{Gen, Kind};

const STEP: f64 = 7.5 * PI / 180.0;
const LODS: [f64; 13] = [1.25, 1.0, 0.84, 0.7, 0.58, 0.48, 0.4, 0.33, 0.27, 0.22, 0.18, 0.15, 0.12];
const LODS2: [f64; 18] =
    [2.6, 2.3, 2.0, 1.75, 1.5, 1.25, 1.0, 0.84, 0.7, 0.58, 0.48, 0.4, 0.33, 0.27, 0.22, 0.18, 0.15, 0.12];
const NERO: u32 = 0xff00_0000;

fn near(t: &[f64], s: f64) -> f64 {
    let mut b = t[0];
    for &v in t {
        if (v - s).abs() < (b - s).abs() {
            b = v;
        }
    }
    b
}
/// Scala di dettaglio più vicina (gli sprite esistono solo a queste scale).
pub fn lod(s: f64) -> f64 {
    near(&LODS, s)
}
/// Come [`lod`], ma anche più grande (podio, primi piani).
pub fn lod2(s: f64) -> f64 {
    near(&LODS2, s)
}
/// Azimut a passi di 7,5°: (passo, angolo).
fn qa(a: f64) -> (i32, f64) {
    let k = round(a.sin().atan2(a.cos()) / STEP);
    (k as i32, k * STEP)
}
/// Elevazione a passi di 0,07: (passo, angolo).
fn qe(e: f64) -> (i32, f64) {
    let k = round(e / 0.07);
    (k as i32, k * 0.07)
}
fn sky_n(s: Sky) -> u8 {
    match s {
        Sky::Day => 0,
        Sky::Sunset => 1,
        Sky::Night => 2,
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct SKey {
    id: &'static str,
    c: u32,
    f: u32,
    az: i32,
    e: i32,
    s: u64,
    sky: u8,
    v: u64,
}

struct Ent<T> {
    v: Rc<T>,
    used: u64,
    bytes: usize,
}

/// Sprite e alberi già disegnati, limitati in memoria (`max_bytes`: oltre, via i meno usati).
/// Per quadro disegna al più `budget` sprite nuovi; oltre, riusa la variante pronta più vicina dello
/// stesso modello (angolo, elevazione, scala o fotogramma). Un modello mai visto si disegna sempre.
pub struct Cache {
    spr: HashMap<SKey, Ent<Sprite>>,
    /// le varianti pronte di ogni modello (stesso id, colore, variante, cielo)
    fam: HashMap<(&'static str, u32, u64, u8), Vec<SKey>>,
    gens: HashMap<(Gen, i64, u32, u8, u32), Ent<Img>>,
    sb: usize,
    gb: usize,
    tick: u64,
    misses: usize,
    pub budget: usize,
    pub max_bytes: usize,
    /// sprite disegnati da capo nell'ultimo quadro
    pub rendered: usize,
}

impl Default for Cache {
    fn default() -> Self {
        Cache::new(6, 12 << 20)
    }
}

fn lod_i(bits: u64) -> i32 {
    LODS2.iter().position(|x| x.to_bits() == bits).map_or(99, |i| i as i32)
}

/// Quanto una variante pronta è lontana da quella voluta.
fn dist(a: &SKey, k: &SKey) -> i32 {
    let daz = (a.az - k.az).rem_euclid(48);
    daz.min(48 - daz) * 2 + (a.e - k.e).abs() * 3 + (lod_i(a.s) - lod_i(k.s)).abs() * 4 + (a.f != k.f) as i32
}

fn sbytes(s: &Sprite) -> usize {
    s.px.len() * 6 + 96
}

impl Cache {
    pub fn new(budget: usize, max_bytes: usize) -> Cache {
        Cache {
            spr: HashMap::new(),
            fam: HashMap::new(),
            gens: HashMap::new(),
            sb: 0,
            gb: 0,
            tick: 0,
            misses: 0,
            budget,
            max_bytes: max_bytes.max(4096),
            rendered: 0,
        }
    }
    /// Senza limiti: ogni sprite esatto (per i confronti).
    pub fn exact() -> Cache {
        Cache::new(usize::MAX, usize::MAX)
    }
    pub fn len(&self) -> usize {
        self.spr.len()
    }
    pub fn is_empty(&self) -> bool {
        self.spr.is_empty()
    }
    /// Memoria occupata (stima).
    pub fn bytes(&self) -> usize {
        self.sb + self.gb
    }

    /// Da chiamare all'inizio di ogni quadro.
    pub fn begin_frame(&mut self) {
        self.tick += 1;
        self.misses = 0;
        self.rendered = 0;
        let m = self.max_bytes;
        if trim(&mut self.spr, &mut self.sb, m - m / 4) {
            let spr = &self.spr;
            self.fam.retain(|_, v| {
                v.retain(|k| spr.contains_key(k));
                !v.is_empty()
            });
        }
        trim(&mut self.gens, &mut self.gb, m / 4);
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn sprite(
        &mut self,
        id: &'static str,
        c: u32,
        f: u32,
        az: (i32, f64),
        e: (i32, f64),
        s: f64,
        sky: Sky,
        v: u64,
    ) -> Option<Rc<Sprite>> {
        let k = SKey { id, c, f, az: az.0, e: e.0, s: s.to_bits(), sky: sky_n(sky), v };
        let tick = self.tick;
        if let Some(en) = self.spr.get_mut(&k) {
            en.used = tick;
            return Some(en.v.clone());
        }
        let fk = (id, c, v, k.sky);
        if self.misses >= self.budget {
            if let Some(best) = self.fam.get(&fk).and_then(|vs| vs.iter().min_by_key(|x| dist(x, &k))) {
                let en = self.spr.get_mut(best).expect("famiglia allineata");
                en.used = tick;
                return Some(en.v.clone());
            }
        }
        let m = model(id)?;
        self.misses += 1;
        self.rendered += 1;
        let sp = Rc::new(render(&m(c, f, v), az.1, e.1, s, sky));
        let bytes = sbytes(&sp);
        self.sb += bytes;
        self.spr.insert(k, Ent { v: sp.clone(), used: tick, bytes });
        self.fam.entry(fk).or_default().push(k);
        Some(sp)
    }

    fn gen(&mut self, g: Gen, hp: i64, pal: &GenPal, u: u32, sky: Sky, var: u32) -> Rc<Img> {
        let k = (g, hp, u, sky_n(sky), var);
        let tick = self.tick;
        if let Some(en) = self.gens.get_mut(&k) {
            en.used = tick;
            return en.v.clone();
        }
        let im = Rc::new(gen(g, hp as f64, pal, var));
        let bytes = im.px.len() * 4 + 64;
        self.gb += bytes;
        self.gens.insert(k, Ent { v: im.clone(), used: tick, bytes });
        im
    }
}

fn trim<K: Copy + Eq + std::hash::Hash, T>(m: &mut HashMap<K, Ent<T>>, tot: &mut usize, max: usize) -> bool {
    if *tot <= max {
        return false;
    }
    let mut v: Vec<(u64, K, usize)> = m.iter().map(|(k, e)| (e.used, *k, e.bytes)).collect();
    v.sort_by_key(|x| x.0);
    for (_, k, b) in v {
        if *tot <= max - max / 4 {
            break;
        }
        m.remove(&k);
        *tot -= b;
    }
    true
}

/// Una skin in scena.
#[derive(Clone, Debug)]
pub struct SkinOpt {
    pub skin: &'static str,
    pub c: u32,
    /// sfasa l'animazione tra concorrenti
    pub i: u32,
    pub yaw: f64,
    /// scala fissa invece di quella della prospettiva
    pub s: Option<f64>,
    /// scale anche più grandi di 1,25
    pub big: bool,
    /// fotogramma fisso
    pub fr: Option<u32>,
    pub v: u64,
    /// quota del suolo sotto (per l'ombra)
    pub gz: f64,
    /// scala dell'ombra
    pub gsc: f64,
    /// velo scuro sopra (0..1)
    pub shade: f64,
    /// opacità (il mezzo di ieri è semitrasparente)
    pub a: f64,
    pub hide: bool,
    /// l'ombra cade solo sulla faccia in su `k` dello sprite già disegnato con quell'etichetta
    pub gon: Option<(u32, u16)>,
    /// punto sullo schermo imposto per lo sprite e per l'ombra
    pub at: Option<(f64, f64)>,
    pub gat: Option<(f64, f64)>,
    /// etichetta per ritrovarlo fra i disegnati (0 = nessuna)
    pub tag: u32,
}

impl Default for SkinOpt {
    fn default() -> Self {
        SkinOpt {
            skin: "mono",
            c: 0xe53935,
            i: 0,
            yaw: 0.0,
            s: None,
            big: false,
            fr: None,
            v: 0,
            gz: 0.0,
            gsc: 1.0,
            shade: 0.0,
            a: 1.0,
            hide: false,
            gon: None,
            at: None,
            gat: None,
            tag: 0,
        }
    }
}

/// L'id interno di una skin (o `mono` se sconosciuta).
pub fn skin_id(s: &str) -> &'static str {
    crate::models::SKINS.iter().copied().find(|k| *k == s).unwrap_or("mono")
}

#[derive(Clone, Debug)]
struct SkinIt {
    x: f64,
    y: f64,
    z: f64,
    hd: f64,
    o: SkinOpt,
    p: Proj,
    g: Proj,
}

#[derive(Clone, Debug)]
enum What {
    Prop(u32, Proj),
    Skin(Box<SkinIt>),
    /// l'eco di una skin: solo la sagoma, bordo e righe nei due colori
    Eco(Box<SkinIt>, [u32; 2]),
    Veste(Box<SkinIt>, crate::fx::Veste),
    Fx(Vec<Prim>),
}

/// Un tocco di effetto (vedi [`crate::fx`]), in coordinate dello schermo.
#[derive(Clone, Debug)]
pub enum Prim {
    /// punto (x, y, colore, opacità)
    Dot(f64, f64, u32, f64),
    /// ellisse piena (x, y, rx, ry, colore, opacità)
    Ell(f64, f64, f64, f64, u32, f64),
    /// segmento (x0, y0, x1, y1, colore, opacità, tratteggiato)
    Line(f64, f64, f64, f64, u32, f64, bool),
    /// ritaglio già colorato (angolo in alto a sinistra, larghezza, pixel; 0 = vuoto)
    Toppa(i64, i64, usize, Vec<u32>),
}

/// Un elemento da ordinare per profondità.
#[derive(Clone, Debug)]
pub struct Item {
    pub d: f64,
    what: What,
}

impl Item {
    /// L'oggetto di scena `i` già proiettato in `p` (la mappa dall'alto lo mette lei).
    pub fn prop(i: u32, p: Proj) -> Item {
        Item { d: p.d, what: What::Prop(i, p) }
    }
    /// Effetti da disegnare alla profondità `d`.
    pub fn fx(d: f64, p: Vec<Prim>) -> Item {
        Item { d, what: What::Fx(p) }
    }
    /// Disegna subito i ritagli, se l'elemento ne ha.
    pub(crate) fn toppa(&self, fr: &mut Frame) {
        if let What::Fx(ps) = &self.what {
            for p in ps {
                if let Prim::Toppa(x, y, w, px) = p {
                    fr.img(px, (*w).max(1), *x, *y);
                }
            }
        }
    }
}

/// Il fotogramma dell'andatura (0..8) al tempo `t` di chi è sfasato di `i`.
pub fn fotogramma(skin: &str, t: f64, i: u32) -> u32 {
    ((t * crate::models::cadence(skin) + i as f64 * 3.0).floor() as i64).rem_euclid(8) as u32
}

/// Da dove lo sprite di chi sta in (x, y, z) girato di `hd` è visto: azimut ed elevazione, a
/// passi, ognuno col suo numero.
pub(crate) fn vista(c: &Camera, x: f64, y: f64, z: f64, hd: f64) -> ((i32, f64), (i32, f64)) {
    (qa(c.cam_az(x, y) - hd), qe(c.spr_e(x, y, z)))
}

/// Quello che è stato disegnato di una skin: per i nomi e le foto sopra, e per le ombre altrui.
#[derive(Clone, Debug)]
pub struct Drawn {
    pub tag: u32,
    pub spr: Rc<Sprite>,
    /// angolo in alto a sinistra dello sprite
    pub sx: i64,
    pub sy: i64,
    /// punto del modello sullo schermo e sua scala
    pub x: f64,
    pub y: f64,
    pub s: f64,
    /// da dove è visto: azimut ed elevazione
    pub az: f64,
    pub el: f64,
}

impl Drawn {
    /// Il riquadro dei pixel davvero colorati (x0, y0, x1, y1), x1 e y1 esclusi.
    pub fn bounds(&self) -> (i64, i64, i64, i64) {
        let (w, h) = (self.spr.w, self.spr.h);
        let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                if self.spr.px[y * w + x] != 0 {
                    x0 = x0.min(x);
                    x1 = x1.max(x + 1);
                    y0 = y0.min(y);
                    y1 = y1.max(y + 1);
                }
            }
        }
        if x1 == 0 {
            return (self.sx, self.sy, self.sx, self.sy);
        }
        (self.sx + x0 as i64, self.sy + y0 as i64, self.sx + x1 as i64, self.sy + y1 as i64)
    }
}

/// Una skin a (x, y, z) che guarda verso `hd`; `None` se dietro la cinepresa.
#[allow(clippy::too_many_arguments)]
pub fn skin_item(c: &Camera, x: f64, y: f64, z: f64, hd: f64, o: SkinOpt) -> Option<Item> {
    let mut p = c.proj(x, y, z)?;
    let mut g = c.proj(x, y, o.gz)?;
    if let Some((ax, ay)) = o.at {
        p.x = ax;
        p.y = ay;
    }
    if let Some((ax, ay)) = o.gat {
        g.x = ax;
        g.y = ay;
    }
    Some(Item { d: g.d, what: What::Skin(Box::new(SkinIt { x, y, z, hd, o, p, g })) })
}

/// L'eco di una skin alla profondità `d` (vedi [`crate::fx`]): il contorno in `col[0]` e dentro una
/// riga sì e una no in `col[1]`, come un ologramma.
#[allow(clippy::too_many_arguments)]
pub(crate) fn eco_item(c: &Camera, x: f64, y: f64, hd: f64, o: SkinOpt, col: [u32; 2], d: f64) -> Option<Item> {
    let p = c.proj(x, y, 0.0)?;
    Some(Item { d, what: What::Eco(Box::new(SkinIt { x, y, z: 0.0, hd, o, p, g: p }), col) })
}

/// Un effetto che segue la sagoma della skin (vedi [`crate::fx`]), alla profondità `d`.
pub(crate) fn veste_item(c: &Camera, x: f64, y: f64, hd: f64, o: SkinOpt, v: crate::fx::Veste, d: f64) -> Option<Item> {
    let p = c.proj(x, y, 0.0)?;
    Some(Item { d, what: What::Veste(Box::new(SkinIt { x, y, z: 0.0, hd, o, p, g: p }), v) })
}

/// Gli oggetti di scena vicini e il traffico.
pub fn prop_items(w_: &World, c: &Camera, items: &mut Vec<Item>, t: f64) {
    let (w, h, f) = (c.w as f64, c.h as f64, c.f);
    let mid = [c.cam[0] + c.f3[0] * f * 1.5, c.cam[1] + c.f3[1] * f * 1.5];
    let rad = 1400f64.max(f * 4.2);
    let g = |v: f64| (v / 400.0).floor() as i64;
    for gx in g(mid[0] - rad)..=g(mid[0] + rad) {
        for gy in g(mid[1] - rad)..=g(mid[1] + rad) {
            for &i in w_.grid.get(gx, gy) {
                let o = &w_.props[i as usize];
                let Some(p) = c.proj(o.x, o.y, 0.0) else { continue };
                if p.x < -160.0 || p.x > w + 160.0 || p.y < -20.0 || p.y > h + 260.0 {
                    continue;
                }
                match o.k {
                    Kind::Gen { .. } if p.s > 1.05 => continue,
                    Kind::Solid { .. } if o.d < 0.0 && p.s > 1.15 => continue,
                    _ => {}
                }
                items.push(Item { d: p.d, what: What::Prop(i, p) });
            }
        }
    }
    for tr in &w_.traffic {
        let a = w_.t.pt(tr.s - t * 330.0, tr.lane);
        let Some(p) = c.proj(a.x, a.y, 0.0) else { continue };
        if p.x < -100.0 || p.x > w + 100.0 || p.s < 0.1 {
            continue;
        }
        let o = SkinOpt { skin: tr.skin, c: tr.c, i: 9, ..Default::default() };
        items.extend(skin_item(c, a.x, a.y, 0.0, a.h + PI, o));
    }
}

/// Toglie dalla scena guardrail, lampioni e alberi che cadono nel rettangolo di centro (x, y)
/// girato di `h`: `a` avanti e indietro, `b` di lato. Lì c'è una piazzola.
pub fn sgombra(w: &World, items: &mut Vec<Item>, x: f64, y: f64, h: f64, a: f64, b: f64) {
    let (sh, ch) = h.sin_cos();
    items.retain(|it| match it.what {
        What::Prop(i, _) => {
            let o = &w.props[i as usize];
            let (dx, dy) = (o.x - x, o.y - y);
            (dx * ch + dy * sh).abs() > a || (dy * ch - dx * sh).abs() > b
        }
        _ => true,
    });
}

/// Disegna tutto, dal più lontano. Restituisce le skin disegnate.
pub fn draw_all(fr: &mut Frame, w: &World, c: &Camera, cache: &mut Cache, items: &mut [Item], t: f64) -> Vec<Drawn> {
    items.sort_by(|a, b| b.d.total_cmp(&a.d));
    let mut out: Vec<Drawn> = vec![];
    for it in items.iter() {
        match &it.what {
            What::Prop(i, p) => draw_prop(fr, w, c, cache, *i, p),
            What::Skin(s) => {
                if let Some(d) = draw_skin(fr, w, c, cache, s, t, &out) {
                    out.push(d);
                }
            }
            What::Eco(s, col) => draw_eco(fr, w, c, cache, s, *col),
            What::Veste(s, v) => {
                if let Some((spr, sx, sy)) = dove(w, c, cache, s) {
                    v.disegna(fr, &spr, sx, sy);
                }
            }
            What::Fx(ps) => {
                for p in ps {
                    match *p {
                        Prim::Toppa(x, y, w, ref px) => fr.img(px, w.max(1), x, y),
                        Prim::Dot(x, y, c, a) => fr.put_a(round(x) as i64, round(y) as i64, c, a),
                        Prim::Ell(x, y, rx, ry, c, a) => fr.pell(x, y, rx, ry, c, a, None),
                        Prim::Line(x0, y0, x1, y1, c, a, dot) => fr.line(x0, y0, x1, y1, c, a, dot),
                    }
                }
            }
        }
    }
    out
}

/// Il bordo scuro del riquadro.
pub fn edges(fr: &mut Frame) {
    let (w, h) = (fr.w as i64, fr.h as i64);
    fr.rect_a(0, 0, 1, h, NERO, 0.3);
    fr.rect_a(w - 1, 0, 1, h, NERO, 0.3);
    fr.rect_a(0, h - 1, w, 1, NERO, 0.3);
}

/// Lo sprite della skin e il suo angolo in alto a sinistra, senza disegnarlo.
fn dove(w: &World, c: &Camera, cache: &mut Cache, it: &SkinIt) -> Option<(Rc<Sprite>, i64, i64)> {
    let (o, p) = (&it.o, it.p);
    let s = o.s.unwrap_or_else(|| lod(p.s));
    let (az, eq) = vista(c, it.x, it.y, it.z, it.hd + o.yaw);
    let spr = cache.sprite(o.skin, o.c, o.fr.unwrap_or(0), az, eq, s, w.sky, o.v)?;
    let (sx, sy) = (round(p.x - spr.ox as f64) as i64, round(p.y - spr.oy as f64) as i64);
    Some((spr, sx, sy))
}

fn draw_eco(fr: &mut Frame, w: &World, c: &Camera, cache: &mut Cache, it: &SkinIt, col: [u32; 2]) {
    let Some((spr, sx, sy)) = dove(w, c, cache, it) else { return };
    let pieno = |x: i64, y: i64| {
        x >= 0 && y >= 0 && x < spr.w as i64 && y < spr.h as i64 && spr.px[y as usize * spr.w + x as usize] != 0
    };
    let (bordo, riga) = (rgb(col[0]), rgb(col[1]));
    for y in 0..spr.h as i64 {
        for x in 0..spr.w as i64 {
            if !pieno(x, y) {
                continue;
            }
            if !(pieno(x - 1, y) && pieno(x + 1, y) && pieno(x, y - 1) && pieno(x, y + 1)) {
                fr.put(sx + x, sy + y, bordo);
            } else if (sy + y) & 1 == 0 {
                fr.put(sx + x, sy + y, riga);
            }
        }
    }
}

fn draw_skin(
    fr: &mut Frame,
    w: &World,
    c: &Camera,
    cache: &mut Cache,
    it: &SkinIt,
    t: f64,
    done: &[Drawn],
) -> Option<Drawn> {
    let o = &it.o;
    if o.hide {
        return None;
    }
    let (p, g) = (it.p, it.g);
    let s = o.s.unwrap_or(if o.big { lod2(p.s) } else { lod(p.s) });
    let (az, eq) = vista(c, it.x, it.y, it.z, it.hd + o.yaw);
    let f = o.fr.unwrap_or_else(|| fotogramma(o.skin, t, o.i));
    let spr = cache
        .sprite(o.skin, o.c, f, az, eq, s, w.sky, o.v)
        .or_else(|| cache.sprite("mono", o.c, f, az, eq, s, w.sky, o.v))?;
    let sh = (1.0 - (it.z - o.gz) / 120.0).max(0.25) * o.gsc;
    let (rx, ry) = (20.0 * s * sh, (4.5 * s * sh).max(1.0));
    match o.gon {
        Some((tag, k)) => {
            if let Some(gd) = done.iter().rev().find(|d| d.tag == tag) {
                let (gs, gx, gy) = (&gd.spr, gd.sx, gd.sy);
                let ok = |x: i64, y: i64| {
                    let (u, v) = (x - gx, y - gy);
                    u >= 0
                        && v >= 0
                        && (u as usize) < gs.w
                        && (v as usize) < gs.h
                        && gs.up[v as usize * gs.w + u as usize] == k + 1
                };
                fr.pell(g.x, g.y, rx, ry, NERO, 0.28 * o.a, Some(&ok));
            }
        }
        None => fr.pell(g.x, g.y, rx, ry, NERO, 0.28 * o.a, None),
    }
    let sx = round(p.x - spr.ox as f64) as i64;
    let sy = round(p.y - spr.oy as f64) as i64;
    fr.sprite(&spr, sx, sy, o.a);
    if o.shade > 0.0 {
        let k = rgb(0x15161a);
        fr.sprite_with(&spr, sx, sy, o.shade.min(1.0), |_| k);
    }
    Some(Drawn { tag: o.tag, spr, sx, sy, x: p.x, y: p.y, s, az: az.1, el: eq.1 })
}

fn board(fr: &mut Frame, sky: Sky, x: f64, y: f64, txt: &[&str], bg: u32, sc: i64) {
    let tw = txt.iter().map(|s| text_w(s, sc)).max().unwrap_or(0) + 4 * sc;
    let bh = txt.len() as i64 * 6 * sc + 2 * sc;
    let (X, Y) = (round(x - tw as f64 / 2.0) as i64, round(y - bh as f64) as i64);
    fr.rect(X - 1, Y - 1, tw + 2, bh + 2, tint(0xf4f6f8, sky));
    fr.rect(X, Y, tw, bh, tint(bg, sky));
    let white = tint(EM | 0xffffff, sky);
    for (i, s) in txt.iter().enumerate() {
        let dx = round((tw - 4 * sc - text_w(s, sc)) as f64 / 2.0) as i64;
        fr.text(s, X + 2 * sc + dx, Y + sc + i as i64 * 6 * sc, white, sc);
    }
}

/// Lo sprite di un modello solido (casa, lampione, …) e il pixel del suo angolo in alto a sinistra.
pub(crate) fn solid_sprite(
    w: &World,
    c: &Camera,
    cache: &mut Cache,
    i: u32,
    p: &Proj,
) -> Option<(Rc<Sprite>, i64, i64)> {
    let o = &w.props[i as usize];
    let Kind::Solid { id, c: col, v, rot } = &o.k else { return None };
    let s = lod(p.s);
    if s < 0.14 && *id == "lampione" {
        return None;
    }
    let az = qa(c.cam_az(o.x, o.y) - o.h - rot);
    let eq = qe(c.spr_e(o.x, o.y, 0.0));
    let v = (v & 255) | if w.night { 256 } else { 0 };
    let spr = cache.sprite(id, *col, 0, az, eq, s, w.sky, v)?;
    let (x, y) = (round(p.x - spr.ox as f64) as i64, round(p.y - spr.oy as f64) as i64);
    Some((spr, x, y))
}

fn draw_prop(fr: &mut Frame, w: &World, c: &Camera, cache: &mut Cache, i: u32, p: &Proj) {
    let o = &w.props[i as usize];
    let sky = w.sky;
    let ti = |c: u32| tint(c, sky);
    let r = |v: f64| round(v) as i64;
    match &o.k {
        Kind::Gen { g, hgt, u } => {
            let hp = r(hgt * p.s);
            if hp < 3 {
                return;
            }
            let u = u.unwrap_or(0xe53935);
            let pal = GenPal {
                k: ti(0x1d2a1a),
                l: ti(0x86c45a),
                m: ti(0x4f9a3f),
                d: ti(0x2f6b33),
                b: ti(0x7a5634),
                bd: ti(0x5a3e26),
                u: ti(u),
                // nei mockup «#fff» letto come 0x000fff: righe blu, l'aspetto approvato
                uw: ti(0x000fff),
            };
            let im = cache.gen(*g, hp, &pal, u, sky, i % crate::gen::VARIANTS);
            fr.pell(p.x, p.y, im.w as f64 * 0.35, (p.s * 3.0).max(1.0), NERO, 0.22, None);
            fr.img(&im.px, im.w, r(p.x - im.w as f64 / 2.0), r(p.y - im.h as f64 + 1.0));
        }
        Kind::Solid { .. } => {
            if let Some((spr, x, y)) = solid_sprite(w, c, cache, i, p) {
                fr.sprite(&spr, x, y, 1.0);
            }
        }
        Kind::Rail { z0, z1, z2, col, dk, post } => {
            let nx = w.t.pt(o.s + 20.0, o.d);
            let a0 = p;
            let (Some(a1), Some(b0), Some(b1), Some(c0)) =
                (c.proj(o.x, o.y, *z1), c.proj(nx.x, nx.y, *z0), c.proj(nx.x, nx.y, *z1), c.proj(o.x, o.y, *z0))
            else {
                return;
            };
            // segmento a cavallo del piano vicino
            if (b0.x - c0.x).hypot(b0.y - c0.y) > 30.0 * p.s.max(b0.s) + 12.0 {
                return;
            }
            if *post {
                let zt = match z2 {
                    Some(z) if *z != 0.0 => *z,
                    _ => z1 + 1.0,
                };
                if let Some(top) = c.proj(o.x, o.y, zt) {
                    fr.rect(r(a0.x), r(top.y), r(p.s * 1.6).max(1), r(a0.y - top.y).max(1), ti(*dk));
                }
            }
            fr.pfill(&[[c0.x, c0.y], [b0.x, b0.y], [b1.x, b1.y], [a1.x, a1.y]], ti(*col), 1.0, false);
            if p.s > 0.25 {
                fr.rect(r(c0.x.min(b0.x)), r(c0.y.min(b0.y)), r((b0.x - c0.x).abs()).max(1), 1, ti(*dk));
            }
        }
        Kind::Gantry { txt, col } => {
            let (l, rr) = (w.t.pt(o.s, -w.t.hw - 8.0), w.t.pt(o.s, w.t.hw + 8.0));
            let hh = 70.0;
            let (Some(pl), Some(pr), Some(plt), Some(prt)) =
                (c.proj(l.x, l.y, 0.0), c.proj(rr.x, rr.y, 0.0), c.proj(l.x, l.y, hh), c.proj(rr.x, rr.y, hh))
            else {
                return;
            };
            let pw = r(p.s * 3.0).max(1);
            let gr = ti(0x9aa1ad);
            fr.rect(r(pl.x), r(plt.y), pw, r(pl.y - plt.y), gr);
            fr.rect(r(pr.x), r(prt.y), pw, r(pr.y - prt.y), gr);
            let d = pw as f64 * 1.5;
            fr.pfill(
                &[[plt.x, plt.y], [prt.x, prt.y], [prt.x, prt.y + d], [plt.x, plt.y + d]],
                ti(0x7d8590),
                1.0,
                false,
            );
            let sc = if p.s > 0.9 { 2 } else { 1 };
            if let Some(m) = c.proj((l.x + rr.x) / 2.0, (l.y + rr.y) / 2.0, hh + 2.0) {
                if p.s > 0.22 {
                    let bg = EM | if *col == 0x15171c { 0x15171c } else { 0x1f7a45 };
                    board(fr, sky, m.x, m.y + 22.0 * p.s, txt, bg, sc);
                }
            }
        }
        Kind::Sign { txt, brown } => {
            let Some(top) = c.proj(o.x, o.y, 34.0) else { return };
            fr.rect(r(p.x), r(top.y), r(p.s * 1.5).max(1), r(p.y - top.y), ti(0x9aa1ad));
            if p.s > 0.2 {
                let bg = EM | if *brown { 0x7a4a2a } else { 0x1f56b3 };
                board(fr, sky, p.x, top.y + 2.0, txt, bg, if p.s > 1.1 { 2 } else { 1 });
            }
        }
    }
}
