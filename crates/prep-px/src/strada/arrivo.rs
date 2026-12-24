//! L'arrivo della squadra, sulla strada vera e coi posti attraversati davvero. Tre modi:
//! si vola via e la strada fatta si accende; ci si ferma lì a lasciare le lanterne; si guardano
//! le foto del viaggio. Vale per qualunque meta: niente è scritto a mano. Mai una classifica.

use super::carta::{etichetta, in_fila, Carta};
use super::dati::Scena;
use super::muri::vedi;
use super::testo::{accorcia, insegna, largo3, scrivi3};
use super::{Mezzo, Modo, Strada};
use crate::canvas::{rgb, Frame};
use crate::draw::{skin_item, Cache, Item, Pezzo, SkinOpt};
use crate::js::hash;
use crate::models::abiti::IN_PIEDI;
use crate::regia::sm;
use crate::scene::{h2, Camera};
use crate::sol::{mix, Sky, PI, V3};
use std::rc::Rc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Come {
    Vola,
    Lanterne,
    Ricordi,
}

/// Quanto dura ognuno; dopo resta vivo finché non si tocca «Continua».
pub fn durata(c: Come) -> f64 {
    match c {
        Come::Vola => 12.5,
        Come::Lanterne => 9.0,
        Come::Ricordi => 7.4,
    }
}

const VUOTO: u64 = 1;
const DUE: u64 = 1 << 61;
/// Quando si ferma l'ultimo mezzo.
const FERMI: f64 = 2.3;
const LANTERNE: [u32; 4] = [0xffb84a, 0xff9a3c, 0xffd06a, 0xff8448];

/// Un momento del viaggio: metro e che cosa c'era.
#[derive(Clone, Debug)]
pub struct Momento {
    pub m: f64,
    pub nome: String,
    peso: f64,
}

struct Foto {
    fr: Frame,
    nome: String,
    km: String,
}

pub struct Arrivo {
    pub come: Come,
    chi: Vec<Mezzo>,
    nomi: Vec<String>,
    /// metro in cui ci si ferma
    m: f64,
    lato: f64,
    carta: Option<Carta>,
    momenti: Vec<Momento>,
    foto: Vec<Foto>,
    da: Frame,
    cielo: Sky,
    cambio: f64,
}

/// I posti più belli della strada, al più `n`, in ordine di viaggio.
pub fn momenti(st: &Strada, n: usize) -> Vec<Momento> {
    let t = &st.t;
    let mut v: Vec<Momento> = vec![];
    let mut metti =
        |m: f64, nome: &str, peso: f64| v.push(Momento { m: m.clamp(40.0, t.m - 40.0), nome: insegna(nome), peso });
    // il mare: il pezzo più lungo da cui si vede
    for lungomare in [true, false] {
        let (mut da, mut meglio) = (None, (0.0, 0.0));
        let mut m = 0.0;
        while m < t.m {
            let p = t.pezzo(m);
            let si = !p.galleria
                && (p.scena == Scena::Lungomare) == lungomare
                && [true, false].iter().any(|l| t.riva(m, *l).is_some_and(|r| r.1 < 160.0));
            match (si, da) {
                (true, None) => da = Some(m),
                (false, Some(a)) => {
                    if m - a > meglio.1 - meglio.0 {
                        meglio = (a, m);
                    }
                    da = None;
                }
                _ => {}
            }
            m += 40.0;
        }
        if meglio.1 - meglio.0 > 200.0 {
            metti(
                (meglio.0 + meglio.1) / 2.0,
                if lungomare { "Lungomare" } else { "Sul mare" },
                if lungomare { 10.0 } else { 7.0 },
            );
        }
    }
    // gallerie e ponti: i più lunghi, coi loro nomi
    for (gal, peso) in [(true, 6.0), (false, 8.0)] {
        let mut gr: Vec<(f64, f64, String)> = vec![];
        for p in t.pezzi.iter().filter(|p| if gal { p.galleria } else { p.ponte }) {
            match gr.last_mut() {
                Some(u) if p.da - u.1 < 15.0 => u.1 = p.a,
                _ => gr.push((p.da, p.a, p.nome.clone())),
            }
        }
        if let Some(g) = gr
            .into_iter()
            .filter(|g| g.1 - g.0 > 120.0 && g.0 > 150.0)
            .max_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)))
        {
            let l = g.2.to_lowercase();
            let suo = if gal { l.contains("galler") } else { l.contains("ponte") || l.contains("viadotto") };
            let nome = if suo {
                g.2
            } else if gal {
                "In galleria".into()
            } else {
                "Sul ponte".into()
            };
            metti(if gal { g.0 - 22.0 } else { (g.0 + g.1) / 2.0 }, &nome, peso);
        }
    }
    // il paese più vivo e il bosco più grande
    let neg: Vec<f64> = t.cose.iter().filter(|c| super::palazzi::genere(&c.k).is_some()).map(|c| c.s).collect();
    if let Some((m, _)) = neg
        .iter()
        .map(|a| (*a, neg.iter().filter(|b| (*a - **b).abs() < 250.0).count()))
        .max_by_key(|a| a.1)
        .filter(|a| a.1 > 3)
    {
        metti(m, "Fra i negozi", 5.0);
    }
    if let Some(f) = t
        .fondi
        .iter()
        .filter(|f| f.ter == super::colori::Terreno::Bosco)
        .max_by(|a, b| (a.a - a.da).total_cmp(&(b.a - b.da)))
    {
        let m = (f.da + f.a) / 2.0;
        if !t.pezzo(m).galleria {
            metti(m, "Nel bosco", 4.0);
        }
    }
    if let Some(p) = t
        .pezzi
        .iter()
        .filter(|p| p.scena == Scena::Autostrada && !p.galleria)
        .max_by(|a, b| (a.a - a.da).total_cmp(&(b.a - b.da)))
    {
        metti((p.da + p.a) / 2.0, if p.sigla.is_empty() { "Autostrada" } else { &p.sigla }, 4.5);
    }
    for k in 1..=6 {
        let m = t.m * k as f64 / 7.0;
        if !t.pezzo(m).galleria {
            let n = &t.pezzo(m).nome;
            metti(m, if n.is_empty() { "In viaggio" } else { n }, 1.0);
        }
    }
    v.sort_by(|a, b| b.peso.total_cmp(&a.peso));
    let mut o: Vec<Momento> = vec![];
    for q in v {
        if o.len() < n && q.m < t.m - 700.0 && !o.iter().any(|p| (p.m - q.m).abs() < t.m * 0.035) {
            o.push(q);
        }
    }
    o.sort_by(|a, b| a.m.total_cmp(&b.m));
    o
}

/// Dove ci si ferma: il posto più bello dell'ultimo pezzo, sennò in fondo.
fn meta(st: &Strada) -> f64 {
    let t = &st.t;
    let fine = (t.m - 70.0).max(t.m * 0.5);
    let mut k = (0.0, fine);
    let mut m = (t.m - 2600.0).max(t.m * 0.5);
    while m < fine {
        let p = t.pezzo(m);
        if !p.galleria && !p.ponte {
            let mare = [true, false].iter().filter_map(|l| t.riva(m, *l)).map(|r| r.1).fold(1e9, f64::min);
            // davanti al mare, e senza case di mezzo
            let s = st.u(m);
            let sin = t.riva(m, true).map_or(1e9, |r| r.1) < t.riva(m, false).map_or(1e9, |r| r.1);
            let chiuso = st.palazzi.iter().any(|p| p.sinistra == sin && p.s1 > s - 330.0 && p.s0 < s + 330.0);
            let v = if mare < 170.0 {
                if chiuso {
                    1.2
                } else {
                    3.0
                }
            } else {
                0.0
            } + (m - t.m) / 2600.0;
            if v > k.0 {
                k = (v, m);
            }
        }
        m += 40.0;
    }
    k.1
}

#[derive(Debug)]
struct Lanterna {
    p: V3,
    c: u32,
    /// quanto è grande e quanto è accesa
    k: f64,
    t: f64,
    specchio: bool,
}

impl Pezzo for Lanterna {
    fn disegna(&self, fr: &mut Frame, c: &Camera, _: &mut Cache, _: Sky) {
        let suolo = c.terra(self.p[0], self.p[1]);
        let Some(v) = vedi(c, [self.p[0], self.p[1], self.p[2] + suolo]) else { return };
        let s = c.f / v[2] * self.k;
        let (x, y) = (v[0], v[1]);
        let vivo = 0.82 + 0.18 * (self.t * 5.0 + self.p[0]).sin();
        let col = rgb(self.c);
        if self.specchio {
            // la scia di luce sull'acqua
            if let Some(q) = vedi(c, [self.p[0], self.p[1], suolo - self.p[2] * 0.5]) {
                for i in 0..5 {
                    let w = (s * (7.0 - i as f64)).round().max(1.0) as i64;
                    let dx = ((self.t * 2.0 + i as f64 * 1.7).sin() * 1.3).round() as i64;
                    fr.rect_a(q[0] as i64 - w / 2 + dx, q[1] as i64 + i * 2, w, 1, col, 0.34 - i as f64 * 0.05);
                }
            }
        }
        for (r, a) in [(26.0, 0.10), (17.0, 0.16)] {
            fr.pell(x, y, r * s, r * s, col, a * vivo, None);
        }
        let (w, h) = ((s * 11.0).round().max(1.0) as i64, (s * 15.0).round().max(2.0) as i64);
        let (x0, y0) = (x.round() as i64 - w / 2, y.round() as i64 - h / 2);
        for j in 0..h {
            // più larga in alto, più calda in basso
            let q = j as f64 / h as f64;
            let r = (w as f64 * 0.16 * q).round() as i64 + (j == 0 && w > 3) as i64;
            fr.rect(x0 + r, y0 + j, (w - 2 * r).max(1), 1, rgb(mix(mix(self.c, 0xc8481c, 0.35), 0xfff2b8, q * vivo)));
        }
    }
}

impl Arrivo {
    /// `chi` è in ordine d'arrivo; `m` sono i metri fatti nel giorno, ritorno compreso.
    pub fn new(come: Come, st: &Strada, chi: Vec<Mezzo>, nomi: Vec<String>) -> Arrivo {
        let mut mo = momenti(st, 4);
        let m = meta(st);
        mo.push(Momento { m, nome: "Arrivati!".into(), peso: 0.0 });
        Arrivo {
            come,
            chi,
            nomi,
            m,
            lato: 0.0,
            carta: None,
            momenti: mo,
            foto: vec![],
            da: Frame::new(1, 1),
            cielo: st.sky,
            cambio: -9.0,
        }
    }

    /// Un quadro al secondo `t` dall'inizio. Il primo quadro prepara la scena.
    pub fn quadro(&mut self, st: &mut Strada, cache: &mut Cache, fr: &mut Frame, t: f64) {
        let prima = st.vuota;
        st.vuota = true;
        match self.come {
            Come::Vola => self.vola(st, cache, fr, t),
            Come::Lanterne => self.lanterne(st, cache, fr, t),
            Come::Ricordi => self.ricordi(st, cache, fr, t),
        }
        st.vuota = prima;
    }

    /// Prepara: si va alla meta e si guarda dalla parte più bella.
    fn posa(&mut self, st: &mut Strada) {
        if self.lato == 0.0 {
            st.passo(0.0, 0.0);
            st.passo(self.m, 0.0);
            self.lato = st.lato();
        }
        st.passo(self.m, 0.0);
        st.guarda(self.lato);
    }

    /// Il bordo dove si parcheggia, dalla parte lontana da chi guarda.
    fn bordo(&self, st: &Strada) -> f64 {
        let z = st.sez_u(st.u(self.m));
        if self.lato < 0.0 {
            z.sx
        } else {
            -z.dx
        }
    }

    /// I mezzi che arrivano e si fermano in fila sul bordo; poi, se `giu`, scendono i piloti.
    fn squadra(&self, st: &Strada, c: &Camera, t: f64, giu: bool, items: &mut Vec<Item>) -> Vec<V3> {
        let n = self.chi.len();
        let sg = -self.lato.signum();
        let b = self.bordo(st).abs();
        let mut mani = vec![];
        for (i, m) in self.chi.iter().enumerate() {
            let posto = (n as f64 - 1.0) / 2.0 - i as f64;
            let fine = st.u(self.m) + posto * 58.0;
            let tf = 1.3 + (FERMI - 1.3) * i as f64 / n.max(2) as f64;
            let u = (t / tf).min(1.0);
            let s = (fine - 900.0 * (1.0 - u).powf(2.2)).max(20.0);
            let e = sm((u - 0.55) / 0.45);
            let d = sg * (b * (0.35 + 0.65 * e) - 13.0 * e);
            let p = st.geo.pt(s, d);
            let sceso = giu && t > tf + 0.35;
            let piedi = m.skin == "carletto";
            if !(sceso && piedi) {
                let yaw = sg * 0.35 * (e * PI).sin();
                let o = SkinOpt {
                    skin: m.skin,
                    c: m.c,
                    v: m.v | (sceso as u64 * VUOTO),
                    i: i as u32,
                    fr: (u >= 1.0).then_some(0),
                    yaw,
                    tag: 40 + i as u32,
                    ..Default::default()
                };
                items.extend(skin_item(c, p.x, p.y, 0.0, p.h, o));
            }
            // il pilota scende e va al bordo, a guardare fuori
            let q = ((t - tf - 0.35) / 0.8).clamp(0.0, 1.0);
            let k = sm(q);
            let (s1, d1) = (fine - 30.0, sg * (b - 22.0));
            let (s, d) = (s + (s1 - s) * k, d + (d1 - d) * k);
            let festa = t > FERMI + 2.0;
            let hop = if festa { ((t * 5.0 + i as f64).sin().max(0.0)) * 3.5 } else { 0.0 };
            let z = if piedi { 0.0 } else { 13.0 * (1.0 - k) } + (q * PI).sin() * 10.0 + hop;
            let p = st.geo.pt(s, d);
            mani.push([p.x, p.y, 40.0]);
            if !sceso {
                continue;
            }
            let su = t > FERMI + 1.1;
            let o = SkinOpt {
                skin: "carletto",
                c: m.c,
                v: m.v | IN_PIEDI | if su { DUE } else { 0 },
                fr: Some(if q < 1.0 { (t * 14.0) as u32 % 8 } else { 0 }),
                tag: 20 + i as u32,
                ..Default::default()
            };
            items.extend(skin_item(c, p.x, p.y, z, p.h + sg * PI / 2.0, o));
        }
        mani
    }

    /// Il cielo cambia: dal quadro di prima a quello nuovo in poco meno di un secondo.
    fn luce(&mut self, st: &mut Strada, sky: Sky, fr: &Frame, t: f64) {
        if self.cielo != sky {
            self.da = fr.clone();
            self.cambio = t;
            self.cielo = sky;
        }
        st.cielo(sky);
    }

    fn sfuma(&self, fr: &mut Frame, t: f64, dura: f64) {
        let k = ((t - self.cambio) / dura).clamp(0.0, 1.0);
        if k >= 1.0 || self.da.px.len() != fr.px.len() {
            return;
        }
        for (p, q) in fr.px.iter_mut().zip(&self.da.px) {
            *p = crate::canvas::blend(*q, *p, k);
        }
    }

    /// La ripresa della sosta: di fianco alla strada, chi guarda sta dietro alla squadra.
    fn ripresa(&self, st: &Strada, w: usize, h: usize, t: f64, sale: f64) -> Camera {
        let sg = -self.lato.signum();
        let a = st.geo.pt(st.u(self.m), self.bordo(st));
        let fo = (w as f64 * 0.95).min(h as f64 * 1.1);
        // tutta la squadra dentro il quadro
        let largo = 74.0 + 58.0 * self.chi.len() as f64;
        let dist = (fo * largo / w as f64).max(fo * 0.9) * (1.12 - 0.12 * sm(t / 4.0));
        let az = -sg * (PI / 2.0 + 0.34 - 0.16 * sm(t / 7.0));
        let el = 0.17 + 0.05 * sale;
        Camera::new(
            a.x,
            a.y,
            26.0,
            a.h,
            dist,
            fo,
            w,
            h,
            az,
            el,
            0.0,
            Some((sg * w as f64 * 0.06 * sale.max(sm((t - FERMI) / 1.0)), h as f64 * (0.08 + 0.17 * sale))),
        )
        .sopra(&st.rilievo_a(st.u(self.m)), a.x, a.y)
    }

    fn lanterne(&mut self, st: &mut Strada, cache: &mut Cache, fr: &mut Frame, t: f64) {
        self.posa(st);
        let sky = if t < 1.7 {
            Sky::Day
        } else if t < 3.7 {
            Sky::Sunset
        } else {
            Sky::Night
        };
        self.luce(st, sky, fr, t);
        let c = self.ripresa(st, fr.w, fr.h, t, sm((t - 3.4) / 3.2));
        let mut items = vec![];
        let mani = self.squadra(st, &c, t, true, &mut items);
        let sg = -self.lato.signum();
        let i = st.camp(st.u(self.m));
        let mare = st.riva_i(i, sg > 0.0).1;
        // la lanterna di ognuno, poi quelle di chi abita lì
        for (i, p) in mani.iter().enumerate() {
            let e = t - FERMI - 1.1 - 0.35 * i as f64;
            if t < FERMI + 1.1 {
                continue;
            }
            let v = e.max(0.0);
            let su = 52.0 + 26.0 * v.powf(1.25) * (1.0 + 0.15 * hash(i as f64));
            let fuori = 30.0 * v.min(5.0);
            let a = st.geo.at(st.u(self.m));
            let (ox, oy) = (-a.h.sin() * sg * fuori, a.h.cos() * sg * fuori);
            let dx = 6.0 * (t * 0.8 + i as f64 * 2.0).sin();
            let z = (su).min(255.0 + 34.0 * hash(i as f64 * 3.0) + 5.0 * (t * 0.9 + i as f64).sin());
            let q = [p[0] + ox.clamp(-900.0, 900.0) + dx, p[1] + oy.clamp(-900.0, 900.0), z];
            let col = mix(self.chi[i].c, 0xffc860, 0.55);
            let l = Lanterna { p: q, c: col, k: 1.7, t, specchio: false };
            if let Some(d) = c.proj(q[0], q[1], q[2]) {
                items.push(Item::pezzo(d.d, Rc::new(l)));
            }
        }
        for i in 0..64 {
            let r = |k: f64| hash(i as f64 * 7.0 + k);
            let e = t - FERMI - 2.0 - 3.6 * r(1.0);
            if e < 0.0 {
                continue;
            }
            let d = 420.0 + 2600.0 * r(2.0);
            let s = st.u(self.m) + (r(3.0) - 0.5) * (d * 1.5 + 500.0);
            let base = st.geo.at(st.u(self.m));
            let (al, fu) = (s - st.u(self.m), sg * (self.bordo(st).abs() + d));
            let p = [
                base.x + base.h.cos() * al - base.h.sin() * fu,
                base.y + base.h.sin() * al + base.h.cos() * fu,
                (20.0 + d * (0.05 + 0.04 * r(4.0)) * e).min(d * (0.10 + 0.42 * r(5.0)) + 60.0)
                    + 6.0 * (t * 0.7 + r(6.0) * 9.0).sin(),
            ];
            let l =
                Lanterna { p, c: LANTERNE[(r(7.0) * 4.0) as usize % 4], k: 2.0, t, specchio: mare < 1e8 && d > mare };
            if let Some(q) = c.proj(p[0], p[1], p[2]) {
                items.push(Item::pezzo(q.d, Rc::new(l)));
            }
        }
        let dr = st.quadro(fr, cache, &c, Modo::Segui, &[], t, items);
        self.sfuma(fr, t, 0.9);
        if t > FERMI + 1.4 {
            for d in dr.iter().filter(|d| (20..40).contains(&d.tag)) {
                if let Some(n) = self.nomi.get(d.tag as usize - 20) {
                    etichetta(fr, d, n);
                }
            }
        }
    }

    fn vola(&mut self, st: &mut Strada, cache: &mut Cache, fr: &mut Frame, t: f64) {
        const SU: f64 = 2.1;
        const NUVOLE: f64 = 4.2;
        const LUCE: f64 = 5.6;
        const CORRE: f64 = 3.0;
        let (w, h) = (fr.w, fr.h);
        if t < NUVOLE {
            self.posa(st);
            self.luce(st, Sky::Day, fr, t);
            let c0 = self.ripresa(st, w, h, t.min(SU), 0.0);
            let k = sm((t - SU) / (NUVOLE - SU));
            let c = if k > 0.0 {
                let sg = -self.lato.signum();
                let a = st.geo.pt(st.u(self.m), self.bordo(st) * (1.0 - k));
                let fo = (w as f64 * 0.95).min(h as f64 * 1.1);
                let d0 = (fo * (74.0 + 58.0 * self.chi.len() as f64) / w as f64).max(fo * 0.9)
                    * (1.12 - 0.12 * sm(SU / 4.0));
                let az = -sg * (PI / 2.0 + 0.34 - 0.16 * sm(SU / 7.0)) * (1.0 - k) - sg * k * PI;
                let sh = h as f64 * 0.08 * (1.0 - k);
                Camera::new(
                    a.x,
                    a.y,
                    26.0 * (1.0 - k),
                    a.h,
                    d0 * (1.0 + 7.0 * k * k),
                    fo,
                    w,
                    h,
                    az,
                    0.17 + 1.12 * k,
                    0.0,
                    Some((0.0, sh)),
                )
                .sopra(&st.rilievo_a(st.u(self.m)), a.x, a.y)
            } else {
                c0
            };
            let mut items = vec![];
            self.squadra(st, &c, t, false, &mut items);
            st.quadro(fr, cache, &c, if k > 0.12 { Modo::Alto } else { Modo::Segui }, &[], t, items);
            nuvole(fr, ((t - 3.3) / (NUVOLE - 3.3)).clamp(0.0, 1.0), t);
            return;
        }
        // di sera, dall'alto: tutta la strada fatta
        st.cielo(Sky::Night);
        let carta = self.carta.get_or_insert_with(|| {
            // i colori del giorno abbassati a un blu di sera, con le luci accese dei paesi
            let notte = Carta::fatta(st, w, h, false);
            st.cielo(Sky::Day);
            let mut c = Carta::fatta(st, w, h, false);
            st.cielo(Sky::Night);
            c.sera(&notte);
            c
        });
        // in fila indiana, nell'ordine d'arrivo; in fondo si gira e si torna sulla stessa strada,
        // ognuno fin dove l'hanno portato i suoi chilometri
        let m = st.t.m;
        let gap = carta.passo_fila();
        let fin = in_fila(&self.chi.iter().map(|q| q.m).collect::<Vec<_>>(), gap);
        let tutta = fin.iter().enumerate().map(|(i, f)| f + (i + 1) as f64 * gap).fold(m, f64::max);
        let dura = CORRE * (tutta / m).min(1.9);
        let testa = sm((t - LUCE) / dura) * tutta;
        let fatti = |i: usize| {
            // ci si ferma piano, non di colpo
            let (v, f) = (testa - i as f64 * gap, fin[i]);
            let k = gap * 0.8;
            let e = ((f - v) / k).clamp(-1.0, 1.0);
            if e >= 1.0 {
                v
            } else if e <= -1.0 {
                f
            } else {
                f - k * (1.0 + e).powi(2) / 4.0
            }
        };
        let primo = (0..self.chi.len()).map(fatti).fold(0.0, f64::max);
        carta.accendi(st, fr, primo.min(m), t, true);
        carta.ritorno(st, fr, primo);
        // un cerchio d'oro a ogni arrivo
        let a = carta.a(m);
        for (i, f) in fin.iter().enumerate().take(self.chi.len()) {
            let r = (fatti(i) - m) / m * 170.0;
            if *f > m && r > 0.0 && r < 34.0 {
                let n = (r * 5.0) as i64 + 8;
                for j in 0..n {
                    let (s, c) = (j as f64 / n as f64 * 2.0 * PI).sin_cos();
                    fr.put_a((a[0] + c * r) as i64, (a[1] + s * r) as i64, rgb(0xffe08a), 1.0 - r / 34.0);
                }
            }
        }
        // chi non è ancora partito aspetta fuori dal foglio
        let g: Vec<(usize, Mezzo)> = (0..self.chi.len())
            .filter(|i| t > LUCE && testa - *i as f64 * gap > 0.0)
            .map(|i| (i, Mezzo { m: fatti(i), tag: i as u32 + 1, me: false, ..self.chi[i].clone() }))
            .collect();
        // i mezzi restano illuminati: sono i protagonisti
        st.cielo(Sky::Day);
        let dove = self.carta.as_ref().unwrap().fila(st, fr, cache, &g, t);
        st.cielo(Sky::Night);
        if t > LUCE + dura - 0.2 {
            self.carta.as_ref().unwrap().nomina(fr, &dove, |i| format!("{} {}", i + 1, self.nomi[i]));
        }
        // dalla meta si allarga a tutta la strada
        let z = 1.0 + 2.2 * (1.0 - sm((t - NUVOLE) / 1.7));
        if z > 1.01 {
            let a = self.carta.as_ref().unwrap().a(st.t.m);
            let src = std::mem::replace(&mut self.da, Frame::new(1, 1));
            let mut src = if src.px.len() == fr.px.len() { src } else { Frame::new(w, h) };
            src.px.copy_from_slice(&fr.px);
            for y in 0..h {
                for x in 0..w {
                    let u = |v: f64, a: f64, n: usize| ((a + (v - a) / z).clamp(0.0, n as f64 - 1.0)) as usize;
                    fr.px[y * w + x] = src.px[u(y as f64, a[1], h) * w + u(x as f64, a[0], w)];
                }
            }
            self.da = src;
        }
        nuvole(fr, 1.0 - 0.45 - ((t - NUVOLE) / 1.1).clamp(0.0, 0.55) + if t < NUVOLE + 0.1 { 0.45 } else { 0.0 }, t);
    }

    fn ricordi(&mut self, st: &mut Strada, cache: &mut Cache, fr: &mut Frame, t: f64) {
        let (w, h) = (fr.w, fr.h);
        // una foto a quadro: nessuno se ne accorge
        if self.foto.len() < self.momenti.len() {
            let k = self.foto.len();
            let ultima = k + 1 == self.momenti.len();
            let q = self.momenti[k].clone();
            let (fw, fh) =
                if ultima { (w - 30, (h as f64 * 0.33) as usize) } else { ((w - 34) / 2, (h as f64 * 0.21) as usize) };
            let mut f = Frame::new(fw, fh);
            let sky = if ultima {
                Sky::Night
            } else if k + 2 >= self.momenti.len() {
                Sky::Sunset
            } else {
                Sky::Day
            };
            if ultima {
                self.posa(st);
                st.cielo(sky);
                let c = self.ripresa(st, fw, fh, 9.0, 1.0);
                let mut items = vec![];
                self.squadra(st, &c, 8.0, true, &mut items);
                st.quadro(&mut f, cache, &c, Modo::Segui, &[], 3.0, items);
            } else {
                st.passo(q.m + if q.m > 900.0 { -800.0 } else { 800.0 }, 0.0);
                st.passo(q.m, 0.0);
                st.cielo(sky);
                let p = st.qui(q.m);
                // galleria, ponte e bosco si vedono meglio lungo la strada; il mare di lato
                let mare = [true, false].iter().any(|l| st.t.riva(q.m, *l).is_some_and(|r| r.1 < 170.0));
                let lungo = !mare && !p.scena.urbana() && !p.ponte;
                let l = st.lato();
                let a = st.geo.pt(st.u(q.m), 0.0);
                let fo = (fw as f64 * 0.95).min(fh as f64 * 1.3);
                let az = if lungo { PI - 0.42 * l } else { -crate::scene::AZ0 * 1.45 * l };
                let c = Camera::new(
                    a.x,
                    a.y,
                    20.0,
                    a.h,
                    fo * if lungo { 3.4 } else { 2.9 },
                    fo,
                    fw,
                    fh,
                    az,
                    if mare { 0.34 } else { 0.24 },
                    if lungo { 150.0 } else { -20.0 },
                    None,
                )
                .sopra(&st.rilievo_a(st.u(q.m)), a.x, a.y);
                let mut items = vec![];
                for (i, m) in self.chi.iter().enumerate() {
                    let z = st.sez_u(st.u(q.m));
                    let d = z.gruppo[i % 3];
                    let p = st.geo.pt((st.u(q.m) - 58.0 * i as f64 + 58.0).max(10.0), d);
                    let o = SkinOpt { skin: m.skin, c: m.c, v: m.v, i: i as u32, ..Default::default() };
                    items.extend(skin_item(&c, p.x, p.y, 0.0, p.h, o));
                }
                st.quadro(&mut f, cache, &c, if lungo { Modo::Prima } else { Modo::Segui }, &[], 3.0, items);
            }
            self.foto.push(Foto {
                fr: f,
                nome: q.nome,
                km: if ultima { format!("KM {:.0}", st.t.m / 1000.0) } else { format!("KM {:.0}", q.m / 1000.0) },
            });
        }
        // il tavolo: la carta della strada
        st.cielo(Sky::Day);
        let carta = self.carta.get_or_insert_with(|| Carta::fatta(st, w, h, false));
        carta.accendi(st, fr, st.t.m, t, false);
        for (x, p) in fr.px.iter_mut().enumerate() {
            let _ = x;
            *p = crate::canvas::blend(*p, rgb(0x1a2233), 0.38);
        }
        let n = self.momenti.len();
        for (i, f) in self.foto.iter().enumerate() {
            let e = (t - 0.5 - 0.85 * i as f64) / 0.42;
            if e <= 0.0 {
                continue;
            }
            let e = e.min(1.0);
            let ultima = i + 1 == n;
            let fw = f.fr.w as i64 + 8;
            let righe = (n - 1).div_ceil(2) as i64;
            let alta = (h as f64 * 0.21) as i64 + 17;
            let grande = (h as f64 * 0.33) as i64 + 17;
            let vuoto = (h as i64 - righe * alta - grande) / (righe + 2);
            let (x, y) = if ultima {
                ((w as i64 - fw) / 2, h as i64 - vuoto - grande)
            } else {
                let r = i as i64 / 2;
                let solo = i + 2 == n && i % 2 == 0;
                (
                    if solo {
                        (w as i64 - fw) / 2
                    } else if i % 2 == 0 {
                        5
                    } else {
                        w as i64 - 5 - fw
                    },
                    vuoto + r * (alta + vuoto) + (i as i64 % 2) * 5,
                )
            };
            // cade dall'alto e si posa
            let giu = (1.0 - e) * (1.0 - e);
            let y = y - (giu * h as f64 * 0.7) as i64 + if (0.8..1.0).contains(&e) { 2 } else { 0 };
            polaroid(fr, f, x, y, 3 + (giu * 26.0) as i64);
        }
    }
}

fn polaroid(fr: &mut Frame, f: &Foto, x: i64, y: i64, ombra: i64) {
    let (w, h) = (f.fr.w as i64 + 8, f.fr.h as i64 + 17);
    let mut t = Frame::new(w as usize, h as usize);
    t.rect(0, 0, w, h, rgb(0x2a2620));
    t.rect(1, 1, w - 2, h - 2, rgb(0xfaf6ea));
    for j in 0..f.fr.h as i64 {
        for i in 0..f.fr.w as i64 {
            t.put(4 + i, 4 + j, f.fr.px[(j * f.fr.w as i64 + i) as usize]);
        }
    }
    let y0 = f.fr.h as i64 + 7;
    let kw = largo3(&f.km);
    let mut nome = f.nome.as_str();
    if largo3(nome) > w - 10 {
        nome = nome.strip_prefix("GALLERIA ").or(nome.strip_prefix("VIADOTTO ")).unwrap_or(nome);
    }
    let nome = accorcia(nome, w - 10, largo3);
    scrivi3(&mut t, &nome, (w - largo3(&nome)) / 2, y0 as f64, rgb(0x2a2620), 0.0);
    t.rect_a(w - 8 - kw, 5, kw + 4, 9, rgb(0x0d1220), 0.72);
    scrivi3(&mut t, &f.km, w - 6 - kw, 7.0, rgb(0xffe08a), 0.0);
    fr.rect_a(x + ombra, y + ombra, w, h, rgb(0x0a0e18), 0.36);
    for j in 0..h {
        for i in 0..w {
            fr.put(x + i, y + j, t.px[(j * w + i) as usize]);
        }
    }
    // il pezzetto di nastro
    fr.rect_a(x + w / 2 - 9, y - 3, 18, 6, rgb(0xf4e6b0), 0.72);
}

/// Le nuvole che si chiudono (k = 1) e si riaprono: a ciuffi tondi, dai bordi verso il centro.
fn nuvole(fr: &mut Frame, k: f64, t: f64) {
    if k <= 0.0 {
        return;
    }
    let (w, h) = (fr.w as f64, fr.h as f64);
    let r = w.max(h) * 0.2;
    for (tinta, giu) in [(0xc4d4e8, 0.0), (0xe6eef8, -3.0), (0xffffff, -7.0)] {
        for j in -1..9 {
            for i in -1..7 {
                let (a, b) = (h2(i as f64, j as f64), h2(j as f64 + 9.0, i as f64));
                let (x, y) = ((i as f64 + a) * w / 5.0 + 4.0 * (t * 0.8 + a * 6.0).sin(), (j as f64 + b) * h / 7.0);
                // prima i bordi, poi il centro
                let lon = ((x - w / 2.0) / w).hypot((y - h / 2.0) / h) * 1.4;
                let q = ((k * 2.0 - (1.0 - lon.min(1.0))) / 0.9).clamp(0.0, 1.0);
                let rr = r * sm(q) * (0.8 + 0.5 * a) + giu * (q > 0.0) as u8 as f64;
                if rr > 1.0 {
                    fr.pell(x, y + giu, rr, rr * 0.8, rgb(tinta), 1.0, None);
                }
            }
        }
    }
    if k >= 0.999 {
        fr.px.fill(rgb(0xffffff));
    }
}

#[cfg(test)]
mod tests {
    use super::in_fila;

    #[test]
    fn ognuno_al_suo_posto_e_mai_addosso() {
        assert_eq!(in_fila(&[150.0, 120.0, 90.0], 10.0), [150.0, 120.0, 90.0]);
        // il terzo arrivato ha poi fatto più strada del secondo
        assert_eq!(in_fila(&[150.0, 118.0, 120.0], 10.0), [150.0, 110.0, 120.0]);
        assert_eq!(in_fila(&[5.0, 5.0], 10.0), [5.0, 0.0]);
    }
}
