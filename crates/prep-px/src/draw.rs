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
/// Le scale delle case e degli altri oggetti fermi.
const LODS: [f64; 13] = [1.25, 1.0, 0.84, 0.7, 0.58, 0.48, 0.4, 0.33, 0.27, 0.22, 0.18, 0.15, 0.12];
/// Le scale dei mezzi: gradini dell'8-12%, così chi si avvicina cresce senza scatti.
pub(crate) const PASSI: [f64; 22] = [
    1.25, 1.12, 1.0, 0.92, 0.84, 0.77, 0.7, 0.64, 0.58, 0.53, 0.48, 0.44, 0.4, 0.36, 0.33, 0.3, 0.27, 0.22, 0.18, 0.15,
    0.12, 0.1,
];
const LODS2: [f64; 32] = [
    2.6, 2.45, 2.3, 2.15, 2.0, 1.87, 1.75, 1.62, 1.5, 1.37, 1.25, 1.12, 1.0, 0.92, 0.84, 0.77, 0.7, 0.64, 0.58, 0.53,
    0.48, 0.44, 0.4, 0.36, 0.33, 0.3, 0.27, 0.22, 0.18, 0.15, 0.12, 0.1,
];
/// Da questa scala in su un mezzo è vicino: il suo sprite non aspetta mai.
const VICINO: f64 = 0.5;
/// Oltre questa fatica in un quadro (somma dei quadrati delle scale) le case aspettano.
const FATICA: f64 = 0.5;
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
    near(&PASSI, s)
}
/// Come [`lod`], ma anche più grande (podio, primi piani).
pub fn lod2(s: f64) -> f64 {
    near(&LODS2, s)
}
/// Azimut a passi di 7,5°: (passo, angolo).
pub(crate) fn qa(a: f64) -> (i32, f64) {
    let k = round(a.sin().atan2(a.cos()) / STEP);
    (k as i32, k * STEP)
}
/// Elevazione a passi di 0,07: (passo, angolo).
pub(crate) fn qe(e: f64) -> (i32, f64) {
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
/// Per quadro disegna al più `budget` sprite nuovi, prima i mezzi e poi gli oggetti (vedi
/// [`draw_all`]); oltre, riusa la variante pronta più vicina dello stesso modello (angolo,
/// elevazione, scala o fotogramma), riportata alla misura giusta. Un modello mai visto si disegna
/// sempre.
pub struct Cache {
    spr: HashMap<SKey, Ent<Sprite>>,
    /// le varianti pronte di ogni modello (stesso id, colore, variante, cielo)
    fam: HashMap<(&'static str, u32, u64, u8), Vec<SKey>>,
    /// varianti riportate a un'altra misura (da quale), finché servono
    adatti: HashMap<SKey, (SKey, Ent<Sprite>)>,
    gens: HashMap<(Gen, i64, u32, u8, u32), Ent<Img>>,
    sb: usize,
    ab: usize,
    gb: usize,
    tick: u64,
    misses: usize,
    /// quanto si è disegnato in questo quadro: la somma dei quadrati delle scale
    fatica: f64,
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
    // la posa conta quanto un passo e mezzo d'angolo: chi si accontenta continua a muoversi
    daz.min(48 - daz) * 2 + (a.e - k.e).abs() * 3 + (lod_i(a.s) - lod_i(k.s)).abs() * 4 + (a.f != k.f) as i32 * 3
}

/// Lo sprite portato alla scala giusta (`k` volte), a pixel interi.
fn misura(s: &Sprite, k: f64) -> Sprite {
    let l = |v: usize| (round(v as f64 * k) as usize).max(1);
    let (w, h) = (l(s.w), l(s.h));
    let da = |v: usize, n: usize, m: usize| (((v as f64 + 0.5) * m as f64 / n as f64) as usize).min(m - 1);
    let col: Vec<usize> = (0..w).map(|x| da(x, w, s.w)).collect();
    let (mut px, mut up) = (Vec::with_capacity(w * h), Vec::with_capacity(w * h));
    for y in 0..h {
        let r = da(y, h, s.h) * s.w;
        let (a, b) = (&s.px[r..r + s.w], &s.up[r..r + s.w]);
        px.extend(col.iter().map(|&i| a[i]));
        up.extend(col.iter().map(|&i| b[i]));
    }
    Sprite { w, h, ox: round(s.ox as f64 * k) as i32, oy: round(s.oy as f64 * k) as i32, px, up }
}

/// Lo sprite senza il vuoto attorno: il riquadro di `render` è fatto di sfere, larghe attorno a una
/// casa, e in memoria ne starebbero molte meno.
fn stretto(s: Sprite) -> Sprite {
    let (mut x0, mut x1, mut y0, mut y1) = (s.w, 0, s.h, 0);
    for (y, r) in s.px.chunks_exact(s.w.max(1)).enumerate() {
        let Some(a) = r.iter().position(|p| *p != 0) else { continue };
        let b = r.iter().rposition(|p| *p != 0).unwrap_or(a);
        (x0, x1, y0, y1) = (x0.min(a), x1.max(b + 1), y0.min(y), y + 1);
    }
    if x0 >= x1 {
        return s;
    }
    let (w, h) = (x1 - x0, y1 - y0);
    let (mut px, mut up) = (Vec::with_capacity(w * h), Vec::with_capacity(w * h));
    for y in y0..y1 {
        px.extend_from_slice(&s.px[y * s.w + x0..y * s.w + x1]);
        up.extend_from_slice(&s.up[y * s.w + x0..y * s.w + x1]);
    }
    Sprite { w, h, ox: s.ox - x0 as i32, oy: s.oy - y0 as i32, px, up }
}

fn sbytes(s: &Sprite) -> usize {
    s.px.len() * 6 + 96
}

impl Cache {
    pub fn new(budget: usize, max_bytes: usize) -> Cache {
        Cache {
            spr: HashMap::new(),
            fam: HashMap::new(),
            adatti: HashMap::new(),
            gens: HashMap::new(),
            sb: 0,
            ab: 0,
            gb: 0,
            tick: 0,
            misses: 0,
            fatica: 0.0,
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
        self.sb + self.ab + self.gb
    }

    /// Da chiamare all'inizio di ogni quadro.
    pub fn begin_frame(&mut self) {
        self.tick += 1;
        self.misses = 0;
        self.fatica = 0.0;
        self.rendered = 0;
        let m = self.max_bytes;
        // agli alberi e alle varianti adattate al più un quarto ciascuno; gli sprite hanno il resto
        trim(&mut self.gens, &mut self.gb, m / 4);
        let prima = self.tick - 1;
        self.adatti.retain(|_, (_, e)| e.used >= prima);
        self.ab = self.adatti.values().map(|(_, e)| e.bytes).sum();
        if self.ab > m / 4 {
            self.adatti.clear();
            self.ab = 0;
        }
        if trim(&mut self.spr, &mut self.sb, m - self.gb - self.ab) {
            let spr = &self.spr;
            self.fam.retain(|_, v| {
                v.retain(|k| spr.contains_key(k));
                !v.is_empty()
            });
        }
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
        // da disegnare comunque, anche a lavoro finito: chi sta sotto gli occhi
        subito: bool,
    ) -> Option<Rc<Sprite>> {
        let k = SKey { id, c, f, az: az.0, e: e.0, s: s.to_bits(), sky: sky_n(sky), v };
        // le pose di chi è vicino tornano a ogni giro dell'andatura: restano un secondo in più delle
        // case, che passano e non tornano
        let tick = self.tick + if subito { 30 } else { 0 };
        if let Some(en) = self.spr.get_mut(&k) {
            en.used = en.used.max(tick);
            return Some(en.v.clone());
        }
        let fk = (id, c, v, k.sky);
        if self.misses >= self.budget && !subito {
            if let Some(best) = self.fam.get(&fk).and_then(|vs| vs.iter().min_by_key(|x| dist(x, &k))) {
                let en = self.spr.get_mut(best).expect("famiglia allineata");
                en.used = en.used.max(tick);
                if best.s == k.s {
                    return Some(en.v.clone());
                }
                if let Some((_, a)) = self.adatti.get_mut(&k).filter(|(da, _)| da == best) {
                    a.used = tick;
                    return Some(a.v.clone());
                }
                let v = Rc::new(misura(&en.v, s / f64::from_bits(best.s)));
                let bytes = sbytes(&v);
                self.ab += bytes;
                self.adatti.insert(k, (*best, Ent { v: v.clone(), used: tick, bytes }));
                return Some(v);
            }
        }
        let m = model(id)?;
        self.misses += 1;
        self.fatica += s * s;
        self.rendered += 1;
        let sp = Rc::new(stretto(render(&m(c, f, v), az.1, e.1, s, sky)));
        let bytes = sbytes(&sp);
        self.sb += bytes;
        self.spr.insert(k, Ent { v: sp.clone(), used: tick, bytes });
        self.fam.entry(fk).or_default().push(k);
        Some(sp)
    }

    /// Quanto si vede male l'oggetto `k` con quello che c'è già, grande `s`: niente se è pronto (o
    /// se è mai visto: si disegna comunque). E se ingrandito così sarebbe tutto a quadrettoni.
    fn manca(&self, k: &SKey, s: f64) -> Option<(f64, bool)> {
        if self.spr.contains_key(k) {
            return None;
        }
        let x = self.fam.get(&(k.id, k.c, k.v, k.sky))?.iter().min_by_key(|x| dist(x, k))?;
        Some((dist(x, k) as f64 * s, lod_i(x.s) - lod_i(k.s) >= 3))
    }

    pub(crate) fn gen(&mut self, g: Gen, hp: i64, pal: &GenPal, u: u32, sky: Sky, var: u32) -> Rc<Img> {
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
    /// parte tolta a trama (0..1): il traffico davanti ai mezzi del gruppo si vede attraverso
    pub buca: f64,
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
            buca: 0.0,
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
    /// un pezzo di portale: palo destro, trave col cartello, palo sinistro
    Portale(u32, u8),
    Skin(Box<SkinIt>),
    /// l'eco di una skin: solo la sagoma, bordo e righe nei due colori
    Eco(Box<SkinIt>, [u32; 2]),
    Veste(Box<SkinIt>, crate::fx::Veste),
    Fx(Vec<Prim>),
    /// un pezzo che si disegna da sé (la strada vera, vedi [`crate::strada`])
    Pezzo(Rc<dyn Pezzo>),
}

/// Un pezzo di scena che si disegna da sé.
pub trait Pezzo: std::fmt::Debug {
    fn disegna(&self, fr: &mut Frame, c: &Camera, cache: &mut Cache, sky: Sky);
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
    /// Un pezzo che si disegna da sé, alla profondità `d`.
    pub fn pezzo(d: f64, p: Rc<dyn Pezzo>) -> Item {
        Item { d, what: What::Pezzo(p) }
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
                    Kind::Gen { .. } if p.s > 1.05 * c.misura => continue,
                    Kind::Solid { .. } if o.d < 0.0 && p.s > 1.15 * c.misura => continue,
                    _ => {}
                }
                if let Kind::Gantry { .. } = o.k {
                    // i pali ai due lati della strada: chi passa in mezzo sta fra l'uno e l'altro
                    let d = |lato: f64| {
                        let q = w_.t.pt(o.s, lato * (w_.t.hw + 8.0));
                        c.proj(q.x, q.y, 0.0).map_or(p.d, |p| p.d)
                    };
                    for (k, d) in [(0, d(-1.0)), (1, p.d), (2, d(1.0))] {
                        items.push(Item { d, what: What::Portale(i, k) });
                    }
                    continue;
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

/// Prepara gli sprite del quadro nell'ordine in cui contano, finché basta il lavoro (`budget`): i
/// mezzi dal più vicino, i loro echi, poi gli oggetti che ora si vedono peggio. Disegnando dal più
/// lontano, una fila di case lo finirebbe tutto prima di arrivare ai mezzi.
fn prepara(w: &World, c: &Camera, cache: &mut Cache, items: &[Item], t: f64) {
    for it in items.iter().rev() {
        if let What::Skin(s) | What::Veste(s, _) = &it.what {
            if !s.o.hide {
                skin_sprite(w, c, cache, s, t, true);
            }
        }
    }
    for it in items.iter().rev() {
        if let What::Eco(s, _) = &it.what {
            skin_sprite(w, c, cache, s, t, false);
        }
    }
    let mut case: Vec<((f64, bool), u32, Proj)> = vec![];
    for it in items.iter() {
        let What::Prop(i, p) = it.what else { continue };
        let Some(v) = solido(w, c, i, &p) else { continue };
        let k = SKey { id: v.0, c: v.1, f: 0, az: v.2 .0, e: v.3 .0, s: v.4.to_bits(), sky: sky_n(w.sky), v: v.5 };
        case.extend(cache.manca(&k, v.4).map(|m| (m, i, p)));
    }
    case.sort_by(|a, b| b.0 .1.cmp(&a.0 .1).then(b.0 .0.total_cmp(&a.0 .0)));
    // una casa vicina costa come dieci lontane: conta anche la grandezza
    for ((_, brutto), i, p) in &case {
        if cache.misses >= cache.budget || (cache.fatica >= FATICA && !brutto && cache.budget < usize::MAX) {
            break;
        }
        solid_sprite(w, c, cache, *i, p);
    }
    // il lavoro è già diviso: disegnando si usa quello che c'è
    if cache.budget < usize::MAX {
        cache.misses = cache.misses.max(cache.budget);
    }
}

/// Disegna tutto, dal più lontano. Restituisce le skin disegnate.
pub fn draw_all(fr: &mut Frame, w: &World, c: &Camera, cache: &mut Cache, items: &mut [Item], t: f64) -> Vec<Drawn> {
    items.sort_by(|a, b| b.d.total_cmp(&a.d));
    prepara(w, c, cache, items, t);
    let mut out: Vec<Drawn> = vec![];
    let velo = c.velo.as_ref().filter(|v| v.t.len() == fr.px.len());
    let mut prima: Vec<u32> = vec![];
    let mut d0 = 0.0;
    for (n, it) in items.iter().enumerate() {
        // dietro un dosso: si disegna e poi il terreno davanti torna al suo posto. Quelli quasi alla
        // stessa distanza insieme: copiare il quadro per ognuno costa
        let dosso = velo.filter(|v| it.d > v.da + 40.0);
        if dosso.is_some() && d0 == 0.0 {
            prima.clone_from(&fr.px);
            d0 = it.d;
        }
        match &it.what {
            What::Prop(i, p) => draw_prop(fr, w, c, cache, *i, p),
            What::Portale(i, k) => draw_portale(fr, w, c, *i, |q| q == *k),
            What::Skin(s) => {
                if let Some(d) = draw_skin(fr, w, c, cache, s, t, &out) {
                    out.push(d);
                }
            }
            What::Eco(s, col) => draw_eco(fr, w, c, cache, s, *col, t),
            What::Pezzo(p) => p.disegna(fr, c, cache, w.sky),
            What::Veste(s, v) => {
                if let Some((spr, sx, sy)) = dove(w, c, cache, s, t) {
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
        if let Some(v) = dosso {
            if items.get(n + 1).is_some_and(|q| q.d > v.da + 40.0 && q.d > d0 * 0.96) {
                continue;
            }
            d0 = 0.0;
            let lim = (it.d - 40.0 - it.d * 0.06) as f32;
            for ((p, q), t) in fr.px.iter_mut().zip(&prima).zip(&v.t) {
                if *t < lim {
                    *p = *q;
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

/// Come si vede la skin: fotogramma, azimut, elevazione, scala.
fn come(c: &Camera, it: &SkinIt, t: f64) -> (u32, (i32, f64), (i32, f64), f64) {
    let (o, p) = (&it.o, it.p);
    let s = o.s.unwrap_or(if o.big { lod2(p.s) } else { lod(p.s) });
    let (az, eq) = vista(c, it.x, it.y, it.z, it.hd + o.yaw);
    (o.fr.unwrap_or_else(|| fotogramma(o.skin, t, o.i)), az, eq, s)
}

/// Lo sprite della skin. Con `mezzo` chi è vicino ha sempre il suo, esatto: posa, lato e misura
/// sbagliati lì si vedono subito. Gli altri si adattano se il lavoro del quadro è finito.
fn skin_sprite(w: &World, c: &Camera, cache: &mut Cache, it: &SkinIt, t: f64, mezzo: bool) -> Option<Rc<Sprite>> {
    let o = &it.o;
    let (f, az, eq, s) = come(c, it, t);
    let subito = mezzo && s >= VICINO;
    cache
        .sprite(o.skin, o.c, f, az, eq, s, w.sky, o.v, subito)
        .or_else(|| cache.sprite("mono", o.c, f, az, eq, s, w.sky, o.v, subito))
        .map(|spr| pendi(c, it, spr))
}

/// In salita e in discesa il mezzo sta appoggiato alla strada: ogni colonna di pixel scorre di
/// quanto sale il terreno sotto di lei.
fn pendi(c: &Camera, it: &SkinIt, spr: Rc<Sprite>) -> Rc<Sprite> {
    if c.rilievo.is_none() || it.o.hide {
        return spr;
    }
    const L: f64 = 26.0;
    let qui = c.terra(it.x, it.y);
    let punta = |k: f64| {
        let (x, y) = (it.x + it.hd.cos() * L * k, it.y + it.hd.sin() * L * k);
        let (v, p) = (c.proj(x, y, 0.0)?, c.proj(x, y, qui - c.terra(x, y))?);
        Some((v.x, v.y - p.y, v.s))
    };
    let (Some(a), Some(b)) = (punta(-1.0), punta(1.0)) else { return spr };
    let dx = b.0 - a.0;
    // quasi di fronte o di spalle non si inclina, si vede solo più o meno muso
    let lato = (dx.abs() / (2.0 * L * a.2.max(b.2) * 0.5)).min(1.0);
    if lato < 0.15 {
        return spr;
    }
    let k = ((b.1 - a.1) / dx * lato).clamp(-0.24, 0.24);
    let di = |x: usize| round(k * (x as f64 + 0.5 - spr.ox as f64)) as i64;
    let (s0, s1) = (di(0), di(spr.w.max(1) - 1));
    if s0 == 0 && s1 == 0 || spr.w == 0 {
        return spr;
    }
    let (su, giu) = (s0.min(s1).min(0), s0.max(s1).max(0));
    let h = spr.h + (giu - su) as usize;
    let mut o =
        Sprite { w: spr.w, h, ox: spr.ox, oy: spr.oy - su as i32, px: vec![0; spr.w * h], up: vec![0; spr.w * h] };
    for x in 0..spr.w {
        let d = (di(x) - su) as usize;
        for y in 0..spr.h {
            o.px[(y + d) * spr.w + x] = spr.px[y * spr.w + x];
            o.up[(y + d) * spr.w + x] = spr.up[y * spr.w + x];
        }
    }
    Rc::new(o)
}

/// Lo sprite della skin e il suo angolo in alto a sinistra, senza disegnarlo.
fn dove(w: &World, c: &Camera, cache: &mut Cache, it: &SkinIt, t: f64) -> Option<(Rc<Sprite>, i64, i64)> {
    let spr = skin_sprite(w, c, cache, it, t, false)?;
    let (sx, sy) = (round(it.p.x - spr.ox as f64) as i64, round(it.p.y - spr.oy as f64) as i64);
    Some((spr, sx, sy))
}

fn draw_eco(fr: &mut Frame, w: &World, c: &Camera, cache: &mut Cache, it: &SkinIt, col: [u32; 2], t: f64) {
    let Some((spr, sx, sy)) = dove(w, c, cache, it, t) else { return };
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

/// L'ombra sotto un mezzo: l'ellisse della sua pianta, girata con lui. Il centro rispetto al punto
/// a terra e i due semiassi, sullo schermo.
fn ombra(skin: &str, az: f64, el: f64, s: f64) -> ([f64; 2], [[f64; 2]; 2]) {
    if !crate::models::SKINS.contains(&skin) {
        // attrezzi e aiutanti: quella di sempre
        return ([0.0; 2], [[20.0 * s, 0.0], [0.0, 4.5 * s]]);
    }
    // sotto il disco volante c'è il raggio: l'ombra ne esce, se no non si vede
    let s = if skin == "ufo" { s * 1.3 } else { s };
    let [l, b, x, y] = crate::models::pianta(skin);
    let ((sa, ca), se) = (az.sin_cos(), el.sin());
    let p = |x: f64, y: f64| [(y * ca - x * sa) * s, (x * ca + y * sa) * se * s];
    // (corpo e ruote stanno un po' dentro il riquadro; chi è piccolo ha comunque la sua ombra)
    (p(x, y), [p((l * 0.5).max(9.0), 0.0), p(0.0, (b * 0.52).max(7.0))])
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
    let (_, az, eq, s) = come(c, it, t);
    let spr = skin_sprite(w, c, cache, it, t, true)?;
    let sh = (1.0 - (it.z - o.gz) / 120.0).max(0.25) * o.gsc;
    let (q, u) = ombra(o.skin, az.1, eq.1, s * sh);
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
                fr.ombra(g.x + q[0], g.y + q[1], u, NERO, 0.28 * o.a, Some(&ok));
            }
        }
        None if !c.appoggia(g.x, g.y, g.d) => {}
        None => fr.ombra(g.x + q[0], g.y + q[1], u, NERO, 0.28 * o.a, None),
    }
    let sx = round(p.x - spr.ox as f64) as i64;
    let sy = round(p.y - spr.oy as f64) as i64;
    if o.buca > 0.0 {
        bucato(fr, &spr, sx, sy, o.buca);
        return None;
    }
    fr.sprite(&spr, sx, sy, o.a);
    if o.shade > 0.0 {
        let k = rgb(0x15161a);
        fr.sprite_with(&spr, sx, sy, o.shade.min(1.0), |_| k);
    }
    Some(Drawn { tag: o.tag, spr, sx, sy, x: p.x, y: p.y, s, az: az.1, el: eq.1 })
}

/// Lo sprite a trama ordinata: ne manca la parte `k`.
fn bucato(fr: &mut Frame, spr: &Sprite, sx: i64, sy: i64, k: f64) {
    const B4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    let n = (k.min(1.0) * 16.0).round() as u8;
    for y in 0..spr.h {
        for x in 0..spr.w {
            let (X, Y) = (sx + x as i64, sy + y as i64);
            if let Some(v) = spr.at(x, y) {
                if B4[(Y & 3) as usize][(X & 3) as usize] >= n {
                    fr.put(X, Y, rgb(v));
                }
            }
        }
    }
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

/// Come si vede l'oggetto solido `i`: modello, colore, azimut, elevazione, scala, variante. Niente
/// se non è un solido o se è troppo lontano.
#[allow(clippy::type_complexity)]
fn solido(w: &World, c: &Camera, i: u32, p: &Proj) -> Option<(&'static str, u32, (i32, f64), (i32, f64), f64, u64)> {
    let o = &w.props[i as usize];
    let Kind::Solid { id, c: col, v, rot } = &o.k else { return None };
    let s = near(&LODS, p.s);
    if s < 0.14 && *id == "lampione" {
        return None;
    }
    let az = qa(c.cam_az(o.x, o.y) - o.h - rot);
    let eq = qe(c.spr_e(o.x, o.y, 0.0));
    Some((id, *col, az, eq, s, (v & 255) | if w.night { 256 } else { 0 }))
}

/// Lo sprite di un modello solido (casa, lampione, …) e il pixel del suo angolo in alto a sinistra.
pub(crate) fn solid_sprite(
    w: &World,
    c: &Camera,
    cache: &mut Cache,
    i: u32,
    p: &Proj,
) -> Option<(Rc<Sprite>, i64, i64)> {
    let (id, col, az, eq, s, v) = solido(w, c, i, p)?;
    let spr = cache.sprite(id, col, 0, az, eq, s, w.sky, v, false)?;
    let (x, y) = (round(p.x - spr.ox as f64) as i64, round(p.y - spr.oy as f64) as i64);
    Some((spr, x, y))
}

/// Il portale `i`, solo i pezzi che dice `parte` (vedi [`What::Portale`]).
fn draw_portale(fr: &mut Frame, w: &World, c: &Camera, i: u32, parte: impl Fn(u8) -> bool) {
    let o = &w.props[i as usize];
    let Kind::Gantry { txt, col } = &o.k else { return };
    let Some(p) = c.proj(o.x, o.y, 0.0) else { return };
    let sky = w.sky;
    let ti = |c: u32| tint(c, sky);
    let r = |v: f64| round(v) as i64;
    let (l, rr) = (w.t.pt(o.s, -w.t.hw - 8.0), w.t.pt(o.s, w.t.hw + 8.0));
    let hh = 70.0;
    let (Some(pl), Some(pr), Some(plt), Some(prt)) =
        (c.proj(l.x, l.y, 0.0), c.proj(rr.x, rr.y, 0.0), c.proj(l.x, l.y, hh), c.proj(rr.x, rr.y, hh))
    else {
        return;
    };
    let pw = r(p.s * 3.0).max(1);
    let gr = ti(0x9aa1ad);
    if parte(0) {
        fr.rect(r(pl.x), r(plt.y), pw, r(pl.y - plt.y), gr);
    }
    if parte(2) {
        fr.rect(r(pr.x), r(prt.y), pw, r(pr.y - prt.y), gr);
    }
    if !parte(1) {
        return;
    }
    let d = pw as f64 * 1.5;
    fr.pfill(&[[plt.x, plt.y], [prt.x, prt.y], [prt.x, prt.y + d], [plt.x, plt.y + d]], ti(0x7d8590), 1.0, false);
    let sc = if p.s > 0.9 { 2 } else { 1 };
    if let Some(m) = c.proj((l.x + rr.x) / 2.0, (l.y + rr.y) / 2.0, hh + 2.0) {
        if p.s > 0.22 {
            let bg = EM | if *col == 0x15171c { 0x15171c } else { 0x1f7a45 };
            board(fr, sky, m.x, m.y + 22.0 * p.s, txt, bg, sc);
        }
    }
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
        Kind::Solid { id, rot, .. } => {
            if let Some((spr, x, y)) = solid_sprite(w, c, cache, i, p) {
                if *id == "lampione" && p.s < 0.8 {
                    // da lontano il palo è più sottile di un pixel e la lampada resterebbe per aria
                    let (sa, ca) = (o.h + rot).sin_cos();
                    let cima = c.proj(o.x, o.y, 56.0);
                    if let (Some(a), Some(b)) = (cima, c.proj(o.x + sa * 9.0, o.y - ca * 9.0, 58.0)) {
                        let k = ti(0x16191e);
                        fr.rect(r(p.x), r(a.y), 1, r(p.y - a.y).max(1), k);
                        fr.line(r(p.x) as f64, a.y, b.x, b.y, k, 1.0, false);
                    }
                }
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
        Kind::Gantry { .. } => draw_portale(fr, w, c, i, |_| true),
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

#[cfg(test)]
mod risparmio {
    //! Il quadro dell'app, con la cache dell'app: chi riceve lo sprite sbagliato quando il lavoro
    //! del quadro è finito.
    use super::*;
    use crate::fx::{self, FxCar};
    use crate::models::SKINS;
    use crate::scene::{AZ0, EL0};
    use crate::track::Env;

    #[derive(Default, Debug)]
    struct Conti {
        visti: usize,
        /// di scala diversa da quella voluta (o ridimensionati)
        scala: usize,
        /// di posa diversa, e da quanti quadri di fila al peggio
        posa: usize,
        fila: usize,
        /// girati di almeno 15 gradi in più o in meno
        girati: usize,
        /// il più storto, in passi da 7,5 gradi
        storto: i32,
    }

    struct Prova {
        env: Env,
        molt: f64,
        secondi: usize,
        mezzi: usize,
        /// il mezzo di ieri corre staccato dal proprio
        ieri: bool,
        /// prima si segue un altro, col proprio lontano
        cambio: bool,
    }

    /// (proprio, altri vicini, sprite nuovi a quadro, massimo nuovi in un quadro dopo il primo secondo)
    fn corri(p: &Prova) -> (Conti, Conti, f64, usize) {
        let (w, h) = (190usize, 120usize);
        let wd = World::new(p.env, Sky::Day);
        let mut ca = Cache::default();
        let mut fr = Frame::new(w, h);
        let mut conti = [Conti::default(), Conti::default()];
        let mut fila = vec![0usize; p.mezzi];
        let (mut nuovi, mut mas) = (0, 0);
        let q = p.secondi * 30;
        for j in 0..q {
            let t = 7.0 + j as f64 / 30.0;
            let s = 300.0 + wd.t.l * p.molt / 60.0 * t;
            // nel primo terzo si segue un altro, più avanti
            let altro = p.cambio && j < q / 3;
            let cs = s + if altro { 260.0 } else { 0.0 };
            let (me, look) = (wd.t.at(cs), wd.t.at(cs + 60.0));
            let f = (w as f64 * 0.95).min(h as f64 * 1.5);
            let cam = Camera::new(me.x, me.y, 14.0, look.h, f * 1.02, f, w, h, AZ0, EL0, 34.0, None);
            ca.begin_frame();
            let (mut it, mut fxc) = (vec![], vec![]);
            prop_items(&wd, &cam, &mut it, t);
            for i in 0..p.mezzi {
                let on = if i > 0 { (t * 0.13 + i as f64).sin() * 14.0 } else { 0.0 };
                let ds = [0.0, 30.0, -35.0, 60.0, -20.0, 95.0][i % 6] + on + (i / 6) as f64 * 40.0;
                let a = wd.t.pt(s + ds, [0.0, -1.0, 1.0][i % 3] * wd.t.hw * 0.55);
                let skin = SKINS[(i * 7 + 14) % SKINS.len()];
                let (c, sc, i, tag) =
                    (0xe53935 ^ (i as u32 * 0x1d3b57), (i == 0 && !altro).then_some(1.0), i as u32, i as u32 + 1);
                it.extend(skin_item(
                    &cam,
                    a.x,
                    a.y,
                    0.0,
                    a.h,
                    SkinOpt { skin, c, i, s: sc, big: true, tag, ..Default::default() },
                ));
                let tutti = fx::RITMO | fx::FOCUS | fx::TYRES | fx::PLAN | fx::GOLD | fx::DRAFT;
                fxc.push(FxCar {
                    tag,
                    skin,
                    i,
                    s: sc,
                    big: true,
                    x: a.x,
                    y: a.y,
                    h: a.h,
                    pos: s + ds,
                    c,
                    fx: tutti,
                    level: 1.0,
                    plan: 0.5,
                    seed: i,
                    ..Default::default()
                });
            }
            if p.ieri {
                let a = wd.t.pt(s + 330.0 + (t * 0.1).sin() * 200.0, wd.t.hw * 0.55);
                it.extend(skin_item(
                    &cam,
                    a.x,
                    a.y,
                    0.0,
                    a.h,
                    SkinOpt { skin: SKINS[14], c: 0xe53935, a: 0.45, ..Default::default() },
                ));
            }
            fx::items(&cam, &fxc, t, &mut it);
            let dr = draw_all(&mut fr, &wd, &cam, &mut ca, &mut it, t);
            nuovi += ca.rendered;
            if j >= 30 {
                mas = mas.max(ca.rendered);
            }
            for d in dr.iter().filter(|d| d.tag > 0) {
                let i = d.tag as usize - 1;
                // solo chi è nel quadro e da vicino, passato il primo secondo
                if altro || j < 30 || d.x < 0.0 || d.x > w as f64 || d.y < 0.0 || d.y > h as f64 || d.s < 0.5 {
                    continue;
                }
                let n = &mut conti[(i > 0) as usize];
                n.visti += 1;
                let Some(k) = ca.spr.iter().find(|(_, e)| Rc::ptr_eq(&e.v, &d.spr)).map(|(k, _)| *k) else {
                    n.scala += 1;
                    continue;
                };
                n.scala += (k.s != d.s.to_bits()) as usize;
                let g = (k.az - qa(d.az).0).rem_euclid(48);
                let g = g.min(48 - g);
                n.girati += (g >= 2) as usize;
                n.storto = n.storto.max(g);
                if k.f == fotogramma(SKINS[(i * 7 + 14) % SKINS.len()], t, i as u32) {
                    fila[i] = 0;
                } else {
                    n.posa += 1;
                    fila[i] += 1;
                    n.fila = n.fila.max(fila[i]);
                }
            }
        }
        let [a, b] = conti;
        (a, b, nuovi as f64 / q as f64, mas)
    }

    /// Riusata per un'altra distanza, una variante prende la misura giusta e resta appoggiata.
    #[test]
    fn chi_si_accontenta_ha_la_misura_giusta() {
        for skin in ["mono", "mucca", "ufo"] {
            let mut ca = Cache::new(0, 12 << 20);
            let giusto = Cache::exact().sprite(skin, 1, 0, (0, 0.0), (4, 0.28), 1.0, Sky::Day, 0, true).unwrap();
            // c'è solo il mezzo lontano, disegnato prima
            ca.sprite(skin, 1, 0, (0, 0.0), (4, 0.28), 0.48, Sky::Day, 0, false).unwrap();
            let v = ca.sprite(skin, 1, 0, (0, 0.0), (4, 0.28), 1.0, Sky::Day, 0, false).unwrap();
            // (a meno di un pixel per lato di quello piccolo, che qui ne vale due)
            for (a, b) in [(v.w, giusto.w), (v.h, giusto.h), (v.oy as usize, giusto.oy as usize)] {
                assert!(a.abs_diff(b) <= 5, "{skin}: {a} invece di {b}");
            }
            // la seconda volta è già pronta
            assert!(Rc::ptr_eq(&v, &ca.sprite(skin, 1, 0, (0, 0.0), (4, 0.28), 1.0, Sky::Day, 0, false).unwrap()));
        }
    }

    /// Chi passa fra la cinepresa e il mezzo seguito cresce come deve, finché si vede.
    #[test]
    fn chi_passa_davanti_ha_la_sua_grandezza() {
        let mut peggio = [0.0f64; 2];
        for (w, h) in [(190usize, 120usize), (150, 300), (320, 143)] {
            let wd = World::new(Env::Autostrada, Sky::Day);
            let a = wd.t.at(900.0);
            let f = (w as f64 * 0.95).min(h as f64 * 1.5);
            let cam = Camera::new(a.x, a.y, 14.0, a.h, f * 1.02, f, w, h, AZ0, EL0, 34.0, None);
            for ds in -300..300 {
                for d in [-1.0, 0.0, 1.0] {
                    let q = wd.t.pt(900.0 + ds as f64, d * wd.t.hw * 0.55);
                    let Some(p) = cam.proj(q.x, q.y, 0.0) else { continue };
                    if p.x > 0.0 && p.x < w as f64 && p.y > 0.0 && p.y < h as f64 && p.s >= 0.5 {
                        for (k, s) in [lod(p.s), lod2(p.s)].into_iter().enumerate() {
                            peggio[k] = peggio[k].max((p.s / s - 1.0).abs());
                        }
                    }
                }
            }
        }
        println!("errore al peggio: {:.0}% con lod, {:.0}% con lod2", peggio[0] * 100.0, peggio[1] * 100.0);
        assert!(peggio[0] > 0.5 && peggio[1] < 0.13, "{peggio:?}");
    }

    /// Tutti gli ambienti, i moltiplicatori e le compagnie: il proprio mezzo e quelli vicini hanno
    /// sempre la loro scala, il loro angolo e la loro posa.
    #[test]
    fn i_mezzi_vicini_sono_sempre_giusti() {
        let mut male = vec![];
        for env in Env::ALL {
            // il centro è il più pesante: solo case, ognuna diversa
            let tutte = [(6, 4.5, true, true), (12, 3.5, true, false), (3, 3.5, false, true), (1, 1.0, true, false)];
            for &(mezzi, molt, ieri, cambio) in &tutte[..if env == Env::Centro { 4 } else { 2 }] {
                let (io, altri, nuovi, mas) = corri(&Prova { env, molt, secondi: 12, mezzi, ieri, cambio });
                println!("{} {mezzi} x{molt}: {nuovi:.1} nuovi, al più {mas} | {io:?} | {altri:?}", env.name());
                assert!(io.visti > 200);
                assert!(nuovi < 9.0, "{} {mezzi}: {nuovi} sprite nuovi a quadro", env.name());
                if [&io, &altri].iter().any(|c| c.scala + c.posa + c.girati > 0) {
                    male.push(format!("{} {mezzi}", env.name()));
                }
            }
        }
        assert!(male.is_empty(), "{male:?}");
    }
}
