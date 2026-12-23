//! Dove si attaccano gli effetti di gara ([`crate::fx`]) su ogni mezzo: scarico, punti a terra,
//! gancio del paracadute, fianchi e sagoma. Si misurano sulla geometria del modello con gli abiti
//! di serie, una volta sola per mezzo e per tutti gli 8 fotogrammi; una piccola tabella
//! ([`scheda`]) dice solo dove guardare quando il posto giusto non è quello solito.

use super::*;
use std::sync::OnceLock;

/// Un punto da cui esce la fiamma del ritmo.
#[derive(Clone, Copy, Debug)]
pub struct Getto {
    pub p: V3,
    /// dove va la punta della fiamma, rispetto a `p`
    pub v: V3,
}

/// Un punto d'appoggio (ruota, zoccolo, pancia).
#[derive(Clone, Copy, Debug)]
pub struct Terra {
    pub p: V3,
    /// mezza larghezza dell'appoggio
    pub r: f64,
    /// falso quando la zampa è in aria
    pub tocca: bool,
    /// centro e raggio, se è una ruota
    pub ruota: Option<(V3, f64)>,
}

/// Gli agganci di un fotogramma (coordinate del modello: x avanti, y a sinistra, z in alto).
#[derive(Clone, Debug, Default)]
pub struct Posa8 {
    pub getti: Vec<Getto>,
    pub terra: Vec<Terra>,
    /// dove si legano le funi del paracadute
    pub gancio: V3,
}

/// Gli agganci di un mezzo.
#[derive(Clone, Debug, Default)]
pub struct Agganci {
    pub pose: [Posa8; 8],
    /// gli appoggi di dietro, fermi (media del ciclo): da lì esce il fumo del bloccaggio
    pub frena: Vec<V3>,
    /// il bordo posteriore del corpo, senza coda (x, negativa)
    pub retro: f64,
    /// mezza larghezza del corpo alla quota dei fianchi
    pub fianco: f64,
    /// quota dei fianchi: nastri e raffiche corrono lì
    pub quota: f64,
    /// quanto è alto da terra chi vola (0 per gli altri)
    pub volo: f64,
    /// fin dove arriva in avanti, di lato e in alto col pilota (media del ciclo)
    pub muso: f64,
    pub largo: f64,
    pub cima: f64,
    /// gira su ruote
    pub ruote: bool,
    /// i punti più in fuori della sagoma col pilota, per fotogramma
    sagoma: Vec<Vec<V3>>,
}

impl Agganci {
    /// Il riquadro del mezzo visto dall'azimut `a` e dall'elevazione `el`, in unità dal suo punto
    /// a terra (x0, y0, x1, y1; y in giù): media degli 8 fotogrammi, così quello che ci sta
    /// appeso non balla con le ali o le zampe. L'ultimo numero è la cima più alta del ciclo: chi
    /// la supera ha qualcosa in testa.
    pub fn riquadro(&self, a: f64, el: f64) -> (f64, f64, f64, f64, f64) {
        let ((sa, ca), (se, ce)) = (a.sin_cos(), el.sin_cos());
        let (r, u) = ([-sa, ca, 0.0], [-se * ca, -se * sa, ce]);
        let (mut m, mut cima) = ([0.0; 4], f64::MAX);
        for f in &self.sagoma {
            let mut q = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for p in f {
                let (x, y) = (dot(*p, r), -dot(*p, u));
                q = [q[0].min(x), q[1].min(y), q[2].max(x), q[3].max(y)];
            }
            cima = cima.min(q[1]);
            for (m, q) in m.iter_mut().zip(q) {
                *m += q / self.sagoma.len() as f64;
            }
        }
        (m[0], m[1], m[2], m[3], cima)
    }
}

/// Da dove esce la fiamma.
#[derive(Clone, Copy)]
enum Scarico {
    /// dal retro, a questa y e quota
    Retro(f64, f64),
    /// dal tubo che guarda in su sopra (x, y)
    Camino(f64, f64),
    /// dai piedi di dietro
    Piedi,
}
/// Su cosa si appoggia.
#[derive(Clone, Copy)]
enum Appoggio {
    /// ruote se ce ne sono, se no le zampe
    Solito,
    /// striscia o galleggia: i bordi della pancia, larghi quanto alla prima quota e posati alla
    /// seconda, a queste x
    Striscia(f64, f64, [f64; 2]),
    /// non tocca terra: il fondo del corpo in questi punti (x, ±y)
    Vola(&'static [[f64; 2]]),
}
/// Dove guardare per misurare un mezzo.
#[derive(Clone, Copy)]
struct Scheda {
    scarico: Scarico,
    /// quota del gancio del paracadute
    gancio: f64,
    /// quota di nastri e raffiche
    quota: f64,
    /// le forme col centro più indietro di così sono la coda
    coda: f64,
    appoggio: Appoggio,
}

fn scheda(id: &str) -> Scheda {
    use Appoggio::*;
    use Scarico::*;
    const N: f64 = f64::NEG_INFINITY;
    let s = |scarico, gancio, quota, coda, appoggio| Scheda { scarico, gancio, quota, coda, appoggio };
    match id {
        "kart" => s(Retro(-9.2, 10.4), 6.0, 5.5, N, Solito),
        "atos" => s(Retro(0.0, 5.0), 14.0, 7.0, N, Solito),
        "furgone" => s(Retro(0.0, 5.0), 16.0, 8.0, N, Solito),
        "moto" => s(Retro(-5.4, 15.6), 22.5, 11.0, N, Solito),
        "bici" => s(Retro(0.0, 7.0), 25.6, 10.0, N, Solito),
        "monopattino" => s(Retro(0.0, 6.0), 8.4, 5.0, N, Solito),
        "trattore" => s(Camino(11.6, -3.0), 13.0, 9.0, N, Solito),
        "taxi" => s(Retro(0.0, 6.4), 10.0, 6.0, N, Solito),
        "motocarro" => s(Retro(0.0, 7.8), 13.0, 9.0, N, Solito),
        "spazzaneve" => s(Retro(0.0, 10.5), 11.0, 10.0, N, Solito),
        "carrello" => s(Retro(0.0, 11.0), 20.0, 12.0, N, Solito),
        "sedia" => s(Retro(0.0, 10.4), 28.0, 11.0, N, Solito),
        "vasca" => s(Retro(0.0, 11.0), 17.0, 12.0, N, Solito),
        "razzo" => s(Retro(0.0, 11.4), 15.5, 11.4, N, Vola(&[[-19.0, 9.0], [4.0, 3.0]])),
        "aereo" => s(Retro(0.0, 12.8), 13.4, 12.0, N, Solito),
        "ufo" => s(Retro(0.0, 36.0), 36.0, 36.0, N, Vola(&[[-9.0, 9.0], [9.0, 9.0]])),
        "mucca" => s(Piedi, 25.0, 22.0, -17.0, Solito),
        "cavallo" | "unicorno" => s(Piedi, 30.0, 27.0, -16.0, Solito),
        "patrick" => s(Piedi, 17.0, 15.0, N, Solito),
        "carletto" => s(Piedi, 30.0, 27.0, N, Solito),
        "signorina" => s(Piedi, 18.0, 17.0, N, Solito),
        "drago" => s(Piedi, 12.0, 11.0, -18.0, Solito),
        "tartaruga" => s(Piedi, 12.0, 10.0, -16.0, Solito),
        "lumaca" => s(Retro(0.0, 1.2), 18.0, 9.0, N, Striscia(0.6, 0.0, [-11.0, 9.0])),
        "papera" => s(Retro(0.0, 9.0), 13.0, 9.0, N, Striscia(5.0, 2.7, [-8.0, 7.0])),
        "pesce" => s(Retro(0.0, 17.0), 17.0, 17.0, N, Vola(&[[-6.0, 3.0], [9.0, 3.0]])),
        "pinguino" => s(Retro(0.0, 8.4), 11.0, 8.4, N, Striscia(3.0, 0.4, [-14.0, 5.0])),
        "orsogufo" => s(Piedi, 22.0, 20.0, N, Solito),
        _ => s(Retro(0.0, 5.0), 10.0, 5.5, N, Solito),
    }
}

/// Polvere, gocce e bolle (gli ellissoidi dei mezzi), fumo e neve: non sono corpo. Neanche le luci
/// (fiamme, raggio, lampade).
fn corpo(p: &Prim) -> bool {
    let sciolta = matches!(p.shape, Shape::E) || (p.g.is_none() && matches!(p.p.c[1], 0xe4edf6 | 0xc4cad4));
    !sciolta && p.p.c[1] & EM == 0
}
/// Il pilota e quello che indossa.
fn pilota_(p: &Prim) -> bool {
    p.g.is_some_and(|g| (60..=76).contains(&g))
}

/// I vertici della forma (nei cilindri le due corone).
fn vertici(p: &Prim) -> Vec<V3> {
    let [ex, ey, ez] = p.ax;
    let w = |x: f64, y: f64, z: f64| add(p.c, add(add(mul(ex, x), mul(ey, y)), mul(ez, z)));
    let r = p.r;
    match &p.shape {
        Shape::H { planes, .. } => {
            let mut v = vec![];
            for (i, (a, da)) in planes.iter().enumerate() {
                for (j, (b, db)) in planes.iter().enumerate().skip(i + 1) {
                    let ab = cross(*a, *b);
                    if dot(ab, ab) < 1e-9 {
                        continue;
                    }
                    for (c, dc) in &planes[j + 1..] {
                        let det = dot(ab, *c);
                        if det.abs() < 1e-7 {
                            continue;
                        }
                        let q = add(add(mul(cross(*b, *c), *da), mul(cross(*c, *a), *db)), mul(ab, *dc));
                        let q = mul(q, 1.0 / det);
                        if planes.iter().all(|(n, d)| dot(*n, q) < d + 1e-4) {
                            v.push(q);
                        }
                    }
                }
            }
            v
        }
        Shape::C => (0..32)
            .map(|i| {
                let a = (i / 2) as f64 * TAU / 16.0;
                w(cos(a) * r[0], if i % 2 == 0 { r[1] } else { -r[1] }, sin(a) * r[0])
            })
            .collect(),
        _ => (0..8)
            .map(|i| {
                let s = |k: i32| if i >> k & 1 == 0 { 1.0 } else { -1.0 };
                w(r[0] * s(0), r[1] * s(1), r[2] * s(2))
            })
            .collect(),
    }
}

/// Dove il raggio da `o` verso `d` tocca per primo una delle forme.
fn tocco<'a>(P: impl IntoIterator<Item = &'a Prim>, o: V3, d: V3) -> Option<V3> {
    let t = P.into_iter().filter_map(|p| hit(p, o, d)).map(|h| h.t).fold(f64::INFINITY, f64::min);
    t.is_finite().then(|| add(o, mul(d, t)))
}
/// Il bordo posteriore a quella y e quota; se lì non c'è niente, il più vicino in su o in giù.
fn dietro(P: &[&Prim], y: f64, z: f64) -> V3 {
    (0..60)
        .map(|i| z + (i / 2) as f64 * if i % 2 == 0 { 0.5 } else { -0.5 })
        .find_map(|z| tocco(P.iter().copied(), [-200.0, y, z], [1.0, 0.0, 0.0]))
        .unwrap_or([0.0, y, z])
}

/// Un appoggio nel fotogramma: punto più basso, bordo posteriore, mezza larghezza.
#[derive(Clone, Copy)]
struct Piede {
    p: V3,
    /// centro della forma: le unghie stanno vicino al loro piede
    c: V3,
    x0: f64,
    r: f64,
    /// raggio, se è una ruota
    R: f64,
}
fn piede(p: &Prim) -> Piede {
    let v = vertici(p);
    let z = v.iter().map(|q| q[2]).fold(f64::MAX, f64::min);
    let (mut x, mut y, mut x0) = ([f64::MAX, f64::MIN], [f64::MAX, f64::MIN], f64::MAX);
    for q in &v {
        x0 = x0.min(q[0]);
        if q[2] < z + 1.0 {
            x = [x[0].min(q[0]), x[1].max(q[0])];
            y = [y[0].min(q[1]), y[1].max(q[1])];
        }
    }
    let R = if matches!(p.shape, Shape::C) { p.r[0] } else { 0.0 };
    Piede { p: [(x[0] + x[1]) / 2.0, (y[0] + y[1]) / 2.0, z], c: p.c, x0, r: (y[1] - y[0]) / 2.0, R }
}

/// Le ruote (vero) o le zampe, ognuna con la sua posizione negli 8 fotogrammi.
fn appoggi(F: &[Vec<Prim>], pilota: bool) -> (bool, Vec<[Piede; 8]>) {
    let ruota = |p: &Prim| matches!(p.shape, Shape::C) && p.ax[1][1].abs() > 0.8 && p.c[2] - p.r[0] < 0.8;
    let ruote = F[0].iter().any(ruota);
    let mut out: Vec<[Piede; 8]> = vec![];
    for i in 0..F[0].len() {
        if (!pilota && pilota_(&F[0][i])) || (ruote && !ruota(&F[0][i])) {
            continue;
        }
        // chi non scende mai vicino a terra si scarta senza cercarne i vertici
        if F.iter().all(|P| P[i].c[2] - P[i].bound().1 > 1.0) {
            continue;
        }
        let o: Vec<Piede> = F.iter().map(|P| piede(&P[i])).collect();
        let Ok(o) = <[Piede; 8]>::try_from(o) else { continue };
        if o.iter().all(|a| a.p[2] > 0.8) {
            continue;
        }
        // unghie e piede sono un appoggio solo
        let vicini = |a: &[Piede; 8]| {
            let lato = a[0].c[1] * o[0].c[1] >= 0.0;
            lato && a.iter().zip(&o).all(|(a, b)| hypot(a.c[0] - b.c[0], a.c[1] - b.c[1]) < 10.0)
        };
        match out.iter_mut().find(|a| !ruote && vicini(a)) {
            Some(a) => {
                for (a, b) in a.iter_mut().zip(&o) {
                    a.x0 = a.x0.min(b.x0);
                    if b.r > a.r {
                        (a.r, a.c, a.p) = (b.r, b.c, [b.p[0], b.p[1], a.p[2].min(b.p[2])]);
                    }
                    a.p[2] = a.p[2].min(b.p[2]);
                }
            }
            None => out.push(o),
        }
    }
    // punte che sfiorano (capelli, coda) non reggono niente
    out.retain(|a| ruote || a.iter().any(|a| a.r > 1.0));
    (ruote, out)
}

fn misura(id: &str) -> Agganci {
    let s = scheda(id);
    let Some(m) = model(id).or_else(|| model("mono")) else { return Agganci::default() };
    // chi corre a piedi è il pilota stesso
    let piedi = id == "carletto";
    let F: Vec<Vec<Prim>> = (0..8).map(|f| m(0x888888, f, 0).into_iter().filter(corpo).collect()).collect();
    let mezzo: Vec<Vec<&Prim>> =
        F.iter().map(|P| P.iter().filter(|p| (piedi || !pilota_(p)) && p.c[0] > s.coda).collect()).collect();
    let mut a = Agganci { quota: s.quota, ..Default::default() };
    let (ruote, ap) = if matches!(s.appoggio, Appoggio::Solito) { appoggi(&F, piedi) } else { (false, vec![]) };
    let media = |o: &[Piede; 8]| {
        let v = o.iter().fold([0.0; 3], |v, a| add(v, a.p));
        let x0 = o.iter().map(|a| a.x0).sum::<f64>();
        ([v[0] / 8.0, v[1] / 8.0, 0.0], x0 / 8.0)
    };
    let ultimo = ap.iter().map(|o| media(o).0[0]).fold(f64::MAX, f64::min);
    for (f, P) in mezzo.iter().enumerate() {
        let q = &mut a.pose[f];
        q.gancio = dietro(P, 0.0, s.gancio);
        match s.appoggio {
            Appoggio::Solito => {
                q.terra.extend(ap.iter().map(|o| Terra {
                    p: o[f].p,
                    r: o[f].r,
                    tocca: ruote || o[f].p[2] < 1.0,
                    ruota: ruote.then_some((o[f].c, o[f].R)),
                }));
            }
            Appoggio::Striscia(z, giu, xs) => {
                for x in xs {
                    // mezza larghezza: la media dei due fianchi, se il corpo rolla
                    let lato = |sg: f64| tocco(P.iter().copied(), [x, 60.0 * sg, z], [0.0, -sg, 0.0]);
                    let y = [-1.0, 1.0].map(|sg| lato(sg).map_or(5.0, |p| p[1].abs())).iter().sum::<f64>() / 2.0;
                    q.terra.extend([-y, y].map(|y| Terra { p: [x, y, giu], r: 3.2, tocca: true, ruota: None }));
                }
            }
            Appoggio::Vola(pt) => {
                for [x, y] in pt {
                    for y in [-*y, *y] {
                        let p = tocco(P.iter().copied(), [*x, y, -60.0], [0.0, 0.0, 1.0]).unwrap_or([*x, y, 0.0]);
                        q.terra.push(Terra { p, r: 3.2, tocca: true, ruota: None });
                    }
                }
            }
        }
        const GETTO: V3 = [-37.0, 0.0, 3.0];
        match s.scarico {
            // la monoposto resta quella approvata: la fiamma nasce tra le ruote, sotto l'ala
            Scarico::Retro(..) if id == "mono" => {
                q.getti.push(Getto { p: [-13.0, 0.0, 5.0], v: [-52.0, 0.0, 3.0] });
            }
            Scarico::Retro(y, z) => q.getti.push(Getto { p: dietro(P, y, z), v: GETTO }),
            Scarico::Camino(x, y) => {
                let p = tocco(P.iter().copied(), [x, y, 200.0], [0.0, 0.0, -1.0]).unwrap_or([x, y, 30.0]);
                q.getti.push(Getto { p, v: [-16.0, 0.0, 30.0] });
            }
            Scarico::Piedi => {
                let dietro = || ap.iter().filter(|o| media(o).0[0] < ultimo + 6.0);
                // il piede già portato avanti non spinge
                let spinge = dietro().map(|o| o[f].x0).fold(f64::MAX, f64::min) + 12.0;
                for o in dietro().filter(|o| o[f].x0 < spinge) {
                    let p = [o[f].x0, o[f].p[1], o[f].p[2] + 2.0];
                    // la punta resta dov'è in media: è la base che va col piede
                    let (m, x0) = media(o);
                    q.getti.push(Getto { p, v: sub([x0 - 26.0, m[1], 5.0], p) });
                }
            }
        }
    }
    a.volo = if matches!(s.appoggio, Appoggio::Vola(_)) { s.quota - 5.0 } else { 0.0 };
    a.retro = a.pose.iter().map(|p| p.gancio[0]).sum::<f64>() / 8.0;
    // (fianchi al centro del corpo, non alle ruote)
    a.fianco = [-8.0, -4.0, 0.0, 4.0]
        .iter()
        .filter_map(|x| tocco(mezzo[0].iter().copied(), [*x, -60.0, s.quota], [0.0, 1.0, 0.0]))
        .map(|p| p[1].abs())
        .fold(4.0, f64::max);
    a.frena = match s.appoggio {
        Appoggio::Solito => ap.iter().map(|o| media(o).0).filter(|p| p[0] < ultimo + 6.0).collect(),
        _ => a.pose[0].terra[..2].iter().map(|t| t.p).collect(),
    };
    // la sagoma: per ogni fotogramma il punto più in fuori in 26 direzioni
    for P in &F {
        let v: Vec<V3> = P.iter().flat_map(vertici).collect();
        let punta = |i: i32| {
            let n = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1].map(f64::from);
            v.iter().copied().max_by(|p, q| dot(*p, n).total_cmp(&dot(*q, n)))
        };
        a.sagoma.push((0..27).filter(|i| *i != 13).filter_map(punta).collect());
    }
    let estremo = |k: usize| {
        let m = |f: &Vec<V3>| f.iter().map(|p| if k == 1 { p[1].abs() } else { p[k] }).fold(f64::MIN, f64::max);
        a.sagoma.iter().map(m).sum::<f64>() / a.sagoma.len() as f64
    };
    (a.muso, a.largo, a.cima) = (estremo(0), estremo(1), estremo(2));
    a.ruote = ruote;
    a
}

/// Gli agganci del mezzo `id` (quelli della monoposto se non esiste), misurati la prima volta che
/// servono.
pub fn agganci(id: &str) -> &'static Agganci {
    static TUTTI: [OnceLock<Agganci>; SKINS.len()] = [const { OnceLock::new() }; SKINS.len()];
    let i = SKINS.iter().position(|k| *k == id).unwrap_or(0);
    TUTTI[i].get_or_init(|| misura(SKINS[i]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Le forme del mezzo in quel fotogramma, senza particelle e luci.
    fn forme(id: &str, f: u32) -> Vec<Prim> {
        model(id).unwrap()(0x888888, f, 0).into_iter().filter(corpo).collect()
    }
    /// Quanto manca dal punto alla superficie più vicina, guardando in tante direzioni da fuori.
    fn sulla_superficie(P: &[Prim], p: V3, verso: V3) -> f64 {
        let o = add(p, mul(verso, -100.0));
        tocco(P, o, verso).map_or(f64::MAX, |q| (dot(sub(q, p), verso)).abs())
    }

    #[test]
    fn appoggi_a_terra_e_dentro_il_mezzo() {
        for id in SKINS {
            let a = agganci(id);
            let vola = matches!(scheda(id).appoggio, Appoggio::Vola(_));
            assert!(!a.frena.is_empty(), "{id}: niente fumo");
            for (f, q) in a.pose.iter().enumerate() {
                assert!((2..=5).contains(&q.terra.len()), "{id} {f}: {} appoggi", q.terra.len());
                let P = forme(id, f as u32);
                let v: Vec<V3> = P.iter().flat_map(vertici).collect();
                for t in &q.terra {
                    assert!(t.p.iter().all(|x| x.is_finite()) && t.r > 0.0, "{id} {f}: {t:?}");
                    for k in 0..2 {
                        let (lo, hi) = v.iter().fold((f64::MAX, f64::MIN), |m, q| (m.0.min(q[k]), m.1.max(q[k])));
                        assert!(t.p[k] >= lo - 0.5 && t.p[k] <= hi + 0.5, "{id} {f}: fuori {t:?} {lo} {hi}");
                    }
                    // chi appoggia sta a terra (la papera sull'acqua); chi vola ha i suoi sulla pancia
                    if vola {
                        assert!(sulla_superficie(&P, t.p, [0.0, 0.0, 1.0]) < 0.1, "{id} {f}: {t:?}");
                    } else if t.tocca {
                        assert!(t.p[2].abs() < 3.0, "{id} {f}: {t:?}");
                    } else {
                        assert!(t.p[2] < 14.0, "{id} {f}: {t:?}");
                    }
                }
            }
            // ognuno tocca terra prima o poi
            for k in 0..a.pose[0].terra.len() {
                assert!(a.pose.iter().any(|q| q.terra[k].tocca), "{id}: l'appoggio {k} non tocca mai");
            }
        }
    }

    #[test]
    fn scarico_e_gancio_sul_bordo() {
        for id in SKINS {
            let a = agganci(id);
            let s = scheda(id);
            for (f, q) in a.pose.iter().enumerate() {
                let P: Vec<Prim> = forme(id, f as u32).into_iter().filter(|p| p.c[0] > s.coda).collect();
                let dietro = [1.0, 0.0, 0.0];
                assert!(q.gancio[0] < 0.0 && sulla_superficie(&P, q.gancio, dietro) < 0.1, "{id} {f}: {:?}", q.gancio);
                // la quota della tabella c'è davvero: il raggio non ha dovuto cercare lontano
                assert!((q.gancio[2] - s.gancio).abs() < 4.0, "{id} {f}: {:?}", q.gancio);
                assert!(!q.getti.is_empty(), "{id} {f}: niente fiamma");
                for g in &q.getti {
                    assert!(g.p.iter().chain(&g.v).all(|x| x.is_finite()) && g.v[0] < 0.0, "{id} {f}: {g:?}");
                    let d = match s.scarico {
                        // tra le ruote, sotto l'ala: dentro apposta
                        Scarico::Retro(..) if id == "mono" => 0.0,
                        Scarico::Retro(..) => sulla_superficie(&P, g.p, dietro),
                        Scarico::Camino(..) => sulla_superficie(&P, g.p, [0.0, 0.0, -1.0]),
                        // dietro un piede: a filo del suo tallone
                        Scarico::Piedi => {
                            let t = q.terra.iter().filter(|t| (t.p[1] - g.p[1]).abs() < 0.1);
                            t.map(|t| t.p[0] - g.p[0]).filter(|d| *d > -0.1).fold(f64::MAX, f64::min) - 12.0
                        }
                    };
                    assert!(d < 0.5, "{id} {f}: {g:?} staccato di {d}");
                }
            }
        }
    }

    #[test]
    fn riquadro_attorno_al_mezzo() {
        for id in SKINS {
            let a = agganci(id);
            for az in [-0.96f64, 0.4, 2.4] {
                let (x0, y0, x1, y1, cima) = a.riquadro(az, 0.26);
                assert!(x0 < -5.0 && x1 > 5.0 && y0 < -15.0 && y1 < 16.0 && cima <= y0, "{id}: {x0} {y0} {x1} {y1}");
            }
            assert!(a.retro.is_finite() && a.retro < 0.0 && a.fianco >= 4.0 && a.volo >= 0.0, "{id}");
        }
        // un mezzo che non c'è vale come la monoposto
        assert_eq!(agganci("boh").retro, agganci("mono").retro);
    }
}
