//! La strada vera dello «study day»: si disegna dal file del tratto (forma, pezzi, limiti,
//! negozi, colori del posto), nello stile della gara a pixel e con gli stessi mezzi.
//!
//! Uso: [`Strada::new`] una volta, poi a ogni quadro [`Strada::passo`] (tempo e posizione) e
//! [`Strada::quadro`]. Le posizioni sono metri dalla partenza.
#![allow(clippy::too_many_arguments)]

pub mod arrivo;
pub mod branco;
pub mod carta;
pub mod cartelli;
pub mod colori;
pub mod compagni;
pub mod costa;
pub mod cruscotto;
pub mod dati;
pub mod geo;
pub mod incroci;
pub mod insegne;
pub mod json;
pub mod muri;
mod occhi;
pub mod palazzi;
mod raccordi;
pub mod rilievo;
mod ritorno;
pub mod sezione;
pub mod strutture;
pub mod suolo;
pub mod testo;
mod traffico;
mod vita;

use crate::canvas::Frame;
use crate::draw::{draw_all, skin_item, Cache, Drawn, Item, Pezzo, SkinOpt};
use crate::fx;
use crate::gen::GenPal;
use crate::js::{hash, round};
use crate::scene::{tint, Camera, World, AZ0, EL0};
use crate::sol::{Sky, PI, V3};
use crate::sosta::{sosta_lato, sosta_mezzo, Fermo, Sosta};
use crate::track::{Env, Gen, PropGrid, Track};
use cartelli::{Cartello, Tipo, BLU, MARRONE, VERDE};
use colori::{Stagione, Tavolozza, Terreno};
use dati::{Scena, Tratto, Via};
use geo::{Geo, U};
use incroci::Incroci;
use palazzi::{Facciata, Palazzo};
use rilievo::{Profilo, Rilievo};
use sezione::Sez;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use strutture::{parete2, Cassa, Muro, Trama};

/// Da dove si guarda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Modo {
    /// di tre quarti, come «Segui» nelle gare
    Segui,
    /// dagli occhi di chi guida
    Prima,
    /// dall'alto, dietro ai mezzi
    Alto,
}

/// Un mezzo del gruppo.
#[derive(Clone, Debug)]
pub struct Mezzo {
    pub skin: &'static str,
    pub c: u32,
    /// abiti (variante del modello)
    pub v: u64,
    /// metri dalla partenza
    pub m: f64,
    /// 0..2: in che fila sta, finché non si chiama [`Strada::corri`]
    pub fila: usize,
    pub me: bool,
    pub tag: u32,
    /// effetti accesi, come in [`crate::fx::FxCar`] (già filtrati con [`crate::fx::gate`])
    pub fx: u32,
    pub zap: bool,
    pub chute: bool,
    pub level: f64,
    pub plan: f64,
    /// in pausa: secondi dall'inizio della sosta e, se è ripartito, dalla ripartenza
    pub sosta: Option<(f64, Option<f64>)>,
}

impl Default for Mezzo {
    fn default() -> Self {
        Mezzo {
            skin: "mono",
            c: 0xe53935,
            v: 0,
            m: 0.0,
            fila: 1,
            me: false,
            tag: 0,
            fx: 0,
            zap: false,
            chute: false,
            level: 0.0,
            plan: 0.0,
            sosta: None,
        }
    }
}

/// Un cartello o un pezzo d'arredo fermo, già al suo posto.
struct Posto {
    s: f64,
    d: f64,
    z: f64,
    t: Tipo,
}

/// Una costruzione fatta di scatole.
struct Opera {
    s: f64,
    pezzi: Vec<Rc<Cassa>>,
}

pub struct Strada {
    pub t: Tratto,
    pub geo: Geo,
    pub sky: Sky,
    /// colori presi dal satellite (dove ci sono) o quelli generici della stagione
    pub satellite: bool,
    /// unità per metro del file (la linea lisciata è un filo più corta)
    um: f64,
    sez: Vec<Sez>,
    /// per ogni campione della linea: il pezzo di strada e il fondo a sinistra e a destra
    di: Vec<u16>,
    /// per ogni campione la sezione: quella del pezzo, o una dei raccordi fra un pezzo e l'altro
    zi: Vec<u32>,
    /// le autostrade che proseguono accanto alle rampe
    code: Vec<raccordi::Coda>,
    /// per ogni campione: si è fra palazzi fitti, dove fra una casa e l'altra non c'è il prato
    citta: Vec<bool>,
    /// i fiumi sotto i ponti: dove passano e mezza larghezza
    fiumi: Vec<[f64; 2]>,
    fsx: Vec<u16>,
    fdx: Vec<u16>,
    segni: Vec<u8>,
    tav: Vec<Tavolozza>,
    generica: Tavolozza,
    pub palazzi: Vec<Palazzo>,
    vicini: Vec<[bool; 2]>,
    posti: Vec<Posto>,
    opere: Vec<Opera>,
    /// progressive (metri) degli autovelox
    pub velox: Vec<f64>,
    /// mondo vuoto: serve solo a dare la luce al disegno dei mezzi
    world: World,
    traffico: traffico::Traffico,
    pub branco: branco::Branco,
    /// fin dove si può andare a destra e a sinistra, per campione
    limiti: Vec<[f32; 2]>,
    /// sabbia e acqua a destra e a sinistra, per campione
    riva: Vec<[f32; 4]>,
    /// tavolini, bici legate, auto in sosta…
    arredi: Vec<vita::Arredo>,
    /// ombra dei palazzi per terra, per campione: da dove a dove
    ombre: Vec<[f32; 2]>,
    /// segni grandi sull'asfalto, e per campione quale (l'ultimo di quelli allo stesso posto)
    scritte: Vec<vita::Scritta>,
    dove: Vec<u16>,
    /// soste in corso: dove (unità lungo la strada, di lato)
    piazzole: Vec<(f64, f64)>,
    /// da che lato sta la cinepresa: -1 = a destra (come nelle gare), 1 = a sinistra
    lato: f64,
    lato_vuole: f64,
    lato_da: f64,
    cam_h: Option<f64>,
    cam_d: Option<f64>,
    /// le salite: il profilo e il terreno attorno a chi guarda
    pub profilo: Profilo,
    rilievo: RefCell<Option<Arc<Rilievo>>>,
    /// lo sguardo segue la salita con calma
    testa: Option<f64>,
    /// strade laterali e rotonde
    incroci: Incroci,
    /// come si mostrano i negozi: 0 solo la scritta sul cruscotto, 1 oggetti appesi, 2 segnaposto, 3 raccolta
    pub negozi: u8,
    /// strada senza traffico e senza passanti (all'arrivo)
    pub vuota: bool,
    /// quanto l'inquadratura si apre sul mare: da -1 (a destra) a 1 (a sinistra)
    apre: Option<f64>,
    s: f64,
    dt: f64,
    cockpit: crate::intro::Cockpit,
}

fn mondo(sky: Sky) -> World {
    let pts: Vec<[f64; 2]> =
        (0..8).map(|i| (i as f64 / 4.0 * PI).sin_cos()).map(|(a, b)| [a * 60.0, b * 60.0]).collect();
    World {
        env: Env::Natura,
        sky,
        night: sky == Sky::Night,
        t: Track::from_loop(&pts, 10.0),
        props: vec![],
        grid: PropGrid::new(&[]),
        traffic: vec![],
    }
}

/// Da dietro l'inquadratura sale un po': più case e cielo, meno asfalto vuoto davanti.
const ALZA: f64 = -0.07;

/// I fiumi segnati sulla mappa che passano sotto un ponte; quanto sono larghi lo dice il ponte.
fn fiumi(t: &Tratto, um: f64) -> Vec<[f64; 2]> {
    let mut o = vec![];
    for q in t.segnali.iter().filter(|q| q.k == "fiume") {
        let Some(k) = t.pezzi.iter().position(|p| p.ponte && q.s > p.da - 30.0 && q.s < p.a + 30.0) else { continue };
        // un ponte può essere fatto di più pezzi
        let da = t.pezzi[..k].iter().rev().take_while(|p| p.ponte).last().map_or(t.pezzi[k].da, |p| p.da);
        let a = t.pezzi[k..].iter().take_while(|p| p.ponte).last().map_or(t.pezzi[k].a, |p| p.a);
        let w = ((a - da) * 0.34).min(14.0 + (a - da) * 0.065);
        o.push([q.s.clamp(da + w * 1.3, (a - w * 1.3).max(da + w * 1.3)) * um, w * um]);
    }
    o
}

impl Strada {
    pub fn new(t: Tratto, sky: Sky, stagione: Stagione) -> Strada {
        // la linea si liscia molto dove si corre, poco in città
        let geo = Geo::new(&t.linea, |m| match t.pezzo(m).scena {
            Scena::Autostrada | Scena::Superstrada => 24.0,
            Scena::Svincolo | Scena::Statale => 14.0,
            _ => 6.0,
        });
        let um = geo.l / t.m;
        let mut sez: Vec<Sez> = t.pezzi.iter().map(Sez::new).collect();
        let n = geo.n();
        let metro = |i: usize| i as f64 * geo::PS / um;
        let mut di = Vec::with_capacity(n);
        let mut k = 0;
        for i in 0..n {
            while k + 1 < t.pezzi.len() && metro(i) >= t.pezzi[k].a {
                k += 1;
            }
            di.push(k as u16);
        }
        let code = raccordi::code(&t, &geo, um, &sez);
        let zi = raccordi::raccorda(&t, &di, um, &mut sez, &code);
        let citta = palazzi::fitti(&t, di.len(), um);
        let fiumi = fiumi(&t, um);
        let nessuno = u16::MAX;
        let lato = |sin: bool| {
            let mut v = vec![nessuno; n];
            for (k, f) in t.fondi.iter().enumerate().filter(|(_, f)| f.sinistra == sin) {
                let (a, b) = ((f.da * um / geo::PS) as usize, (f.a * um / geo::PS) as usize + 1);
                let (lo, hi) = (a.min(n), b.min(n));
                if lo < hi {
                    v[lo..hi].fill(k as u16);
                }
            }
            v
        };
        let (fsx, fdx) = (lato(true), lato(false));
        let tav = t.fondi.iter().map(|f| Tavolozza::satellite(&f.colori, f.ter, stagione)).collect();
        let mut segni = vec![0u8; n];
        let laterali = Incroci::nuovi(&t, &geo, um);
        for q in &t.segnali {
            let i = (q.s * um / geo::PS).round() as usize;
            let veloce = t.pezzo(q.s).scena.veloce();
            match q.k.as_str() {
                "strisce" if !veloce && i + 1 < n && geo.curva(q.s * um).abs() < 0.0035 => {
                    segni[i] |= suolo::ZEBRA;
                    segni[i + 1] |= suolo::ZEBRA;
                }
                "semaforo" | "stop" if !veloce && i > 1 && i < n => {
                    // ci si ferma prima della strada che attraversa, e in città prima delle strisce
                    let s = q.s * um - laterali.arretra(q.s * um);
                    let i = ((s / geo::PS).round().max(0.0) as usize).min(n - 1);
                    if i > 2 && q.k == "semaforo" && t.pezzo(q.s).scena.urbana() && geo.curva(s).abs() < 0.0035 {
                        segni[i] |= suolo::ZEBRA;
                        segni[i - 1] |= suolo::ZEBRA;
                        segni[i - 3] |= suolo::ARRESTO;
                    } else {
                        segni[i] |= suolo::ARRESTO;
                    }
                }
                _ => {}
            }
        }
        for s in laterali.strisce(&t, um) {
            let i = (s / geo::PS) as usize;
            let libero = i > 20 && i + 20 < n && segni[i - 20..i + 20].iter().all(|q| *q == 0);
            if libero && geo.curva(s).abs() < 0.0035 {
                segni[i] |= suolo::ZEBRA;
                segni[i - 1] |= suolo::ZEBRA;
            }
        }
        let bordo = |s: f64, sin: bool| {
            let z = &sez[zi[((s / geo::PS).max(0.0) as usize).min(n - 1)] as usize];
            if sin {
                z.sx
            } else {
                z.dx
            }
        };
        let mut palazzi = palazzi::costruisci(&t, um, bordo);
        // niente case sulle rotonde, né in mezzo alle strade laterali più in là della prima fila
        palazzi.retain(|p| {
            let sg = if p.sinistra { 1.0 } else { -1.0 };
            [p.s0, (p.s0 + p.s1) / 2.0, p.s1].iter().all(|&s| {
                let i = ((s / geo::PS).max(0.0) as usize).min(n - 1);
                [0.0, 60.0].iter().all(|q| {
                    let a = geo.pt(s, sg * (p.d + q));
                    !laterali.sul_giro(i, &a) && (p.d < 30.0 * U || laterali.libero(i, a.x, a.y, p.sinistra, -10.0))
                })
            })
        });
        let vicini = (0..palazzi.len())
            .map(|i| {
                let p = &palazzi[i];
                let tocca = |q: &Palazzo, a: f64, b: f64| {
                    q.sinistra == p.sinistra && (a - b).abs() < 8.0 && (q.d - p.d).abs() < 26.0 && q.h > p.h - 9.0
                };
                let prima = palazzi[..i].iter().rev().take(14).any(|q| tocca(q, q.s1, p.s0));
                let dopo = palazzi[i + 1..].iter().take(14).any(|q| tocca(q, q.s0, p.s1));
                if p.sinistra {
                    [prima, dopo]
                } else {
                    [dopo, prima]
                }
            })
            .collect();
        let mut st = Strada {
            generica: Tavolozza::stagione(stagione),
            world: mondo(sky),
            satellite: true,
            traffico: Default::default(),
            branco: Default::default(),
            limiti: vec![],
            riva: vec![],
            arredi: vec![],
            ombre: vec![],
            scritte: vec![],
            dove: vec![],
            piazzole: vec![],
            lato: -1.0,
            lato_vuole: -1.0,
            lato_da: 0.0,
            cam_h: None,
            cam_d: None,
            apre: None,
            profilo: Profilo::nuovo(&t),
            incroci: laterali,
            rilievo: Default::default(),
            testa: None,
            negozi: 1,
            vuota: false,
            s: 0.0,
            dt: 0.0,
            cockpit: Default::default(),
            posti: vec![],
            opere: vec![],
            velox: vec![],
            t,
            geo,
            sky,
            um,
            sez,
            di,
            zi,
            code,
            citta,
            fiumi,
            fsx,
            fdx,
            segni,
            tav,
            palazzi,
            vicini,
        };
        st.riva = st.rive();
        st.arreda();
        st.arredi = st.popola(&st.muri_veri());
        st.limiti = st.spazio();
        st.ombre = st.ombre_case();
        st.scritte = st.scrivi_a_terra();
        st.dove = vec![u16::MAX; st.di.len()];
        for (k, q) in st.scritte.iter().enumerate() {
            let (a, b) = (st.camp(q.s), st.camp(q.s + 60.0));
            st.dove[a..=b].fill(k.min(65534) as u16);
        }
        st
    }

    /// Cambia la luce senza rifare la strada.
    pub fn cielo(&mut self, sky: Sky) {
        self.sky = sky;
        self.world.sky = sky;
        self.world.night = sky == Sky::Night;
    }

    /// Quanto è larga la strada che si può usare, campione per campione: l'asfalto fuori città, il
    /// lastricato fino a due passi dai muri in centro (le piazze restano larghe).
    fn spazio(&self) -> Vec<[f32; 2]> {
        let n = self.di.len();
        let mut muro: Vec<[f64; 2]> = self.muri_veri().iter().map(|q| q.map(f64::from)).collect();
        // tavolini, bici e panchine stringono la via
        for a in self.arredi.iter().filter(|a| a.mezzo.0 > 0.0) {
            for q in &mut muro[self.camp(a.s - a.mezzo.1 - 8.0)..=self.camp(a.s + a.mezzo.1 + 8.0)] {
                let q = &mut q[(a.d > 0.0) as usize];
                *q = q.min(a.d.abs() - a.mezzo.0 + 8.0);
            }
        }
        let caselli: Vec<f64> = self.t.segnali.iter().filter(|q| q.k == "casello").map(|q| self.u(q.s)).collect();
        let v: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let (p, z) = (&self.t.pezzi[self.di[i] as usize], &self.sez[self.zi[i] as usize]);
                let s = i as f64 * geo::PS;
                if caselli.iter().any(|c| (c - s).abs() < 110.0) {
                    // fra una cabina e l'altra
                    return [-80.0, 36.0];
                }
                if p.scena == Scena::Centro && !p.ponte && !p.galleria && self.incroci.giro(i).is_none() {
                    let l = |sin: bool, b: f64| (muro[i][sin as usize] - 11.0).clamp(b, b + 84.0);
                    return [-l(false, z.dx), l(true, z.sx)];
                }
                // dove l'asfalto è stretto si sale sul ciglio: due mezzi devono poter stare affiancati
                let c = if p.galleria { 35.0 } else { 38.0 };
                [-z.dx.max(c), z.sx.max(c)]
            })
            .collect();
        // il più stretto nei dintorni, poi smussato: nessuno sbatte contro uno spigolo
        let r = 6usize;
        let stretto: Vec<[f64; 2]> = (0..n)
            .map(|i| {
                let w = &v[i.saturating_sub(r)..(i + r + 1).min(n)];
                [w.iter().map(|q| q[0]).fold(f64::MIN, f64::max), w.iter().map(|q| q[1]).fold(f64::MAX, f64::min)]
            })
            .collect();
        (0..n)
            .map(|i| {
                let w = &stretto[i.saturating_sub(r)..(i + r + 1).min(n)];
                [0, 1].map(|k| (w.iter().map(|q| q[k]).sum::<f64>() / w.len() as f64) as f32)
            })
            .collect()
    }

    /// Fin dove si può andare a destra (negativo) e a sinistra della linea.
    pub fn margini(&self, s: f64) -> (f64, f64) {
        let [a, b] = self.limiti[self.camp(s)];
        (a as f64, b as f64)
    }

    /// Dove ci si ferma: piazzola oltre il ciglio fuori città, baia nel marciapiede in città, lungo il
    /// muro in centro, in corsia di emergenza su ponti e gallerie.
    pub fn piazzola_d(&self, s: f64) -> f64 {
        let (p, z) = (self.pezzo_u(s), self.sez_u(s));
        if p.scena == Scena::Centro {
            self.margini(s).0 + 14.0
        } else if p.ponte || p.galleria {
            -(z.dx - 14.0)
        } else if p.scena.urbana() {
            -(z.dx + 15.0)
        } else {
            -(z.dx + 24.0)
        }
    }

    /// In (s, d) non passa una strada laterale né c'è una rotonda.
    pub(super) fn libero(&self, s: f64, d: f64, m: f64) -> bool {
        let (i, a) = (self.camp(s), self.geo.pt(s, d));
        !self.accanto(i).is_some_and(|q| q.sopra(d, m.min(40.0))) && self.incroci.libero(i, a.x, a.y, d > 0.0, m)
    }

    /// C'è una sosta in corso vicino a `s`? (niente guardrail, alberi e cartelli lì a destra)
    fn in_piazzola(&self, s: f64, d: f64, ampio: f64) -> bool {
        d < 0.0 && self.piazzole.iter().any(|q| (q.0 - s).abs() < ampio)
    }

    /// Le posizioni del gruppo di questo quadro: corsie, sorpassi, distanze. Dopo
    /// [`Strada::passo`], prima di [`Strada::cinepresa`].
    pub fn corri(&mut self, gruppo: &[Mezzo], dt: f64) {
        let dati: Vec<branco::Dato> = gruppo
            .iter()
            .map(|m| {
                let (lungo, largo) = crate::models::ingombro(m.skin);
                branco::Dato {
                    tag: m.tag,
                    me: m.me,
                    lungo,
                    largo,
                    s: self.u(m.m),
                    fermo: m.sosta.is_some_and(|q| q.1.is_none()),
                }
            })
            .filter(|d| (d.s - self.s).abs() < 6000.0)
            .collect();
        let mut b = std::mem::take(&mut self.branco);
        b.passo(self, &dati, dt);
        let mut tr = std::mem::take(&mut self.traffico);
        tr.lascia(self, &b, dt);
        self.traffico = tr;
        self.piazzole = b.v.iter().filter(|c| c.fermo).map(|c| c.posto).collect();
        // chi riparte ha ancora la piazzola attorno
        for m in gruppo.iter().filter(|m| m.sosta.is_some_and(|q| q.1.is_some())) {
            self.piazzole.extend(b.di(m.tag).map(|c| c.posto));
        }
        self.branco = b;
    }

    /// Le altre macchine: numero, posizione, di lato, lunghezza, larghezza, velocità.
    pub fn macchine(&self) -> Vec<(u32, f64, f64, f64, f64, f64)> {
        self.traffico.tutte()
    }

    /// Metri → unità del mondo.
    pub fn u(&self, m: f64) -> f64 {
        m * self.um
    }

    /// Il terreno attorno al punto `s` (unità), se la strada ha le sue quote.
    pub(crate) fn rilievo_a(&self, s: f64) -> Option<Arc<Rilievo>> {
        if self.profilo.piatto() {
            return None;
        }
        let a = self.geo.at(s);
        let mut r = self.rilievo.borrow_mut();
        if !r.as_ref().is_some_and(|r| r.vale(a.x, a.y)) {
            let mare = |x: f64, y: f64| self.t.acque.first().and_then(|q| q.a(x / U, y / U)).map(|q| q.0);
            // lontano dalla costa l'acqua è un fiume o un lago: sta dove sta la strada
            let costa = self.riva_i(self.camp(s), true).1 < 1e8 || self.riva_i(self.camp(s), false).1 < 1e8;
            let q =
                Rilievo::nuovo(
                    &self.profilo,
                    &self.geo,
                    self.um,
                    s,
                    a.x,
                    a.y,
                    |x, y| if costa { mare(x, y) } else { None },
                );
            *r = Some(Arc::new(q));
        }
        r.clone()
    }

    /// Quanto sale la strada in quel punto, come si vede (0,08 = 8%).
    pub(crate) fn sale(&self, s: f64) -> f64 {
        (self.profilo.z((s + 90.0) / self.um) - self.profilo.z((s - 90.0) / self.um)) / 180.0
    }

    fn camp(&self, s: f64) -> usize {
        ((s / geo::PS).max(0.0) as usize).min(self.di.len() - 1)
    }
    pub(crate) fn pezzo_u(&self, s: f64) -> &dati::Pezzo {
        &self.t.pezzi[self.di[self.camp(s)] as usize]
    }
    fn sez_u(&self, s: f64) -> &Sez {
        &self.sez[self.zi[self.camp(s)] as usize]
    }
    /// Il fondo al campione `i`: indice (per la tavolozza) e terreno.
    pub(crate) fn fondo_i(&self, i: usize, sinistra: bool) -> (usize, Terreno) {
        let k = if sinistra { self.fsx[i] } else { self.fdx[i] } as usize;
        match self.t.fondi.get(k) {
            Some(f) => (k, f.ter),
            None => (
                usize::MAX,
                if self.t.pezzi[self.di[i] as usize].scena.urbana() { Terreno::Paese } else { Terreno::Campi },
            ),
        }
    }
    pub(crate) fn fondo(&self, s: f64, sinistra: bool) -> (usize, Terreno) {
        self.fondo_i(self.camp(s), sinistra)
    }
    pub(crate) fn tavolozza(&self, f: usize) -> &Tavolozza {
        if self.satellite {
            self.tav.get(f).unwrap_or(&self.generica)
        } else {
            &self.generica
        }
    }

    /// Mette al loro posto segnali, cartelli e costruzioni, una volta sola.
    fn arreda(&mut self) {
        let mut posti: Vec<Posto> = vec![];
        let mut opere: Vec<Opera> = vec![];
        let tav = |righe: Vec<String>, fondo: u32, lettere: u32, su: f64| Tipo::Tavola { righe, fondo, lettere, su };
        const W: u32 = 0xf8f7f0;
        // il cartello di dove comincia una salita o una discesa seria
        let mut m = 0.0;
        while m < self.t.m && !self.profilo.piatto() {
            let media = (self.profilo.quota(m + 260.0) - self.profilo.quota(m)) / 260.0;
            let p = self.t.pezzo(m);
            if media.abs() > 0.065 && self.profilo.pendenza(m + 30.0).abs() > 0.05 && !p.galleria && !p.ponte {
                let (s, z) = (self.u(m), self.sez_u(self.u(m)));
                let t = Tipo::Pendenza((media * 100.0).round() as i32);
                posti.push(Posto { s, d: z.sx + 14.0, z: 0.0, t: t.clone() });
                posti.push(Posto { s, d: -z.dx - 16.0, z: 0.0, t });
                m += 1500.0;
            }
            m += 20.0;
        }
        for q in &self.t.segnali {
            let s = self.u(q.s);
            let p = self.pezzo_u(s);
            if p.galleria && q.k != "limite" {
                continue;
            }
            let z = self.sez_u(s);
            let veloce = p.scena.veloce();
            // in città i cartelli stanno sul marciapiede, fuori oltre il ciglio
            let (l, r) = (if veloce { z.sx + 15.0 } else { z.sx + 14.0 }, -z.dx - 16.0);
            let metti = |posti: &mut Vec<Posto>, s: f64, t: Tipo| {
                posti.push(Posto { s, d: l, z: 0.0, t: t.clone() });
                posti.push(Posto { s, d: r, z: 0.0, t });
            };
            let col = if p.via == Via::Autostrada { VERDE } else { BLU };
            match q.k.as_str() {
                "limite" => metti(&mut posti, s, Tipo::Limite(self.t.pezzo(q.s + 2.0).limite)),
                "semaforo" => metti(&mut posti, s - self.incroci.arretra(s) - 40.0, Tipo::Semaforo),
                "precedenza" => metti(&mut posti, s - 30.0, Tipo::Precedenza),
                "stop" => metti(&mut posti, s - self.incroci.arretra(s) - 10.0, Tipo::Stop),
                "autovelox" => {
                    self.velox.push(q.s);
                    metti(&mut posti, s, Tipo::Autovelox);
                    metti(&mut posti, s - 150.0 * U * if veloce { 1.0 } else { 0.4 }, Tipo::Avviso);
                }
                "localita" if !q.n.is_empty() => {
                    metti(&mut posti, s + 20.0, tav(vec![testo::insegna(&q.n)], W, 0x1a1a1e, 34.0));
                }
                "fiume" if !q.n.is_empty() => {
                    metti(&mut posti, s - 60.0, tav(vec![testo::insegna(&q.n)], MARRONE, W, 26.0))
                }
                "uscita" | "direzioni" => {
                    let mut righe: Vec<String> = vec![];
                    if q.k == "uscita" {
                        righe.push(if q.num.is_empty() { "USCITA".into() } else { format!("USCITA {}", q.num) });
                    }
                    let nomi: Vec<&String> = if q.dir.is_empty() { vec![&q.n] } else { q.dir.iter().collect() };
                    righe.extend(nomi.iter().filter(|n| !n.is_empty()).take(2).map(|n| {
                        let n = testo::insegna(n);
                        if q.k == "uscita" {
                            n
                        } else {
                            format!("{n} >")
                        }
                    }));
                    if righe.is_empty() {
                        continue;
                    }
                    if veloce || p.scena == Scena::Svincolo {
                        // il portale sopra la strada, un po' prima
                        let sp = (s - if q.k == "uscita" { 260.0 * U } else { 20.0 * U }).max(60.0);
                        let z = self.sez_u(sp);
                        if self.pezzo_u(sp).galleria {
                            continue;
                        }
                        opere.push(Opera {
                            s: sp,
                            pezzi: strutture::portale(&self.geo, sp, z.dx + 8.0, z.sx + 8.0)
                                .into_iter()
                                .map(Rc::new)
                                .collect(),
                        });
                        posti.push(Posto { s: sp - 6.0, d: 0.0, z: 72.0, t: tav(righe.clone(), col, W, 0.0) });
                        if q.k == "uscita" {
                            righe.truncate(1);
                            righe[0].push_str(" >");
                            metti(&mut posti, s, tav(righe, col, W, 30.0));
                        }
                    } else {
                        metti(
                            &mut posti,
                            s,
                            tav(
                                righe,
                                if p.scena.urbana() { W } else { BLU },
                                if p.scena.urbana() { 0x1a1a1e } else { W },
                                30.0,
                            ),
                        );
                    }
                }
                "casello" => {
                    let nome = if q.n.is_empty() { "PEDAGGIO".into() } else { testo::insegna(&q.n) };
                    opere.push(Opera {
                        s,
                        pezzi: strutture::casello(&self.geo, s, z.dx, z.sx, 45.0, &nome)
                            .into_iter()
                            .map(Rc::new)
                            .collect(),
                    });
                }
                "ferrovia" if q.sopra => opere.push(Opera {
                    s,
                    pezzi: strutture::cavalcavia(&self.geo, s, z.dx, z.sx, true).into_iter().map(Rc::new).collect(),
                }),
                _ => {}
            }
        }
        for q in &self.t.cose {
            let s = self.u(q.s);
            let p = self.pezzo_u(s);
            if p.galleria {
                continue;
            }
            let z = self.sez_u(s);
            let sin = q.d > 0.0;
            let sg = if sin { 1.0 } else { -1.0 };
            match q.k.as_str() {
                "distributore" | "area_servizio" => {
                    let mut d = (q.d.abs() * U).min(45.0 * U);
                    d = d.max(z.fuori(sin) + 70.0);
                    let nome = if q.n.is_empty() {
                        if q.k == "area_servizio" {
                            "AREA DI SERVIZIO".into()
                        } else {
                            "CARBURANTI".into()
                        }
                    } else {
                        testo::insegna(&q.n)
                    };
                    let seme = (s / 9.0).floor();
                    let v = strutture::distributore(&self.geo, s, d * sg, &nome, seme);
                    // al suo posto, senza case attraverso
                    self.palazzi.retain(|q| q.sinistra != sin || q.s1 < s - 120.0 || q.s0 > s + 120.0);
                    opere.push(Opera { s, pezzi: v.into_iter().map(Rc::new).collect() });
                }
                "fermata" | "fontana" => {
                    let t = if q.k == "fermata" { Tipo::Fermata } else { Tipo::Fontana };
                    let d = if q.k == "fermata" {
                        (if sin { z.sx } else { z.dx }) + 16.0
                    } else {
                        (q.d.abs() * U).max(z.sx + 26.0)
                    };
                    if d < 30.0 * U {
                        posti.push(Posto { s, d: d * sg, z: 0.0, t });
                    }
                }
                _ => {}
            }
        }
        // un limite ripetuto ogni tanto: il numero vero si vede sempre passare
        let mut m = 200.0;
        while m < self.t.m {
            let s = self.u(m);
            let p = self.pezzo_u(s);
            if !posti.iter().any(|q| matches!(q.t, Tipo::Limite(_)) && (q.s - s).abs() < 500.0 * U) {
                let z = self.sez_u(s);
                let d = if p.scena.veloce() { z.sx + 15.0 } else { z.sx + 14.0 };
                posti.push(Posto { s, d, z: 0.0, t: Tipo::Limite(p.limite) });
                posti.push(Posto { s, d: -z.dx - 16.0, z: 0.0, t: Tipo::Limite(p.limite) });
            }
            m += 700.0;
        }
        // un cartello non sta in mezzo a una strada laterale: poco prima, o niente
        posti.retain_mut(|p| {
            if p.z == 0.0 {
                p.d = self.scosta(p.s, p.d, 10.0);
            }
            for _ in 0..8 {
                if self.libero(p.s, p.d, 6.0) {
                    return true;
                }
                p.s -= 40.0;
            }
            false
        });
        posti.sort_by(|a, b| a.s.total_cmp(&b.s));
        opere.sort_by(|a, b| a.s.total_cmp(&b.s));
        self.velox.sort_by(f64::total_cmp);
        // i distributori possono aver tolto delle case: i vicini si rifanno con la lista nuova
        if self.vicini.len() != self.palazzi.len() {
            self.vicini = vec![[false; 2]; self.palazzi.len()];
            for i in 1..self.palazzi.len() {
                for j in i.saturating_sub(14)..i {
                    let (a, b) = (&self.palazzi[j], &self.palazzi[i]);
                    if a.sinistra == b.sinistra && (a.s1 - b.s0).abs() < 8.0 && (a.d - b.d).abs() < 26.0 {
                        let sin = a.sinistra;
                        if b.h > a.h - 9.0 {
                            self.vicini[j][sin as usize] = true;
                        }
                        if a.h > b.h - 9.0 {
                            self.vicini[i][!sin as usize] = true;
                        }
                    }
                }
            }
        }
        self.posti = posti;
        self.opere = opere;
    }

    /// Avanza di `dt` secondi con chi guarda al metro `m`: traffico e cinepresa.
    pub fn passo(&mut self, m: f64, dt: f64) {
        let s = self.u(m);
        let salto = (s - self.s).abs() > 1500.0 + 4000.0 * dt;
        if salto {
            self.cam_h = None;
            self.cam_d = None;
            self.apre = None;
        }
        self.s = s;
        self.dt = dt;
        // la regia: guarda il lato con più cose da vedere, ma cambia di rado
        self.lato_da += dt;
        let conta = |sin: bool| {
            let (a, b) = (s - 20.0 * U, s + 160.0 * U);
            let i = self.palazzi.partition_point(|p| p.s1 < a);
            self.palazzi[i..]
                .iter()
                .take_while(|p| p.s0 < b)
                .filter(|p| p.sinistra == sin)
                .map(|p| if p.negozio.is_some() { 3.0 } else if matches!(p.stile, palazzi::Stile::Chiesa | palazzi::Stile::Pubblico) { 5.0 } else { 0.4 })
                .sum::<f64>()
                // il mare vince sempre
                + if matches!(self.fondo(s, sin).1, Terreno::Mare | Terreno::Sabbia) || self.riva_i(self.camp(s), sin).1 < 150.0 * U { 500.0 } else { 0.0 }
        };
        let (sx, dx) = (conta(true), conta(false));
        let acqua = |sin: bool| self.riva_i(self.camp(s), sin).1;
        let vuole = if acqua(true).min(acqua(false)) < 150.0 * U {
            if acqua(true) < acqua(false) {
                -1.0
            } else {
                1.0
            }
        } else if !self.pezzo_u(s).scena.urbana() {
            -1.0
        } else if dx > sx * 1.6 + 4.0 {
            1.0
        } else if sx > dx * 1.2 {
            -1.0
        } else {
            self.lato_vuole
        };
        if vuole != self.lato_vuole && (self.lato_da > 9.0 || salto) {
            self.lato_vuole = vuole;
            self.lato_da = 0.0;
        }
        if salto || self.dt == 0.0 {
            self.lato = self.lato_vuole;
        } else {
            let k = (dt / 1.6).min(1.0);
            self.lato += (self.lato_vuole - self.lato).clamp(-2.0 * k, 2.0 * k);
        }
        let mut tr = std::mem::take(&mut self.traffico);
        tr.passo(self, s, dt, salto);
        self.traffico = tr;
    }

    pub fn lato(&self) -> f64 {
        self.lato
    }

    /// Fissa il lato della cinepresa (per le prove): -1 destra, 1 sinistra.
    pub fn guarda(&mut self, lato: f64) {
        self.lato = lato;
        self.lato_vuole = lato;
        self.lato_da = 0.0;
    }

    /// La posizione di lato della fila `k` al punto `s`, senza scatti quando la strada cambia.
    fn fila(&self, s: f64, k: usize) -> f64 {
        let (a, b) = (self.sez_u(s - 160.0), self.sez_u(s + 160.0));
        let (i, j) = (self.camp(s - 160.0), self.camp(s + 160.0));
        if self.di[i] == self.di[j] && self.zi[i] == self.zi[j] {
            return a.gruppo[k % 3];
        }
        // dove cade il confine
        let mut c = i;
        while c < j && self.di[c] == self.di[i] {
            c += 1;
        }
        let u = ((s + 160.0 - c as f64 * geo::PS) / 320.0).clamp(0.0, 1.0);
        let u = u * u * (3.0 - 2.0 * u);
        a.gruppo[k % 3] * (1.0 - u) + b.gruppo[k % 3] * u
    }

    /// La cinepresa su chi guarda; `lift` = pixel di cui alzare la scena (roba in basso).
    pub fn cinepresa(&mut self, modo: Modo, skin: &str, fila: usize, w: usize, h: usize, lift: f64) -> Camera {
        let (mut s, mut d) = (self.s, self.fila(self.s, fila));
        // dagli occhi si sta sul mezzo; da fuori la cinepresa lo insegue con calma
        if let (Some(r), Some((g, l))) = (self.branco.v.iter().find(|r| r.me), self.branco.cam) {
            (s, d) = if modo == Modo::Prima { (r.x, r.d) } else { (r.vero + g, l) };
        }
        let me = self.geo.pt(s, d);
        let look = self.geo.at(s + 90.0).h;
        let k = 1.0 - 0.94f64.powf(self.dt * 60.0);
        let h0 = self.cam_h.unwrap_or(look);
        let dh = (look - h0).sin().atan2((look - h0).cos());
        let ch = h0 + dh * if self.cam_h.is_some() { k } else { 1.0 };
        self.cam_h = Some(ch);
        if modo == Modo::Prima {
            // lo sguardo segue la strada qualche metro più avanti
            let sale = (self.sale(s + 60.0) * 0.5 + self.sale(s + 260.0) * 0.5).atan() * 0.85;
            let a = self.testa.map_or(sale, |a| a + (sale - a) * k);
            self.testa = Some(a);
            return crate::intro::camera(me.x, me.y, ch, skin, w, h, lift * 2.0)
                .sopra(&self.rilievo_a(s), me.x, me.y)
                .guarda_su(a);
        }
        let fo = (w as f64 * 0.95).min(h as f64 * 1.5);
        // sul lungomare ci si allontana un po' e ci si sposta verso l'acqua: si vede la baia
        let vista = |sin: bool| {
            let m = (0..5)
                .map(|j| self.riva_i(self.camp(self.s + (j as f64 - 1.0) * 30.0 * U), sin).1)
                .fold(f64::MAX, f64::min);
            (1.6 - m / (110.0 * U)).clamp(0.0, 1.0)
        };
        let (dx, sx) = (vista(false), vista(true));
        let vuole = if sx >= dx { sx } else { -dx };
        let a0 = self.apre.unwrap_or(vuole);
        let apre = a0 + (vuole - a0) * if self.apre.is_some() { (self.dt / 1.4).min(1.0) } else { 1.0 };
        self.apre = Some(apre);
        if modo == Modo::Alto {
            let (px, py) = (me.x - ch.sin() * 235.0 * apre, me.y + ch.cos() * 235.0 * apre);
            return Camera::new(
                px,
                py,
                0.0,
                ch,
                fo * (3.1 + 1.7 * apre.abs()),
                fo,
                w,
                h,
                PI,
                0.92 + 0.08 * apre.abs(),
                190.0,
                Some((0.0, -lift)),
            )
            // alla quota della strada, non dell'acqua davanti: su una costa alta si finiva sotto la scarpata
            .sopra(&self.rilievo_a(s), me.x, me.y);
        }
        // il giro della cinepresa passa davanti al mezzo
        let l = self.lato;
        let l = l.signum() * (1.0 - (1.0 - l.abs()).powi(2));
        // solo se guarda davvero verso l'acqua
        let mare = (-apre * l).clamp(0.0, 1.0);
        Camera::new(
            me.x,
            me.y,
            14.0,
            ch,
            fo * (1.02 + 0.5 * mare),
            fo,
            w,
            h,
            -AZ0 * l,
            EL0 + 0.13 * mare,
            34.0,
            Some((0.0, -lift - h as f64 * ALZA)),
        )
        .sopra(&self.rilievo_a(s), me.x, me.y)
    }

    /// Il quadro intero: mondo, traffico e mezzi del gruppo. Restituisce i mezzi disegnati (per i
    /// nomi) e gli elementi restano ordinati come nelle altre viste.
    pub fn quadro(
        &mut self,
        fr: &mut Frame,
        cache: &mut Cache,
        c: &Camera,
        modo: Modo,
        gruppo: &[Mezzo],
        t: f64,
        altri: Vec<Item>,
    ) -> Vec<Drawn> {
        cache.begin_frame();
        let velo = self.sfondo(&mut fr.px, c, self.s, t);
        let c = &Camera { velo: velo.map(Arc::new), ..c.clone() };
        let mut items = altri;
        self.pezzi(c, modo, &mut items);
        // i mezzi del gruppo, coi loro effetti e le soste
        let mut mie: Vec<(f64, f64, f64)> = vec![];
        let mut fxc: Vec<fx::FxCar> = vec![];
        let mut frecce: Vec<(u32, f64, f64, f64, f64)> = vec![];
        for (i, m) in gruppo.iter().enumerate() {
            let r = self.branco.di(m.tag);
            let (x, d) = r.map_or_else(|| (self.u(m.m), self.fila(self.u(m.m), m.fila)), |r| (r.x, r.d));
            if (x - self.s).abs() > 2600.0 {
                continue;
            }
            let p = self.geo.pt(x, d);
            let s = match modo {
                Modo::Segui if m.me => Some(1.0),
                // dall'alto i mezzi sono un po' più grandi del vero: si devono riconoscere
                // (sul lungomare la cinepresa sale: un po' meno, sennò si accavallano)
                Modo::Alto => Some(0.52 - ((self.apre.unwrap_or(0.0).abs() * 4.0).round() / 4.0) * 0.18),
                // dagli occhi chi è vicino cresce come tutto il resto (di suo si ferma a 1,25);
                // non oltre, che un'immagine nuova così grande costa decine di millisecondi
                Modo::Prima => match c.proj(p.x, p.y, 0.0) {
                    Some(q) if q.s > 1.62 => Some(1.75),
                    Some(q) if q.s > 1.37 => Some(1.5),
                    _ => None,
                },
                _ => None,
            };
            let mut fermo = None;
            if let Some((da, via)) = m.sosta {
                let (bx, bd) = r.map_or((x, self.piazzola_d(x)), |r| r.posto);
                let q = self.geo.pt(bx, bd);
                let car = Fermo {
                    skin: m.skin,
                    i: i as u32,
                    v: m.v,
                    s,
                    x: q.x,
                    y: q.y,
                    h: q.h,
                    c: m.c,
                    seed: i as u32,
                    ..Default::default()
                };
                sosta_lato(c, 1.0, &Sosta { car, da, via }, &mut items);
                fermo = Some(sosta_mezzo(m.skin, m.v, da, via));
            }
            if m.me && modo == Modo::Prima {
                continue;
            }
            // il muso va dove va il mezzo
            let yaw = r.map_or(0.0, |r| (r.vd / 150.0).clamp(-0.24, 0.24));
            let o = SkinOpt {
                skin: m.skin,
                c: m.c,
                v: fermo.map_or(m.v, |f| f.v),
                fr: fermo.and_then(|f| f.fr),
                i: i as u32,
                s,
                yaw,
                shade: if m.zap { fx::zap_shade(t, i as u32) } else { 0.0 },
                tag: m.tag,
                ..Default::default()
            };
            if let Some(q) = c.proj(p.x, p.y, 0.0) {
                mie.push((q.x, q.d, q.s));
            }
            if let Some(r) = r.filter(|r| r.freccia != 0.0) {
                frecce.push((m.tag, x, d, r.freccia * r.largo.min(30.0) / 2.0, r.lungo.min(66.0) / 2.0));
            }
            let (v, fr) = (o.v, o.fr);
            let Some(it) = skin_item(c, p.x, p.y, fermo.map_or(0.0, |f| f.z), p.h, o) else { continue };
            items.push(it);
            if m.fx != 0 || m.zap || m.chute {
                fxc.push(fx::FxCar {
                    tag: m.tag,
                    skin: m.skin,
                    i: i as u32,
                    v,
                    s,
                    fr,
                    yaw,
                    x: p.x,
                    y: p.y,
                    h: p.h,
                    pos: x,
                    c: m.c,
                    fx: m.fx,
                    zap: m.zap,
                    chute: m.chute,
                    level: m.level,
                    plan: m.plan,
                    seed: i as u32,
                    ..Default::default()
                });
            }
        }
        fx::items(c, &fxc, t, &mut items);
        if !self.vuota {
            self.traffico.disegna(self, c, if modo == Modo::Prima { &[] } else { &mie }, &mut items);
        }
        let (s0, s1) = match modo {
            Modo::Prima => (self.s - 60.0, self.s + 1500.0),
            Modo::Alto => (self.s - 420.0, self.s + 1700.0),
            Modo::Segui => (self.s - 1300.0, self.s + 460.0),
        };
        self.vita(c, modo, s0, s1, t, &mie, &mut items);
        self.spiaggia(c, modo, s0, s1, t, &mut items);
        let dr = draw_all(fr, &self.world, c, cache, &mut items, t);
        fx::overlays(fr, c, &fxc, &dr, t);
        // le frecce di chi sta per spostarsi: accese mezzo secondo sì e mezzo no
        if (t * 3.2).fract() < 0.56 {
            for (tag, x, d, lato, lungo) in frecce {
                // lo sprite ha una scala sua (da vicino non cresce più): le luci stanno su di lui
                let Some(r) = dr.iter().find(|r| r.tag == tag) else { continue };
                let g = self.geo.pt(x, d);
                let Some(q0) = c.proj(g.x, g.y, 0.0) else { continue };
                let ks = r.s / q0.s;
                for k in [-1.0, 1.0] {
                    let p = self.geo.pt(x + k * lungo * 0.86, d + lato * 0.96);
                    let Some(q) = c.proj(p.x, p.y, 9.0) else { continue };
                    // solo se da qui si vede quel fianco o quella coda
                    let g = self.geo.at(x);
                    let (vx, vy) = (c.cam[0] - p.x, c.cam[1] - p.y);
                    let fianco = (-g.h.sin() * vx + g.h.cos() * vy) * lato > 0.0;
                    let testa = (g.h.cos() * vx + g.h.sin() * vy) * k > 0.0;
                    if !(fianco || testa) || r.s < 0.12 {
                        continue;
                    }
                    let q = crate::scene::Proj { x: r.x + (q.x - q0.x) * ks, y: r.y + (q.y - q0.y) * ks, ..q };
                    let r = (1.7 * r.s).round().max(1.0) as i64;
                    let (a, b) = (q.x.round() as i64, q.y.round() as i64);
                    fr.rect_a(a - r, b - r, 2 * r + 1, 2 * r + 1, crate::canvas::rgb(0xff9a1a), 0.45);
                    fr.rect(a - r / 2, b - r / 2, r + 1, r + 1, crate::canvas::rgb(0xffc23a));
                }
            }
        }
        if modo == Modo::Prima {
            if let Some(m) = gruppo.iter().find(|m| m.me) {
                crate::intro::abitacolo(fr, &mut self.cockpit, m.skin, m.c, m.v, t, c, self.sky);
                if m.fx != 0 || m.zap {
                    occhi::disegna(fr, m.fx, m.zap, m.level, c.yh, t);
                }
            }
        }
        dr
    }

    /// La foto dell'autovelox: il mezzo di fronte, col posto vero dietro.
    pub fn foto(&mut self, cache: &mut Cache, m: &Mezzo, t: f64) -> Frame {
        let (w, h) = (66, 44);
        let mut fr = Frame::new(w, h);
        let s = self.u(m.m);
        let me = self.geo.pt(s, self.fila(s, m.fila));
        let c = Camera::new(me.x, me.y, 15.0, me.h, 78.0, 62.0, w, h, -0.42 * -self.lato.signum(), 0.16, 0.0, None)
            .sopra(&self.rilievo_a(s), me.x, me.y);
        self.sfondo(&mut fr.px, &c, s, t);
        let mut items = vec![];
        self.pezzi(&c, Modo::Segui, &mut items);
        let o = SkinOpt { skin: m.skin, c: m.c, v: m.v, ..Default::default() };
        items.extend(skin_item(&c, me.x, me.y, 0.0, me.h, o));
        draw_all(&mut fr, &self.world, &c, cache, &mut items, t);
        fr
    }

    /// Le cose col nome lungo la strada: metro, nome, fondo e lettere del cartello, peso (3 = da
    /// non perdere). Serve al cruscotto, quando si va troppo forte per leggere.
    pub fn nomi(&self) -> Vec<(f64, String, u32, u32, u8)> {
        let mut v = vec![];
        for q in &self.t.segnali {
            let p = self.t.pezzo(q.s);
            let verde = if p.via == Via::Autostrada { VERDE } else { BLU };
            match q.k.as_str() {
                "fiume" if !q.n.is_empty() => v.push((q.s, testo::insegna(&q.n), MARRONE, 0xf8f7f0, 3)),
                "uscita" if !q.n.is_empty() && !p.galleria => {
                    v.push((
                        q.s - 250.0,
                        format!("USCITA {}", testo::insegna(q.dir.first().unwrap_or(&q.n))),
                        verde,
                        0xf8f7f0,
                        3,
                    ));
                }
                "localita" if !q.n.is_empty() => v.push((q.s, testo::insegna(&q.n), 0xf8f7f0, 0x1a1a1e, 3)),
                "casello" if !q.n.is_empty() => {
                    v.push((q.s, format!("CASELLO {}", testo::insegna(&q.n)), VERDE, 0xf8f7f0, 3))
                }
                _ => {}
            }
        }
        for p in &self.palazzi {
            let m = (p.s0 + p.s1) / 2.0 / self.um;
            match &p.negozio {
                Some((k, n)) if !n.is_empty() && self.negozi == 0 => {
                    if let Some(g) = palazzi::genere(k) {
                        v.push((m, n.clone(), g.fascia, g.lettere, if k == "negozio" { 1 } else { 2 }));
                    }
                }
                // coi disegni sul posto il cruscotto non ripete i nomi
                _ if self.negozi != 0 => {}
                None if !p.scritta.is_empty() => v.push((m, p.scritta.clone(), 0xe8dcc0, 0x3a2c20, 3)),
                _ => {}
            }
        }
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    }

    /// Il nome della via (o la sigla), il limite e se si è in galleria, al metro `m`.
    pub fn qui(&self, m: f64) -> &dati::Pezzo {
        self.t.pezzo(m)
    }

    /// Tutto ciò che sta fermo, nel tratto che si vede.
    fn pezzi(&self, c: &Camera, modo: Modo, items: &mut Vec<Item>) {
        let s = self.s;
        let prima = modo == Modo::Prima;
        // di tre quarti si vede indietro, dagli occhi in avanti; il giro della cinepresa sta in mezzo
        let (s0, s1) = match modo {
            Modo::Prima => (s - 60.0, s + 3400.0),
            Modo::Alto => (s - 420.0, s + 1700.0),
            Modo::Segui => (s - 2600.0, s + 460.0),
        };
        let (s0, s1) = (s0.max(0.0), s1.min(self.geo.l));
        let lato_cam = {
            let mut i = self.camp(s);
            self.geo.vicino(c.cam[0], c.cam[1], &mut i).0
        };
        self.barriere(c, s0, s1, modo, items);
        self.verde(c, s0, s1, lato_cam, prima, items);
        let io = self.geo.at(s);
        let io = muri::fondo(c, [io.x, io.y, 14.0 + c.terra(io.x, io.y)]) - 10.0;
        // palazzi: quelli fra chi guarda e i mezzi non si mostrano, dall'alto si vede attraverso
        let (libero, velo) = (if prima { 40.0 } else { io + 90.0 }, modo == Modo::Alto);
        let i = self.palazzi.partition_point(|p| p.s0 < s0 - 300.0);
        let mut ultima = [-1e9f64; 2];
        for (k, p) in self.palazzi.iter().enumerate().skip(i).take_while(|(_, p)| p.s0 < s1) {
            if p.s1 < s0 {
                continue;
            }
            let tav = self.tavolozza(self.fondo((p.s0 + p.s1) / 2.0, p.sinistra).0);
            if let Some((d, f)) = Facciata::new(p, &self.geo, c, tav, self.vicini[k], libero, velo) {
                items.push(Item::pezzo(d, f));
            }
            if self.negozi == 1 || self.negozi == 2 {
                self.disegno(c, modo, p, &mut ultima, items);
                continue;
            }
            // di scorcio la vetrina non si legge: il nome sta anche sull'insegna che sporge
            if prima && p.d < 30.0 * U && p.s0 > s && p.s0 < s + 900.0 && p.s0 - ultima[p.sinistra as usize] > 110.0 {
                let Some((k, n)) = &p.negozio else { continue };
                let Some(g) = palazzi::genere(k) else { continue };
                ultima[p.sinistra as usize] = p.s0;
                let a = self.geo.pt(p.s0 + 4.0, (p.d - 3.0) * if p.sinistra { 1.0 } else { -1.0 });
                let nome = if n.is_empty() { g.parola.to_string() } else { n.clone() };
                let t = Tipo::Bandiera { nome, fondo: g.fascia, lettere: g.lettere, sx: p.sinistra };
                self.metti(c, [a.x, a.y, 58.0], t, items);
            }
        }
        let i = self.posti.partition_point(|p| p.s < s0);
        for p in self.posti[i..].iter().take_while(|p| p.s < s1) {
            // di tre quarti si mostra il cartello della parte lontana; dagli occhi quello a destra
            let destra = if modo == Modo::Segui { self.lato > 0.0 } else { true };
            if p.d != 0.0 && (p.d < 0.0) != destra && !matches!(p.t, Tipo::Fontana) {
                continue;
            }
            if self.in_piazzola(p.s, p.d, 90.0) {
                continue;
            }
            let mut d = p.d;
            if d != 0.0 && p.z == 0.0 && !matches!(p.t, Tipo::Fontana) && self.pezzo_u(p.s).scena == Scena::Centro {
                // come i pali della luce: fuori da dove si passa
                let (lo, hi) = self.margini(p.s);
                d = if d < 0.0 { d.min(lo - 4.0) } else { d.max(hi + 4.0) };
            }
            let a = self.geo.pt(p.s, d);
            self.metti(c, [a.x, a.y, p.z], p.t.clone(), items);
        }
        for &(x, d) in &self.piazzole {
            if (s0..s1).contains(&x) {
                let a = self.geo.pt(x + 104.0, d - 12.0);
                let t = Tipo::Tavola { righe: vec!["P".into()], fondo: BLU, lettere: 0xf8f7f0, su: 30.0 };
                self.metti(c, [a.x, a.y, 0.0], t, items);
            }
        }
        let i = self.opere.partition_point(|p| p.s < s0 - 200.0);
        for o in self.opere[i..].iter().take_while(|p| p.s < s1 + 200.0) {
            for q in &o.pezzi {
                let d = q.fondo(c);
                // niente cabine o colonne fra chi guarda e i mezzi
                if modo == Modo::Segui && d < io && q.o[2] < 40.0 {
                    continue;
                }
                if d > 12.0 {
                    items.push(Item::pezzo(d, q.clone()));
                }
            }
        }
        // lampioni, uno ogni tanto
        let mut m = (s0 / 60.0).floor() * 60.0;
        // in centro i pali stanno contro i muri: chi sorpassa usa tutto il lastricato
        let palo = |s: f64, sin: bool, d: f64| {
            let (lo, hi) = self.margini(s);
            let d = if self.pezzo_u(s).scena == Scena::Centro { d.max(if sin { hi } else { -lo } + 4.0) } else { d };
            if sin {
                d
            } else {
                -d
            }
        };
        while m < s1 {
            let z = self.sez_u(m);
            if let Some((d, ogni)) = z.lampioni {
                if crate::js::modp(m, ogni) < 60.0 && !self.pezzo_u(m).galleria {
                    let sm = (m / ogni).round() * ogni;
                    let q = palo(sm, modo != Modo::Segui || self.lato <= 0.0, d);
                    if self.libero(sm, q, 4.0) {
                        let a = self.geo.pt(sm, q);
                        self.metti(c, [a.x, a.y, 0.0], Tipo::Lampione, items);
                    }
                    if modo != Modo::Segui {
                        let (s, q) = (sm + ogni / 2.0, palo(sm + ogni / 2.0, false, d));
                        if self.libero(s, q, 4.0) {
                            let a = self.geo.pt(s, q);
                            self.metti(c, [a.x, a.y, 0.0], Tipo::Lampione, items);
                        }
                    }
                }
            }
            m += 60.0;
        }
    }

    /// Il disegno di un negozio: appeso al muro come un'insegna vera, o in aria sopra al tetto.
    fn disegno(&self, c: &Camera, modo: Modo, p: &Palazzo, ultima: &mut [f64; 2], items: &mut Vec<Item>) {
        let k = match &p.negozio {
            Some((k, _)) => k.as_str(),
            None if !p.scritta.is_empty() => p.genere.as_str(),
            None => return,
        };
        let u = &mut ultima[p.sinistra as usize];
        let sm = (p.s0 + p.s1) / 2.0;
        if k.is_empty() || p.d > 45.0 * U || sm - *u < if self.negozi == 1 { 44.0 } else { 120.0 } {
            return;
        }
        *u = sm;
        let sg = if p.sinistra { 1.0 } else { -1.0 };
        let i = insegne::quale(k);
        let nome = p.negozio.as_ref().map_or(p.scritta.clone(), |n| n.1.clone());
        // quello che si sta per passare dice anche come si chiama
        let av = match modo {
            Modo::Segui => 10.0,
            _ => 210.0,
        };
        let vicino = (sm - self.s - av).abs() < 95.0;
        if self.negozi == 1 {
            let a = self.geo.pt(p.s0 + (p.s1 - p.s0) * 0.12, (p.d - 13.0) * sg);
            self.metti(
                c,
                [a.x, a.y, 62.0],
                Tipo::Oggetto { i, sx: p.sinistra, piede: false, nome: String::new() },
                items,
            );
        } else {
            let a = self.geo.pt(sm, (p.d + 10.0) * sg);
            let nome = if vicino { nome } else { String::new() };
            self.metti(c, [a.x, a.y, p.h + 26.0], Tipo::Oggetto { i, sx: p.sinistra, piede: true, nome }, items);
        }
    }

    /// I negozi e gli altri posti lungo la strada: metro e disegno.
    pub fn posti_belli(&self) -> Vec<(f64, usize)> {
        let mut v: Vec<(f64, usize)> = self
            .palazzi
            .iter()
            .filter_map(|p| {
                let k = p.negozio.as_ref().map_or(p.genere.as_str(), |n| n.0.as_str());
                (!k.is_empty()).then(|| ((p.s0 + p.s1) / 2.0 / self.um, insegne::quale(k)))
            })
            .collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v
    }

    fn metti(&self, c: &Camera, p: V3, t: Tipo, items: &mut Vec<Item>) {
        let Some(q) = c.proj(p[0], p[1], p[2]) else { return };
        if q.x < -120.0 || q.x > c.w as f64 + 120.0 {
            return;
        }
        let p = [p[0], p[1], p[2] + c.terra(p[0], p[1])];
        items.push(Item::pezzo(q.d, Rc::new(Cartello { p, t })));
    }

    /// Guardrail, spartitraffico, parapetti, barriere antirumore, pareti di galleria.
    fn barriere(&self, c: &Camera, s0: f64, s1: f64, modo: Modo, items: &mut Vec<Item>) {
        let (prima, alto) = (modo == Modo::Prima, modo == Modo::Alto);
        let mut a = (s0 / 48.0).floor() * 48.0;
        while a < s1 {
            // da lontano pezzi più lunghi
            let lontano = (a - self.s).abs() > 900.0;
            let l = if lontano { 144.0 } else { 48.0 };
            let m = a + l / 2.0;
            let (z, p) = (self.sez_u(m), self.pezzo_u(m));
            // all'uscita di una galleria la parete copre quel che c'è fuori: lì sta alla sua distanza
            let uscita = prima && p.galleria && !self.pezzo_u(m + 72.0).galleria;
            // un'autostrada qui accanto: il guardrail di destra sta dopo di lei, quello di sinistra no
            let di_la = self.accanto(self.camp(m));
            let ai_capi = [a, a + l].map(|s| self.accanto(self.camp(s)));
            if let (Some(q), [Some(q0), Some(q1)]) = (&di_la, &ai_capi) {
                // i guardrail dell'altra: in mezzo, di là, e di qua dove le due strade si sono aperte
                for &(d, cem) in &q.z.barriere {
                    if d < 0.0 && q.nostra(d) < z.sx + 30.0 || p.galleria {
                        continue;
                    }
                    let (alto, t) = if cem { (12.0, Trama::Cemento) } else { (9.0, Trama::Guardrail) };
                    let w = parete2(&self.geo, a, a + l, [q0.nostra(d), q1.nostra(d)], 0.0, alto).posa(c);
                    let far = muri::fondo(c, w.p(w.lu / 2.0, 0.0));
                    if far > 4.0 {
                        items.push(Item::pezzo(far, Rc::new(Muro { q: w, t, s0: a, verde: [0; 3] })));
                    }
                }
            }
            let mut muro = |d: f64, z0: f64, z1: f64, t: Trama| {
                let mut dd = [d, d];
                if di_la.as_ref().is_some_and(|q| q.sopra(d, 0.0)) {
                    if d > 0.0 {
                        return;
                    }
                    let fuori = |q: &Option<raccordi::Accanto>| q.as_ref().map_or(d, |q| q.nostra(d - z.dx - q.z.dx));
                    dd = [d.min(fuori(&ai_capi[0])), d.min(fuori(&ai_capi[1]))];
                } else if !p.galleria && !p.ponte && !self.libero(m, d, l * 0.5 - 14.0) {
                    return;
                }
                let q = parete2(&self.geo, a, a + l, dd, z0, z1).posa(c);
                let far = muri::fondo(c, q.p(q.lu / 2.0, 0.0));
                let (x0, x1) = (muri::vedi(c, q.p(0.0, 0.0)), muri::vedi(c, q.p(q.lu, 0.0)));
                let fuori = match (x0, x1) {
                    (Some(x), Some(y)) => x[0].max(y[0]) < 0.0 || x[0].min(y[0]) > c.w as f64,
                    (None, None) => true,
                    _ => false,
                };
                if fuori || far < 4.0 {
                    return;
                }
                let verde = self.tavolozza(self.fondo(m, d > 0.0).0).chioma;
                // la roccia e le pareti lontane stanno dietro a tutto quello che è in strada
                let k = if matches!(t, Trama::Monte | Trama::Parete) && !uscita { far + 60.0 } else { far };
                items.push(Item::pezzo(k, Rc::new(Muro { q, t, s0: a, verde })));
            };
            if p.galleria {
                let (l, r) = (z.sx + 8.0, -z.dx - 8.0);
                // di tre quarti si vede la galleria tagliata: la parete di là e la montagna sopra
                let vicino = |d: f64| if d > 0.0 { self.lato > 0.0 } else { self.lato <= 0.0 };
                for d in [l, r] {
                    if alto {
                        muro(d, 0.0, 30.0, Trama::Parete);
                        continue;
                    }
                    if prima || !vicino(d) {
                        muro(d, 0.0, 88.0, Trama::Parete);
                        if !prima {
                            muro(d, 88.0, 460.0, Trama::Monte);
                        }
                    }
                }
                if prima {
                    let (e, f) = (self.geo.pt(a, r), self.geo.pt(a + if lontano { 144.0 } else { 48.0 }, r));
                    let ln = (f.x - e.x).hypot(f.y - e.y).max(0.01);
                    let (za, zb) = (c.terra(e.x, e.y), c.terra(f.x, f.y));
                    let l3 = ln.hypot(zb - za);
                    let u = [(f.x - e.x) / l3, (f.y - e.y) / l3, (zb - za) / l3];
                    let lat = [-(f.y - e.y) / ln, (f.x - e.x) / ln, 0.0];
                    let q = muri::Piano { o: [e.x, e.y, 88.0 + za], u, v: lat, lu: l3, lv: l - r, ..muri::DRITTO };
                    let far = muri::fondo(c, q.p(l3 / 2.0, q.lv / 2.0));
                    if far > 4.0 {
                        items.push(Item::pezzo(
                            if uscita { far } else { far + 70.0 },
                            Rc::new(Muro { q, t: Trama::Soffitto, s0: a, verde: [0; 3] }),
                        ));
                    }
                }
            } else {
                for &(d, cem) in &z.barriere {
                    if p.ponte && !z_medio(z, d) || self.in_piazzola(m, d, 140.0) {
                        continue;
                    }
                    if cem {
                        muro(d, 0.0, 12.0, Trama::Cemento);
                    } else {
                        muro(d, 0.0, 9.0, Trama::Guardrail);
                    }
                }
                if p.ponte {
                    let l = if p.scena.veloce() { z.fuori(true) } else { z.sx + 7.0 };
                    muro(l, 0.0, 14.0, Trama::Parapetto);
                    muro(-z.dx - 7.0, 0.0, 14.0, Trama::Parapetto);
                }
                // case vicino all'autostrada: barriera antirumore
                if p.scena.veloce() && !p.ponte {
                    let lon = z.fuori(true) + 20.0;
                    if matches!(self.fondo(m, true).1, Terreno::Paese | Terreno::Citta) {
                        muro(lon, 0.0, 46.0, Trama::Fono);
                    }
                    if prima && matches!(self.fondo(m, false).1, Terreno::Paese | Terreno::Citta) {
                        muro(-z.dx - 20.0, 0.0, 46.0, Trama::Fono);
                    }
                }
                // la montagna tagliata per farci passare la strada
                if p.scena == Scena::Montagna {
                    for sin in [true, false] {
                        let di_qua = if sin { self.lato > 0.0 } else { self.lato <= 0.0 };
                        if self.fondo(m, sin).1 == Terreno::Roccia && (prima || !di_qua) {
                            let h = 120.0 + 60.0 * hash((a / 144.0).floor() * 3.0);
                            muro(if sin { z.sx + 40.0 } else { -z.dx - 40.0 }, 0.0, h, Trama::Monte);
                        }
                    }
                }
                if p.scena == Scena::Campagna && hash((a / 1200.0).floor() * 3.0) > 0.55 {
                    muro(z.sx + 26.0, 0.0, 11.0, Trama::Muretto);
                }
            }
            a += l;
        }
        // gli imbocchi delle gallerie
        for (k, p) in self.t.pezzi.iter().enumerate().filter(|(_, p)| p.galleria) {
            let z = &self.sez[k];
            let (a, b) = (self.u(p.da), self.u(p.a));
            for (s, avanti) in [(a, true), (b, false)] {
                let unito = if avanti {
                    k > 0 && self.t.pezzi[k - 1].galleria
                } else {
                    self.t.pezzi.get(k + 1).is_some_and(|q| q.galleria)
                };
                if s < s0 || s > s1 || unito || alto {
                    continue;
                }
                let mw = z.sx.max(z.dx) + 8.0;
                let lar = mw + 420.0;
                let g = self.geo.at(s);
                let (ca, sa) = (g.h.cos(), g.h.sin());
                // u×v verso chi arriva (all'inizio) o verso chi esce (alla fine)
                let sg = if avanti { -1.0 } else { 1.0 };
                let u = [-sa * sg, ca * sg, 0.0];
                let base = c.terra(g.x, g.y);
                let o = [g.x - u[0] * lar, g.y - u[1] * lar, base];
                let q = muri::Piano { o, u, v: [0.0, 0.0, 1.0], lu: lar * 2.0, lv: 330.0, ..muri::DRITTO };
                let far = muri::fondo(c, [g.x, g.y, base]);
                if far > 6.0 && q.davanti(c) {
                    let verde = self.tavolozza(self.fondo(s, true).0).chioma;
                    items.push(Item::pezzo(far, Rc::new(Muro { q, t: Trama::Imbocco(mw), s0: s, verde })));
                }
            }
        }
    }

    /// Alberi, vigne, cipressi, palme secondo il terreno del posto.
    fn verde(&self, c: &Camera, s0: f64, s1: f64, lato_cam: f64, prima: bool, items: &mut Vec<Item>) {
        const CELLA: f64 = 66.0;
        // gli alberi veri, uno per uno, dove il file li ha
        let veri = &self.t.alberi;
        let i = veri.partition_point(|a| a.0 * self.um < s0);
        for &(m, d) in veri[i..].iter().take_while(|a| a.0 * self.um < s1) {
            let s = self.u(m);
            let (lo, hi) = self.margini(s);
            let d = if d > 0.0 { (d * U).max(hi + 14.0) } else { (d * U).min(lo - 14.0) };
            // dove passerebbe dentro una casa non c'è posto per la chioma
            if self.in_piazzola(s, d, 120.0) || self.pezzo_u(s).galleria {
                continue;
            }
            self.albero(c, s, d, Gen::Tree, 58.0 + 26.0 * hash(m + d), lato_cam * d < 0.0, prima, items);
        }
        let mut k = (s0 / CELLA).floor();
        while k * CELLA < s1 {
            let s = (k + 0.5) * CELLA;
            let (p, z) = (self.pezzo_u(s), self.sez_u(s));
            let q = k;
            k += 1.0;
            if p.galleria || p.ponte {
                continue;
            }
            let j = veri.partition_point(|a| a.0 * self.um < s - 1500.0);
            let dato = veri.get(j).is_some_and(|a| a.0 * self.um < s + 1500.0);
            if let Some((d, ogni)) = z.alberi.filter(|_| !dato) {
                if (q * CELLA / ogni).floor() != ((q - 1.0) * CELLA / ogni).floor() {
                    let mare = p.scena == Scena::Lungomare;
                    let d = if mare && p.mare_dx { -d } else { d };
                    let sm = (q * CELLA / ogni).floor() * ogni;
                    // niente chioma davanti a un cartello
                    let j = self.posti.partition_point(|p| p.s < sm - 60.0);
                    let davanti = self.posti[j..].iter().take_while(|p| p.s < sm + 190.0);
                    if davanti.into_iter().any(|p| !matches!(p.t, Tipo::Fermata | Tipo::Fontana)) {
                        continue;
                    }
                    self.albero(
                        c,
                        sm,
                        d,
                        if mare { Gen::Palm } else { Gen::Tree },
                        74.0 + hash(q) * 14.0,
                        true,
                        prima,
                        items,
                    );
                    if prima || self.lato > 0.0 {
                        self.albero(c, sm + 30.0, -d, Gen::Tree, 72.0 + hash(q + 3.0) * 14.0, true, prima, items);
                    }
                }
            }
            for sin in [true, false] {
                let sg = if sin { 1.0 } else { -1.0 };
                let ter = self.fondo(s, sin).1;
                let b = z.fuori(sin) + if p.scena.veloce() { 24.0 } else { 12.0 };
                let r = |n: f64| hash(q * 7.0 + n + if sin { 0.0 } else { 900.0 });
                let vicino = lato_cam * sg > 0.0;
                let mut metti = |ds: f64, d: f64, g: Gen, h: f64| {
                    if self.in_piazzola(s + ds, sg * d, 150.0) {
                        return;
                    }
                    self.albero(c, s + ds, sg * d, g, h, !vicino, prima, items);
                };
                match ter {
                    _ if p.scena.urbana() => {
                        // giardini dietro la prima fila
                        if r(1.0) > 0.72 && ter != Terreno::Citta {
                            metti(r(2.0) * 60.0, b + 210.0 + r(3.0) * 120.0, Gen::Tree, 60.0 + r(4.0) * 26.0);
                        }
                    }
                    Terreno::Bosco => {
                        for f in 0..4 {
                            let f = f as f64;
                            if r(f * 11.0) > 0.16 {
                                let g = if r(f * 13.0 + 1.0) > 0.78 { Gen::Pine } else { Gen::Tree };
                                let d = b + 14.0 + f * 62.0 + r(f + 2.0) * 40.0;
                                metti(r(f * 3.0) * 60.0, d, g, 58.0 + r(f + 7.0) * 34.0 + f * 7.0);
                            }
                        }
                    }
                    Terreno::Macchia => {
                        if r(1.0) > 0.3 {
                            metti(r(2.0) * 50.0, b + 20.0 + r(3.0) * 160.0, Gen::Olivo, 26.0 + r(4.0) * 16.0);
                        }
                    }
                    Terreno::Ulivi => {
                        for f in 0..4 {
                            let d = b + 30.0 + f as f64 * 74.0;
                            metti(0.0, d, Gen::Olivo, 40.0 + r(f as f64) * 8.0);
                        }
                    }
                    Terreno::Vigna | Terreno::Campi | Terreno::Prato => {
                        // cipressi in fila, querce sole, siepi lontane
                        let fila = hash((q / 14.0).floor() * 5.0 + sg) > 0.74;
                        if fila {
                            metti(0.0, b + 56.0, Gen::Cipresso, 92.0 + r(1.0) * 22.0);
                        } else if r(5.0) > 0.86 {
                            metti(r(6.0) * 50.0, b + 40.0 + r(7.0) * 260.0, Gen::Tree, 54.0 + r(8.0) * 30.0);
                        }
                        if r(9.0) > 0.55 {
                            metti(r(10.0) * 60.0, b + 420.0 + r(11.0) * 260.0, Gen::Tree, 60.0 + r(12.0) * 26.0);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    fn albero(&self, c: &Camera, s: f64, d: f64, g: Gen, h: f64, di_la: bool, prima: bool, items: &mut Vec<Item>) {
        // all'arrivo niente rami davanti alla squadra
        if self.vuota && !prima && d * self.lato > 0.0 && (s - self.s).abs() < 900.0 {
            return;
        }
        // il posto si sposta di qualche metro: può finire dentro una galleria
        if !self.libero(s, d, 22.0) || self.pezzo_u(s).galleria {
            return;
        }
        // né sulla sabbia né in acqua
        if d.abs() > self.riva_i(self.camp(s), d > 0.0).0 - 16.0 && !matches!(g, Gen::Palm) {
            return;
        }
        let a = self.geo.pt(s, d);
        if self.spiaggiato(a.x, a.y, 2.0) {
            return;
        }
        let Some(q) = c.proj(a.x, a.y, 0.0) else { return };
        if q.x < -80.0 || q.x > c.w as f64 + 80.0 || q.s * h < 3.0 || q.s > if prima { 3.0 } else { 1.05 } {
            return;
        }
        // su un tornante, di lato alla strada c'è ancora la strada
        if d.abs() > 100.0 {
            let mut k = (s - 1500.0).max(0.0);
            while k < s + 1500.0 {
                let (g, z) = (self.geo.pt(k, 0.0), self.sez_u(k));
                if (g.x - a.x).hypot(g.y - a.y) < z.sx.max(z.dx) + 22.0 {
                    return;
                }
                k += 40.0;
            }
        }
        // dalla parte della cinepresa coprirebbe la strada
        if !di_la && !prima && q.s > 0.42 {
            return;
        }
        let i = self.fondo(s, d > 0.0).0;
        let v = (hash((s * 3.0 + d).floor()) * 5.0) as u32;
        // le altre forme di chioma escono dal bordo della loro immagine: da vicino si vedrebbe
        let v = if matches!(g, Gen::Tree | Gen::Olivo) { 1 + 2 * (v % 2) } else { v };
        items.push(Item::pezzo(
            q.d,
            Rc::new(Albero { x: q.x, y: q.y, s: q.s, g, h, v, chioma: self.tavolozza(i).chioma }),
        ));
    }
}

/// È una barriera nel mezzo (che resta anche sui ponti)?
fn z_medio(z: &Sez, d: f64) -> bool {
    d > 0.0 && d < z.fuori(true) - 6.0
}

#[derive(Debug)]
struct Albero {
    x: f64,
    y: f64,
    s: f64,
    g: Gen,
    h: f64,
    v: u32,
    chioma: [u32; 3],
}

impl Pezzo for Albero {
    fn disegna(&self, fr: &mut Frame, c: &Camera, cache: &mut Cache, sky: Sky) {
        let ti = |c: u32| tint(c, sky);
        // da vicino l'altezza va a passi di 2 pixel: meno immagini da rifare
        let h = round(self.h * self.s) as i64;
        let hp = if h > 24 { h & !1 } else { h };
        let [mut l, mut m, mut d] = self.chioma;
        match self.g {
            Gen::Cipresso => (l, m, d) = (colori::luce(l, -0.12), colori::luce(m, -0.13), colori::luce(d, -0.10)),
            Gen::Olivo => {
                let g = |c| crate::sol::mix(c, 0xb8bcae, 0.42);
                (l, m, d) = (g(l), g(m), g(d));
            }
            _ => {}
        }
        let pal =
            GenPal { k: ti(0x1d2a1a), l: ti(l), m: ti(m), d: ti(d), b: ti(0x7a5634), bd: ti(0x5a3e26), u: 0, uw: 0 };
        let im = cache.gen(self.g, hp, &pal, m, sky, self.v);
        if c.appoggia(self.x, self.y, c.f / self.s) {
            fr.pell(self.x, self.y, im.w as f64 * 0.35, (self.s * 3.0).max(1.0), 0xff00_0000, 0.22, None);
        }
        fr.img(&im.px, im.w, round(self.x - im.w as f64 / 2.0) as i64, round(self.y - im.h as f64 + 1.0) as i64);
    }
}
