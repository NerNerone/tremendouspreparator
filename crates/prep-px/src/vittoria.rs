//! Le premiazioni a pixel: chi ha vinto ieri (il mezzo arriva e il pilota salta giù), il podio
//! della settimana (i piloti saltano sui gradini) e il Gran Premio del mese (regia in
//! [`crate::regia`]). Mezzi e abiti sono quelli dell'armadietto di ognuno.

use crate::canvas::{rgb, text_w, Frame};
use crate::draw::{draw_all, lod2, prop_items, skin_item, Cache, Drawn, Item, Prim, SkinOpt};
use crate::fx;
use crate::models::abiti::IN_PIEDI;
use crate::regia::{dec, dist, kf, sm, Race, Role, FIN};
use crate::scene::{background, Camera, World, AZ0, EL0};
use crate::sol::Sky;
use crate::track::Env;
use std::f64::consts::TAU;

const D: f64 = TAU / 360.0;
/// Varianti del pilota in piedi: due braccia in alto, una che saluta.
const DUE: u64 = 1 << 61;
const UNA: u64 = 2 << 61;
/// Variante del mezzo rimasto senza pilota.
const VUOTO: u64 = 1;
/// Lunghezza di un tratto di strada della gara del mese (unità di pista).
const K: f64 = 330.0;
const SCURO: u32 = 0x15171c;
const CONF: [u32; 7] = [0xffd84a, 0xe5484d, 0x2fb36d, 0x3b82f6, 0xf2a33a, 0xffffff, 0xb48cff];

/// Quanto è grande il quadro rispetto a quello su cui sono tarate le inquadrature (200 pixel di
/// larghezza in verticale, di altezza in orizzontale): si vede lo stesso pezzo di mondo a ogni misura.
fn misura(w: usize, h: usize) -> f64 {
    let (w, h) = (w as f64, h as f64);
    if h > w {
        (w / 200.0).min(h / 380.0)
    } else {
        h / 200.0
    }
}

/// Uno dei premiati (o in gara).
#[derive(Clone, Debug)]
pub struct Chi {
    pub nome: String,
    pub skin: &'static str,
    pub c: u32,
    /// variante degli abiti (vedi [`crate::models::abiti::Abiti::variante`])
    pub v: u64,
    pub me: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Genere {
    Giorno,
    Settimana,
    Mese,
}

/// La scena di una premiazione: `disegna` a ogni quadro col tempo passato dall'inizio (secondi).
pub struct Festa {
    genere: Genere,
    chi: Vec<Chi>,
    race: Race,
    wd: World,
    ca: Cache,
    pub fr: Frame,
    /// direzione della cinepresa e quando (mese): segue la strada con un po' di ritardo
    cam_h: Option<(f64, f64)>,
    /// podio: dove sta la testa di ognuno, per il cartellino col nome
    pub teste: Vec<(f64, f64)>,
}

fn rnd(i: usize, k: usize) -> f64 {
    let x = ((i as f64 * 12.9898 + k as f64 * 78.233).sin() * 43758.5453).abs();
    x - x.floor()
}

fn coriandoli(fr: &mut Frame, q: f64, n: usize) {
    if q < 0.0 {
        return;
    }
    let (w, h) = (fr.w as f64, fr.h as f64);
    for i in 0..n {
        let x = (rnd(i, 1) * w + (q * 2.0 + i as f64).sin() * 6.0).rem_euclid(w);
        let y = -10.0 + (rnd(i, 2) * h * 1.4 + q * (34.0 + rnd(i, 3) * 40.0)) % (h * 1.4) - h * 0.2;
        // la prima ondata scende dall'alto
        if y <= q * 120.0 {
            fr.rect(x as i64, y as i64, 2, 1 + ((q * 8.0) as i64 + i as i64) % 2, rgb(CONF[i % 7]));
        }
    }
}

/// Scritta grande col bordo scuro, centrata.
fn grande(fr: &mut Frame, s: &str, cx: i64, y: i64, sc: i64, c: u32) {
    let x = cx - text_w(s, sc) / 2;
    let o = (sc / 2).max(1);
    for (a, b) in [(-o, 0), (o, 0), (0, -o), (0, o), (-o, -o), (o, o), (-o, o), (o, -o), (sc, sc + o)] {
        fr.text(s, x + a, y + b, rgb(SCURO), sc);
    }
    fr.text(s, x, y, rgb(c), sc);
}

fn cartellino(fr: &mut Frame, x: f64, y: f64, s: &str, bg: u32) {
    let tw = text_w(s, 1) + 5;
    let (x, y) = (x as i64 - tw / 2, y as i64 - 9);
    fr.rect(x, y, tw, 9, rgb(bg));
    fr.rect(x + tw / 2 - 1, y + 9, 3, 2, rgb(bg));
    fr.text(s, x + 3, y + 2, rgb(0xffffff), 1);
}

/// Il nome con le sole lettere che il carattere a pixel sa scrivere (senza accenti), al più 10.
pub fn nome_px(s: &str) -> String {
    s.to_uppercase()
        .chars()
        .filter_map(|c| match c {
            'À' | 'Á' | 'Â' | 'Ä' | 'Ã' | 'Å' => Some('A'),
            'È' | 'É' | 'Ê' | 'Ë' => Some('E'),
            'Ì' | 'Í' | 'Î' | 'Ï' => Some('I'),
            'Ò' | 'Ó' | 'Ô' | 'Ö' | 'Õ' | 'Ø' => Some('O'),
            'Ù' | 'Ú' | 'Û' | 'Ü' => Some('U'),
            'Ç' => Some('C'),
            'Ñ' => Some('N'),
            ' ' | '-' | '.' | '!' => Some(c),
            c => c.is_ascii_alphanumeric().then_some(c),
        })
        .take(10)
        .collect::<String>()
        .trim()
        .to_string()
}

/// Foto finish: bianco e nero contrastato.
fn grigio(fr: &mut Frame) {
    for p in fr.px.iter_mut() {
        let [r, g, b, _] = p.to_le_bytes().map(|x| x as f64);
        let l = ((0.2126 * r + 0.7152 * g + 0.0722 * b - 128.0) * 1.35 + 134.0).clamp(0.0, 255.0) as u8;
        *p = u32::from_le_bytes([l, l, l, 255]);
    }
}

impl Chi {
    /// Il mezzo; col pilota sceso è vuoto (e chi corre a piedi non lascia niente).
    fn mezzo(&self, sceso: bool) -> SkinOpt {
        SkinOpt {
            skin: self.skin,
            c: self.c,
            v: self.v | if sceso { VUOTO } else { 0 },
            big: true,
            hide: sceso && self.a_piedi(),
            ..Default::default()
        }
    }
    fn pilota(&self, posa: u64, fr: u32) -> SkinOpt {
        SkinOpt {
            skin: "carletto",
            c: self.c,
            v: self.v | IN_PIEDI | posa,
            big: true,
            fr: Some(fr % 8),
            ..Default::default()
        }
    }
    fn a_piedi(&self) -> bool {
        self.skin == "carletto"
    }
    /// quota da cui salta giù
    fn sella(&self) -> f64 {
        if self.a_piedi() {
            0.0
        } else {
            14.0
        }
    }
}

impl Festa {
    /// `chi` dal primo all'ultimo; per il giorno conta solo il primo, per la settimana i primi tre.
    pub fn new(genere: Genere, chi: Vec<Chi>) -> Festa {
        let (env, sky) = match genere {
            Genere::Giorno => (Env::Natura, Sky::Day),
            _ => (Env::Circuito, Sky::Sunset),
        };
        let race = Race::new(if genere == Genere::Mese { chi.len() } else { 0 });
        Festa {
            genere,
            chi,
            race,
            wd: World::new(env, sky),
            ca: Cache::default(),
            fr: Frame::new(0, 0),
            cam_h: None,
            teste: vec![],
        }
    }

    /// Ogni sprite esatto (quadri fermi e confronti).
    pub fn esatta(&mut self) {
        self.ca = Cache::exact();
    }

    /// Il tempo di un quadro solo, con le animazioni ridotte: la fine della scena.
    pub fn fine(&self) -> f64 {
        match self.genere {
            Genere::Giorno => 2.6,
            Genere::Settimana => 6.0,
            Genere::Mese => self.race.real_of(16.5),
        }
    }

    /// Mese: quando compare il nome del vincitore e quando la classifica con «Continua».
    pub fn tempi(&self) -> (f64, f64) {
        (self.race.real_of(14.4), self.race.real_of(15.6))
    }

    /// Mese: tempo reale di un tempo della scena (prove).
    pub fn reale(&self, t: f64) -> f64 {
        self.race.real_of(t)
    }

    /// Un quadro `w`×`h` in `self.fr`; `copre` = pixel coperti dal foglio con i testi, in fondo
    /// (quadro in verticale) o a destra (in orizzontale).
    pub fn disegna(&mut self, w: usize, h: usize, copre: f64, t: f64) {
        if (self.fr.w, self.fr.h) != (w, h) {
            self.fr.resize(w, h);
        }
        if self.chi.is_empty() || w < 8 || h < 8 {
            return;
        }
        self.ca.begin_frame();
        match self.genere {
            Genere::Giorno => self.giorno(w, h, t),
            Genere::Settimana => self.settimana(w, h, copre, t),
            Genere::Mese => self.mese(w, h, if w >= h { copre } else { 0.0 }, t),
        }
    }

    fn sfondo(&mut self, cam: &Camera, t: f64) -> Vec<Item> {
        background(&self.wd, &mut self.fr.px, cam, t);
        let mut it = vec![];
        prop_items(&self.wd, cam, &mut it, t);
        it
    }

    fn chiudi(&mut self, cam: &Camera, it: &mut [Item], t: f64) -> Vec<Drawn> {
        draw_all(&mut self.fr, &self.wd, cam, &mut self.ca, it, t)
    }

    /// Ieri: il mezzo arriva da dietro e si ferma, poi il pilota salta giù e fa festa.
    fn giorno(&mut self, w: usize, h: usize, t: f64) {
        let me = self.wd.t.at(1250.0);
        let f = w as f64 * 0.95;
        let cam = Camera::new(me.x, me.y, 26.0, me.h, 190.0 * 0.95 / 0.82, f, w, h, AZ0, 11.0 * D, 0.0, None);
        let mut it = self.sfondo(&cam, t);
        let p = self.chi[0].clone();
        let (ch, sh) = (me.h.cos(), me.h.sin());
        let at = |x: f64, y: f64| (me.x + ch * x - sh * y, me.y + sh * x + ch * y);
        let k = dec(t / 1.1);
        let giu = t > 1.2;
        let (x, y) = at(-26.0 - 190.0 * (1.0 - k), 8.0);
        let fermo = (k >= 0.995).then_some((t * 4.0) as u32 % 8);
        it.extend(skin_item(&cam, x, y, 0.0, me.h, SkinOpt { fr: fermo, ..p.mezzo(giu) }));
        if giu {
            let q = ((t - 1.2) / 0.45).clamp(0.0, 1.0);
            let (x, y) = at(-20.0 + 52.0 * q, 6.0 - 12.0 * q);
            let hop = if t > 1.7 { ((t - 1.7) * 5.2).sin().abs() * 7.0 } else { 0.0 };
            let z = p.sella() * (1.0 - q) + 20.0 * (q * TAU / 2.0).sin() + hop;
            it.extend(skin_item(&cam, x, y, z, me.h + AZ0 + 0.25, p.pilota(DUE, (t * 8.0) as u32)));
        }
        self.chiudi(&cam, &mut it, t);
        coriandoli(&mut self.fr, t - 1.6, 60);
    }

    /// La settimana: i mezzi arrivano, si girano sotto il podio e i piloti saltano sui gradini, dal
    /// 3° al 1°.
    fn settimana(&mut self, w: usize, h: usize, copre: f64, t: f64) {
        /// gradino: di lato e quanto è alto
        const STEP: [(f64, f64); 3] = [(0.0, 32.0), (-35.0, 22.0), (35.0, 15.0)];
        /// dove si ferma il mezzo e di quanto si gira
        const POSTO: [(f64, f64, f64); 3] = [(84.0, -15.0, 0.5), (54.0, -53.0, 0.62), (54.0, 50.0, -0.62)];
        let base = self.wd.t.at(200.0);
        let hp = base.h;
        let az = -16.0 * D;
        let (ch, sh) = (hp.cos(), hp.sin());
        let at = |x: f64, y: f64| (base.x + ch * x - sh * y, base.y + sh * x + ch * y);
        let alto = h > w;
        let f = (w as f64 * 0.95).min(h as f64 * 1.5);
        let zoom = if alto { 1.38 } else { 1.0 } * misura(w, h);
        let c0 = at(34.0, 0.0);
        let sposta = if alto { (0.0, -copre * 0.25) } else { (-copre * 0.5, h as f64 * 0.08) };
        let cam = Camera::new(c0.0, c0.1, 26.0, hp, f / zoom, f, w, h, az, 14.0 * D, 0.0, Some(sposta));
        let mut it = self.sfondo(&cam, t);
        // il podio è uno sprite a scala fissa: chi ci sta sopra usa la stessa proiezione
        let Some(o0) = cam.proj(base.x, base.y, 0.0) else { return };
        let ks = lod2(o0.s) / o0.s;
        let asse = |a: f64, b: f64, c: f64| {
            let q = at(a * 10.0, b * 10.0);
            let p = cam.proj(q.0, q.1, c * 10.0).unwrap_or(o0);
            ((p.x - o0.x) / 10.0 * ks, (p.y - o0.y) / 10.0 * ks)
        };
        let (jx, jy, jz) = (asse(1.0, 0.0, 0.0), asse(0.0, 1.0, 0.0), asse(0.0, 0.0, 1.0));
        let scr =
            |x: f64, y: f64, z: f64| (o0.x + jx.0 * x + jy.0 * y + jz.0 * z, o0.y + jx.1 * x + jy.1 * y + jz.1 * z);
        let podio = SkinOpt { skin: "podio", c: 0xffffff, fr: Some(0), big: true, tag: 9, ..Default::default() };
        let Some(mut pod) = skin_item(&cam, base.x, base.y, 0.0, hp, podio) else { return };
        pod.d += 20.0;
        let pd = pod.d;
        it.push(pod);
        let n = self.chi.len().min(3);
        self.teste = STEP.iter().take(n).map(|&(y, z)| scr(0.0, y, z + 81.0)).collect();
        for (i, p) in self.chi.iter().take(3).enumerate() {
            let q = t - 0.2 - 0.7 * (n - 1 - i) as f64;
            if q < 0.0 {
                continue;
            }
            let ((yi, hh), (px, py, giro)) = (STEP[i], POSTO[i]);
            // il mezzo: di corsa davanti al podio, si gira verso chi guarda e si ferma
            let k = dec(q / 0.9);
            let g = sm((q - 0.55) / 0.4);
            let (x, y) = at(px, py - 260.0 * (1.0 - k));
            let hd = hp + TAU / 4.0 * (1.0 - g) + (az + giro) * g;
            let giu = q > 1.0;
            let fr = giu.then_some((t * 3.0) as u32 % 8);
            it.extend(skin_item(&cam, x, y, 0.0, hd, SkinOpt { i: i as u32, fr, ..p.mezzo(giu) }));
            if !giu {
                continue;
            }
            // il pilota: dal mezzo al suo gradino, con un salto; il primo continua a saltellare
            let u = ((q - 1.0) / 0.5).min(1.0);
            let e = sm(u);
            let festa = t - 0.2 - 0.7 * (n - 1) as f64 - 1.7;
            let hop = if i == 0 && festa > 0.0 { (festa * 5.2).sin().abs() * 8.0 } else { 0.0 };
            let (lx, ly) = (px * (1.0 - e), py + (yi - py) * e);
            let lz = p.sella() + (hh - p.sella()) * e + 26.0 * (u * TAU / 2.0).sin() + hop;
            let sopra = lx < 15.0;
            let wp = at(lx, ly);
            let posa = if u < 1.0 || i == 0 { DUE } else { UNA };
            let ritmo = if i == 0 { 9.0 } else { 6.0 };
            let o = SkinOpt {
                at: Some(scr(lx, ly, lz)),
                gat: Some(scr(lx, ly, if sopra { hh } else { 0.0 })),
                gz: if sopra { hh } else { 0.0 },
                gon: sopra.then_some((9, [1, 0, 2][i])),
                gsc: if sopra { 0.7 } else { 1.0 },
                tag: 1 + i as u32,
                ..p.pilota(posa, (t * ritmo) as u32 + i as u32 * 3)
            };
            if let Some(mut s) = skin_item(&cam, wp.0, wp.1, lz, hp + az, o) {
                if sopra {
                    s.d = pd - 2.0;
                }
                it.push(s);
            }
        }
        self.chiudi(&cam, &mut it, t);
        coriandoli(&mut self.fr, t - 1.7 - 0.7 * (n - 1) as f64, 170);
    }

    /// Il mese: la gara, dal semaforo al vincitore.
    fn mese(&mut self, w: usize, h: usize, lato: f64, real: f64) {
        let (t, foto) = self.race.warp(real);
        let (wf, hf) = (w as f64, h as f64);
        let tl = self.wd.t.l;
        let hw = self.wd.t.hw;
        let s0 = (30.0 - 0.92 * K).rem_euclid(tl);
        let sof = |x: f64, t: f64| s0 + (x + dist(t)) * K;
        let dof = |l: f64| (0.5 - l) * 2.0 * (hw - 16.0);
        let (cx, cl, z) = self.race.cam(t);
        let tp = self.wd.t.pt(sof(cx, t), dof(cl));
        let want = self.wd.t.at(sof(cx, t) + 50.0).h;
        let hh = match self.cam_h {
            Some((c, a)) if (0.0..0.5).contains(&(real - a)) => {
                let d = want - c;
                c + d.sin().atan2(d.cos()) * (1.0 - 0.65f64.powf((real - a) * 20.0))
            }
            _ => want,
        };
        self.cam_h = Some((hh, real));
        let alto = h > w;
        let f = (wf * 0.95).min(hf * 1.5);
        let vic = sm((t - 14.4) / 0.5);
        let scossa = self.race.scossa(t) * 0.5;
        let su = if alto { 18.0 + 22.0 * vic } else { 10.0 * vic } * hf / 430.0;
        let el = if alto { (24.0 - 11.0 * vic) * D } else { EL0 };
        let dist_cam = f / (z * if alto { 0.72 } else { 0.62 } * misura(w, h));
        let sposta = Some(((t * 91.0).sin() * scossa - lato * 0.5 * vic, (t * 77.0).cos() * scossa - su));
        let cam = Camera::new(tp.x, tp.y, 14.0 + 10.0 * vic, hh, dist_cam, f, w, h, AZ0, el, 0.0, sposta);
        let mut it = self.sfondo(&cam, t);
        // la riga della griglia e il traguardo a scacchi
        for (s, cols, sq) in [(sof(0.92, 0.0), 1, 6.0), (sof(0.86, FIN), 3, 10.0)] {
            for j in 0..cols {
                for i in 0..(2.0 * hw / sq).ceil() as i32 {
                    let d0 = -hw + i as f64 * sq;
                    let d1 = (d0 + sq).min(hw);
                    let q: Vec<[f64; 2]> = [(0, d0), (0, d1), (1, d1), (1, d0)]
                        .iter()
                        .filter_map(|&(a, d)| {
                            let p = self.wd.t.pt(s + (j + a) as f64 * sq, d);
                            cam.proj(p.x, p.y, 0.0).map(|p| [p.x, p.y])
                        })
                        .collect();
                    if q.len() == 4 {
                        let nero = cols > 1 && (i + j) & 1 == 1;
                        self.fr.pfill(&q, rgb(if nero { SCURO } else { 0xf4f6f8 }), 1.0, false);
                    }
                }
            }
        }
        let sbuffo = |it: &mut Vec<Item>, x: f64, y: f64, z: f64, r: f64, c: u32, a: f64| {
            if let Some(p) = cam.proj(x, y, z) {
                it.push(Item::fx(p.d - 0.1, vec![Prim::Ell(p.x, p.y, r * p.s, r * p.s * 0.9, rgb(c), a.max(0.0))]));
            }
        };
        let mut fxs = vec![];
        let mut colpito = None;
        for (k, (p, r)) in self.chi.iter().zip(&self.race.racers).enumerate() {
            let dove = |t: f64| {
                let (x, l) = kf(&r.k, t);
                self.wd.t.pt(sof(x, t), dof(l))
            };
            let a = dove(t);
            let a_s = sof(kf(&r.k, t).0, t);
            let age = t - r.te;
            let (mut yaw, mut shade) = (0.0, 0.0);
            if matches!(r.role, Role::Crash(_)) && age > 0.0 {
                // testacoda, fumo e (il primo) una fiammata
                yaw = r.sp * (age * TAU * 0.85 + dec(age / 1.2) * TAU * 0.7);
                for i in 0..16 {
                    let tb = i as f64 * 0.07;
                    let q = (age - tb) / 1.8;
                    if !(0.0..=1.0).contains(&q) {
                        continue;
                    }
                    let b = dove(r.te + tb);
                    let (x, y) = (b.x - b.h.cos() * 40.0 * q, b.y - b.h.sin() * 40.0 * q);
                    let c = [0x8d939c, 0xd7dade, 0xa8adb5][i % 3];
                    sbuffo(&mut it, x, y, 6.0 + 26.0 * q, 5.0 + 16.0 * q, c, 0.8 * (1.0 - q));
                }
                if r.role == Role::Crash(0) && age < 0.6 {
                    let c = if age < 0.15 {
                        0xffd24a
                    } else if age < 0.35 {
                        0xff8a1e
                    } else {
                        0x6b6f78
                    };
                    for i in 0..9 {
                        let an = i as f64 * 2.4;
                        let q = 24.0 * dec(age / 0.4) * (0.5 + rnd(i, 1) * 0.6);
                        let (x, y) = (a.x + an.cos() * q * 0.6, a.y + an.sin() * q * 0.6);
                        sbuffo(&mut it, x, y, 10.0 + q * 0.5, 7.0 + q * 0.4, c, 1.0 - age / 0.7);
                    }
                }
            }
            let zap = r.role == Role::Zap && age > 0.0 && age < 1.7;
            if zap {
                shade = 0.3 * ((t * 18.0) as i64 % 2) as f64;
            }
            if r.role == Role::Zap {
                colpito = Some((a.x, a.y, age));
            }
            // il fumo della partenza
            if t > 3.4 && t < 4.6 {
                for i in 0..3 {
                    let q = ((t - 3.4) * 2.0 + i as f64 / 3.0) % 1.0;
                    let b = 30.0 + q * 50.0;
                    let v = 0.6 * (1.0 - q) * (1.0 - (t - 3.4) / 1.2);
                    sbuffo(&mut it, a.x - a.h.cos() * b, a.y - a.h.sin() * b, 4.0, 4.0 + 10.0 * q, 0xd7dade, v);
                }
            }
            let tag = k as u32 + 1;
            fxs.push(fx::FxCar {
                tag,
                skin: p.skin,
                i: k as u32,
                v: p.v,
                big: true,
                fr: (t < 3.4).then_some(0),
                yaw,
                x: a.x,
                y: a.y,
                h: a.h,
                pos: a_s,
                c: p.c,
                zap,
                chute: r.role == Role::Chute && age > 0.0,
                fx: if k == 0 && t > 11.4 { fx::GOLD } else { 0 },
                level: 1.0,
                seed: k as u32,
                ..Default::default()
            });
            let o = SkinOpt { i: k as u32, yaw, shade, fr: (t < 3.4).then_some(0), tag, ..p.mezzo(false) };
            it.extend(skin_item(&cam, a.x, a.y, 0.0, a.h, o));
        }
        fx::items(&cam, &fxs, t, &mut it);
        let dr = self.chiudi(&cam, &mut it, t);
        let fr = &mut self.fr;
        fx::overlays(fr, &cam, &fxs, &dr, t);
        if let Some((x, y, age)) = colpito.filter(|c| c.2 > 0.0 && c.2 < 0.35) {
            if let Some(p) = cam.proj(x, y, 10.0) {
                fulmine(fr, p.x, p.y, t);
            }
            if age < 0.06 {
                fr.rect_a(0, 0, w as i64, h as i64, rgb(0xffffff), 0.7);
            }
        }
        // nomi: tutti sulla griglia, poi solo chi si gioca la vittoria
        let griglia = t > 0.2 && t < 3.5;
        let testa = t > 9.3 && t < 13.35;
        let mut capi: Vec<(usize, f64, i64)> = dr
            .iter()
            .filter(|d| (1..=self.chi.len() as u32).contains(&d.tag))
            .map(|d| (d.tag as usize - 1, d.x, d.bounds().1))
            .collect();
        capi.sort_by(|a, b| a.1.total_cmp(&b.1));
        let mut messi: Vec<(f64, i64)> = vec![];
        for (k, x, mut y) in capi {
            if !(griglia || testa && k < 3) {
                continue;
            }
            while messi.iter().any(|(a, b)| (a - x).abs() < 34.0 && (b - y).abs() < 11) {
                y -= 11;
            }
            messi.push((x, y));
            let p = &self.chi[k];
            let nome = nome_px(&p.nome);
            let m = text_w(&nome, 1) as f64 / 2.0 + 4.0;
            if !nome.is_empty() {
                let bg = if p.me { 0x2b6fd6 } else { SCURO };
                cartellino(fr, x.clamp(m, (wf - m).max(m)), y as f64 - 3.0, &nome, bg);
            }
            for &(tp, _, s) in self.race.pass.iter().filter(|q| q.1 == k && t > q.0 && t < q.0 + 1.0) {
                grande(fr, s, x as i64 + 26, y - 6 - ((t - tp) * 6.0) as i64, 2, 0x3fd16a);
            }
        }
        // semaforo, via, foto finish
        let cx = w as i64 / 2;
        let y0 = (hf * 0.22) as i64;
        if t > 2.1 && t < 4.0 {
            let accese = if t < 3.4 { ((t - 2.1) / 0.25) as i64 + 1 } else { 0 };
            fr.rect(cx - 34, y0 - 7, 68, 14, rgb(SCURO));
            for i in 0..5 {
                let c = if t >= 3.4 {
                    0x3a404b
                } else if i < accese {
                    0xff3b30
                } else {
                    0x4a1414
                };
                fr.pell((cx - 26 + i * 13) as f64, y0 as f64, 4.0, 4.0, rgb(c), 1.0, None);
            }
        }
        if t > 3.4 && t < 4.3 {
            grande(fr, "VIA!", cx, (hf * 0.32) as i64, if t < 3.55 { 6 } else { 5 }, 0x3fd16a);
        }
        if foto {
            grigio(fr);
            grande(fr, "FOTO FINISH", cx, y0, if w < 160 { 2 } else { 3 }, 0xffffff);
        }
        coriandoli(fr, t - 14.4, 160);
    }
}

fn fulmine(fr: &mut Frame, px: f64, py: f64, t: f64) {
    let seme = (t * 20.0) as usize;
    let (mut x, mut y) = (px + 18.0, -4.0);
    for i in 1..=9 {
        let u = i as f64 / 9.0;
        let zig = if i < 9 { (rnd(i, seme) - 0.5) * 26.0 } else { 0.0 };
        let (nx, ny) = (px + 18.0 * (1.0 - u) + zig, py * u);
        for o in -2..=2 {
            let c = rgb(if o == 0 { 0xffffff } else { 0x9fe6ff });
            fr.line(x + o as f64, y, nx + o as f64, ny, c, 1.0, false);
        }
        (x, y) = (nx, ny);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gente(n: usize) -> Vec<Chi> {
        (0..n)
            .map(|i| Chi {
                nome: format!("Tizio {i}"),
                skin: crate::models::SKINS[i * 7 % 31],
                c: 0xe53935,
                v: 0,
                me: i == 1,
            })
            .collect()
    }

    #[test]
    fn nomi_senza_accenti_e_corti() {
        assert_eq!(nome_px("Nicolò"), "NICOLO");
        assert_eq!(nome_px("Maria Chiara Rossi"), "MARIA CHIA");
        assert_eq!(nome_px("🦆"), "");
    }

    #[test]
    fn ogni_scena_si_disegna_a_ogni_misura() {
        for (g, n, t1) in [(Genere::Giorno, 1, 3.0), (Genere::Settimana, 1, 4.0), (Genere::Settimana, 3, 5.0)] {
            for (w, h) in [(96, 42), (100, 215), (160, 100)] {
                let mut f = Festa::new(g, gente(n));
                let mut t = 0.0;
                while t < t1 {
                    f.disegna(w, h, 30.0, t);
                    t += 0.5;
                }
                assert_eq!(f.fr.px.len(), w * h);
                if g == Genere::Settimana {
                    assert_eq!(f.teste.len(), n);
                    // il primo sta più in alto di tutti
                    assert!(f.teste.iter().skip(1).all(|p| p.1 > f.teste[0].1));
                }
            }
        }
        for n in [2, 5, 14] {
            let mut f = Festa::new(Genere::Mese, gente(n));
            let mut t = 0.0;
            while t < f.fine() {
                f.disegna(80, 170, 0.0, t);
                t += 0.9;
            }
            let (a, b) = f.tempi();
            assert!(a < b && b < f.fine());
        }
    }

    #[test]
    fn foto_finish_in_bianco_e_nero() {
        let mut f = Festa::new(Genere::Mese, gente(3));
        f.disegna(80, 170, 0.0, f.reale(FIN) + 0.4);
        // tutto grigio tranne il bordo della scritta
        assert!(f.fr.px.iter().all(|p| {
            let [r, g, b, _] = p.to_le_bytes();
            r == g && g == b || *p == rgb(SCURO)
        }));
    }

    /// Un colore di vestito che si vede solo se il pilota c'è: sceso, sul mezzo non resta nessuno.
    #[test]
    fn mezzo_vuoto_quando_il_pilota_scende() {
        for k in crate::models::SKINS {
            let Some(m) = crate::models::model(k) else { continue };
            assert!(m(0x888888, 0, VUOTO).len() <= m(0x888888, 0, 0).len(), "{k}");
        }
    }
}
