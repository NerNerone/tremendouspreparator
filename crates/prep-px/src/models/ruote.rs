//! Skin con ruote e mezzi (`models1.js`).

use super::*;

pub(super) fn get(id: &str) -> Option<Model> {
    Some(match id {
        "mono" => mono,
        "kart" => kart,
        "gabbiano" => gabbiano,
        "atos" => atos,
        "taxi" => taxi,
        "furgone" => furgone,
        "moto" => moto,
        "bici" => bici,
        "monopattino" => monopattino,
        "trattore" => trattore,
        "motocarro" => motocarro,
        "spazzaneve" => spazzaneve,
        "carrello" => carrello,
        "sedia" => sedia,
        "vasca" => vasca,
        "razzo" => razzo,
        "aereo" => aereo,
        "ufo" => ufo,
        _ => return None,
    })
}

// —— Le auto di Spigolo: solidi a facce piane con una piega di cintura (sopra chiara, sotto in
// ombra), spigoli tagliati, ruote grandi e parafanghi a trapezio ——

/// L'interno degli abitacoli: scuro, perché chi guida risalti dietro il vetro.
const INT: Pal = p3(0x3a3733, 0x2b2825, 0x1c1a17);
/// Verso l'alto, e in avanti: gli assi più usati per i tronchi.
const SU3: V3 = [0.0, 0.0, 1.0];
const AV: V3 = [1.0, 0.0, 0.0];

/// Taglia un prisma col piano per tre punti; resta la parte dove sta il centro della forma.
fn tp(mut o: Prim, a: V3, q: V3, r: V3) -> Prim {
    let mut n = nrm(cross(sub(q, a), sub(r, a)));
    if dot(n, sub(o.c, a)) > 0.0 {
        n = mul(n, -1.0);
    }
    if let Shape::H { planes, .. } = &mut o.shape {
        planes.push((n, dot(n, a)));
    }
    o
}
/// Lo stesso taglio sui due fianchi (i punti sono quelli di sinistra).
fn tp2(o: Prim, a: V3, q: V3, r: V3) -> Prim {
    let m = |v: V3| [v[0], -v[1], v[2]];
    tp(tp(o, a, q, r), m(a), m(q), m(r))
}
/// I due fianchi con la piega di cintura: la linea va da `a` (dietro) a `q` (davanti); sopra il
/// fianco rientra di `su` per unità, sotto di `giu`.
fn piega(o: Prim, a: V3, q: V3, su: f64, giu: f64) -> Prim {
    let o = tp2(o, a, q, add(a, [0.0, -su * 10.0, 10.0]));
    tp2(o, a, q, add(a, [0.0, -giu * 10.0, -10.0]))
}
/// Smussa in verticale i due spigoli in pianta all'estremità `x` (mezza larghezza `y`): `k` lungo y,
/// `l` lungo x.
fn smusso(o: Prim, x: f64, y: f64, k: f64, l: f64) -> Prim {
    let l = if x > 0.0 { -l } else { l };
    tp2(o, [x, y - k, 0.0], [x, y - k, 10.0], [x + l, y, 0.0])
}

/// Ruota piena: gomma scura e razze larghe chiare (`n` pari, così il giro si chiude).
fn gomma(P: &mut Vec<Prim>, c: V3, R: f64, hw: f64, spin: f64, n: f64, rim: Pal) {
    P.push(cy(c, R, hw, TY).dec(move |L, _| {
        if (abs(L[1]) - hw).abs() > 0.06 {
            return None;
        }
        let rr = hypot(L[0], L[2]) / R;
        let m = modp(atan2(L[2], L[0]) + spin, TAU / n);
        // un tono solo: il fianco verticale altrimenti va a quadretti alla telecamera di gara
        Some(Pal::one(if rr >= 0.64 {
            0x2c2f36
        } else if rr < 0.2 || m < TAU / n * 0.5 {
            // con tante razze fitte quanto i pixel non si vedrebbe girare: una sì e una no più scura
            let g = modp(atan2(L[2], L[0]) + spin, TAU / n * 2.0);
            if n > 6.0 && rr >= 0.2 && g > TAU / n {
                rim.c[2]
            } else {
                rim.c[1]
            }
        } else {
            0x4a4e57
        }))
    }));
}
// —— le andature: 8 fotogrammi per ciclo. Al fotogramma 0 ogni scarto è zero: è la posa di fermo,
// quella che si vede fino al via ——

/// Onda del rimbalzo: sale in fretta e ricade piano; `rit` è il ritardo (in giri) di chi segue.
fn onda(f: u32, rit: f64) -> f64 {
    let s = |q: f64| sin(q * TAU) + 0.25 * sin(q * 2.0 * TAU);
    s(f as f64 / 8.0 - rit) - s(-rit)
}
/// Scarto di chi resta indietro di `rit` giri rispetto a ciò che lo porta.
fn segue(f: u32, a: f64, rit: f64) -> f64 {
    a * (onda(f, rit) - onda(f, 0.0))
}
/// Saltello: solo mezzo giro in aria, il resto appoggiato (`rit` fra 0 e 0,5).
fn salto(f: u32, rit: f64) -> f64 {
    max(0.0, sin((f as f64 / 8.0 - rit) * TAU))
}
/// Angolo di una ruota a `n` razze che avanza di `k` ottavi di settore per fotogramma: il ciclo si
/// chiude da sé e sotto i 4 ottavi l'occhio la vede sempre girare in avanti.
fn giro(f: u32, n: f64, k: f64) -> f64 {
    f as f64 * k / 8.0 * TAU / n
}
/// Rotazione di `a` radianti attorno all'asse `u`.
fn attorno(u: V3, a: f64) -> M3 {
    let (s, c) = a.sin_cos();
    let [x, y, z] = nrm(u);
    let d = 1.0 - c;
    [
        [c + x * x * d, x * y * d - z * s, x * z * d + y * s],
        [x * y * d + z * s, c + y * y * d, y * z * d - x * s],
        [x * z * d - y * s, y * z * d + x * s, c + z * z * d],
    ]
}

/// Il moto di un pezzo rigido: gira di `r` attorno a `pv`, poi si sposta di `t`.
#[derive(Clone, Copy)]
struct Moto {
    r: M3,
    pv: V3,
    t: V3,
}
impl Moto {
    /// Beccheggio (positivo = muso giù) e rollio attorno a `pv`, poi `su` in alto.
    fn new(bec: f64, rol: f64, pv: V3, su: f64) -> Moto {
        Moto { r: rot_ypr(0.0, bec, rol), pv, t: [0.0, 0.0, su] }
    }
    /// Solo uno spostamento.
    fn via(t: V3) -> Moto {
        Moto { r: AX, pv: [0.0; 3], t }
    }
    /// La cassa sulle molle: sull'asse dietro (`x0`) si alza di `z0`, su quello davanti (`x1`) di `z1`.
    fn assi(x0: f64, x1: f64, z0: f64, z1: f64) -> Moto {
        Moto::new(atan2(z0 - z1, x1 - x0), 0.0, [x0, 0.0, 6.0], z0)
    }
    /// Un punto portato dal pezzo.
    fn p(&self, x: V3) -> V3 {
        muovi_pt(x, self.r, self.pv, self.t)
    }
    /// Porta le forme col loro disegno: quello dei prismi è dato nel mondo e senza questo ci
    /// scivolerebbe sopra.
    fn porta<'a>(&self, P: impl IntoIterator<Item = &'a mut Prim>) {
        let Moto { r, pv, t } = *self;
        let gx = [0, 1, 2].map(|i| [r[0][i], r[1][i], r[2][i]]);
        for p in P {
            muovi(p, r, pv, t);
            let h = matches!(p.shape, Shape::H { .. });
            let prima = move |l: V3, h_: &Hit| {
                let l = if h { add(pv, ruota(gx, sub(sub(l, pv), t))) } else { l };
                (l, Hit { t: h_.t, n: ruota(gx, h_.n), l })
            };
            if let Some(d) = p.dec.take() {
                p.dec = Some(std::rc::Rc::new(move |l, h| {
                    let (l, h) = prima(l, h);
                    d(l, &h)
                }));
            }
            if let Some(c) = p.cut.take() {
                p.cut = Some(std::rc::Rc::new(move |l, h| {
                    let (l, h) = prima(l, h);
                    c(l, &h)
                }));
            }
        }
    }
}
/// La testa del pilota (col cappello e quello che porta sul viso) si sposta da sola di `t`.
fn capo(P: &mut [Prim], t: V3) {
    Moto::via(t).porta(P.iter_mut().filter(|p| abiti::sulla_testa(p)));
}
/// La cassa sulle molle, con gli assi a `x0` e `x1` e corsa `a`: quello dietro prende la botta `rit`
/// giri dopo quello davanti.
fn cassa(f: u32, [x0, x1]: [f64; 2], a: f64, rit: f64) -> Moto {
    Moto::assi(x0, x1, a * onda(f, rit), a * onda(f, 0.0))
}
/// Il corpo `P` sulla [`cassa`], le ruote `W` a terra.
fn molle(mut P: Vec<Prim>, W: Vec<Prim>, f: u32, assi: [f64; 2], a: f64, rit: f64) -> Vec<Prim> {
    cassa(f, assi, a, rit).porta(&mut P);
    P.extend(W);
    P
}

/// Parafango a trapezio sopra una ruota di raggio `R`, fino a `y` (col segno del lato), spesso
/// `sp`; attorno alla gomma il vano è scuro.
fn parafango(c: V3, R: f64, y: f64, sp: f64, p: Pal) -> Prim {
    let sg = y.signum();
    let (z, a) = (c[2], R + 1.7);
    let o = pr(
        &[
            [c[0] - a * 1.12, z - R * 0.35],
            [c[0] - a * 0.72, z + a * 0.9],
            [c[0] + a * 0.6, z + a * 0.9],
            [c[0] + a * 1.12, z - R * 0.35],
        ],
        sp,
        p,
        PrOpt { y: y - sp * sg, ..PO },
    );
    tp(o, [c[0], y, z], [c[0] + 5.0, y, z], [c[0], y - 2.6 * sg, z + 10.0])
        .g(1)
        .dec(move |L, h| (abs(h.n[1]) > 0.5 && hypot(L[0] - c[0], L[2] - z) < R + 0.6).then_some(KB))
}
/// Cruscotto e due sedili a facce, dietro i vetri; il pavimento lo dipinge la carrozzeria.
/// `muro`: la parete dietro i sedili (alta tanto) col suo pavimento, dove la cabina è dentro il cassone.
fn abitacolo(P: &mut Vec<Prim>, hip: V3, z: f64, cr: f64, hw: f64, muro: Option<f64>) {
    P.push(Fm::su([cr, 0.0, z], [0.0, 0.0, 1.0]).fr(-0.6, [2.4, hw, 0.0], 1.8, [1.2, hw * 0.92, 0.6], 0.8, INT));
    for (y, h) in [(hip[1], 9.4), (-hip[1], 7.6)] {
        let f = Fm::su([hip[0] - 2.8, y, hip[2]], [-0.12, 0.0, 1.0]);
        P.push(f.fr(0.0, [1.3, 3.4, 0.0], h, [0.9, 2.5, 0.0], 0.8, INT));
    }
    if let Some(h) = muro {
        let x = hip[0] - 5.2;
        P.push(b([x, 0.0, z + h / 2.0], [0.4, hw, h / 2.0], INT));
        P.push(b([(x + cr) / 2.0, 0.0, z], [(cr - x) / 2.0, hw, 0.4], INT));
    }
}

/// Monoposto a cuneo: muso a scalpello, pance a blocco, presa d'aria a torre dietro il casco e
/// gomme dietro enormi.
fn mono(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    // dietro gomme grandi una volta e mezza quelle davanti: girano di meno
    let (sd, sa) = (giro(f, 4.0, 2.0), giro(f, 4.0, 3.0));
    let (mut P, mut W) = (vec![], vec![]);
    let muso = pr(&[[33.0, 2.2], [33.4, 3.8], [3.0, 10.6], [-9.0, 11.2], [-9.0, 2.2]], 9.0, Cp, PO);
    P.push(piega(muso, [-9.0, 7.6, 7.6], [33.0, 4.6, 3.2], 0.45, 0.2).g(1).dec(|L, h| {
        if h.n[2] < 0.8 {
            return None;
        }
        // il bordo scuro dell'abitacolo stacca il casco
        if L[0] > -7.0 && L[0] < 6.6 && abs(L[1]) < 4.8 - max(L[0] - 2.0, 0.0) * 0.5 {
            return Some(KB);
        }
        (abs(L[1]) < 1.5).then_some(WT)
    }));
    let pance = pr(&[[4.0, 2.4], [7.0, 8.6], [-15.0, 10.0], [-15.0, 2.4]], 14.0, Cp, PO);
    P.push(
        piega(pance, [-15.0, 7.0, 6.6], [6.0, 11.6, 6.6], 0.4, 0.22)
            .g(1)
            .dec(|L, h| (h.n[0] > 0.7 && abs(L[1]) > 6.0 || L[2] < 3.4).then_some(KB)),
    );
    // la torre: larga in basso, bocca nera davanti, sopra il casco
    let u = Fm::su([0.0; 3], SU3);
    P.push(
        dl(u.fr(8.0, [9.5, 5.6, -16.5], 19.4, [2.8, 2.7, -10.0], 1.2, Cp), u, |L, n| {
            if n[0] > 0.45 {
                return (L[2] > 14.0 && L[2] < 18.2 && abs(L[1]) < 2.2).then_some(KB);
            }
            (n[2] > 0.2 && abs(L[1]) < 1.5).then_some(WT)
        })
        .g(1),
    );
    // ala davanti e alettone, con le paratie chiare
    P.push(u.fr(1.8, [3.8, 14.8, 29.0], 3.6, [2.4, 14.4, 28.4], 1.4, Cp));
    P.push(
        Fm::su([-28.0, 0.0, 14.6], [-0.22, 0.0, 1.0])
            .fr(0.0, [3.6, 11.6, 0.0], 1.8, [3.0, 11.6, 0.0], 0.6, Cp)
            .dec(|_, h| (h.n[2] > 0.8).then_some(WT)),
    );
    P.push(u.fr(5.0, [2.0, 1.6, -26.0], 15.0, [1.4, 1.2, -27.6], 0.5, KB));
    for sg in [-1.0, 1.0] {
        P.push(Fm::su([29.0, 15.0 * sg, 1.2], [0.0, -0.2 * sg, 1.0]).fr(
            0.0,
            [4.0, 0.6, 0.0],
            4.2,
            [3.2, 0.6, -0.4],
            0.2,
            Cp,
        ));
        P.push(Fm::su([-27.6, 12.4 * sg, 9.6], [0.0, -0.28 * sg, 1.0]).fr(
            0.0,
            [2.8, 0.6, 0.4],
            9.0,
            [4.4, 0.6, -0.4],
            0.2,
            Cp,
        ));
        P.push(u.fr(10.4, [0.8, 1.4, 5.0], 12.0, [0.6, 1.2, 4.6], 0.3, Cp));
        let k = P.len() - 1;
        muovi(&mut P[k], AX, [0.0; 3], [0.0, 6.6 * sg, 0.0]);
        P.push(tubo([17.0, 2.0, 5.6], [17.0, 10.0 * sg, 5.6], 0.7, KB));
        P.push(tubo([-18.5, 2.0, 8.0], [-18.5, 10.0 * sg, 8.0], 0.8, KB));
        gomma(&mut W, [-18.5, 13.0 * sg, 8.4], 8.4, 4.6, sd, 4.0, CH);
        gomma(&mut W, [17.0, 13.2 * sg, 5.6], 5.6, 3.2, sa, 4.0, CH);
    }
    pilota::testa_sola(&mut P, [-0.5, 0.0, 12.6], WT, 3.6, Abiti::da(v, f), C);
    // rigida e bassa: poca corsa, il casco molleggia dopo
    capo(&mut P, [0.0, 0.0, segue(f, 0.55, 0.16)]);
    molle(P, W, f, [-18.5, 17.0], 0.55, 0.12)
}

/// Kart: muso a pala, portanumero bianco sul cofanetto, pance a cuneo, gomme gonfie e un
/// motore a cubo con un solo scarico grosso.
fn kart(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    // trema solo il motore; il volante corregge di continuo, con le mani sopra
    let vb = (f & 1) as f64 * 0.9;
    let assi_v = mat(rot_z(PI / 2.0), rot_y(0.47));
    let sterzo = Moto { r: attorno(assi_v[1], 0.3 * onda(f, 0.0)), pv: [6.5, 0.0, 12.8], t: [0.0; 3] };
    let mut W = vec![];
    let u = Fm::su([0.0; 3], SU3);
    let suola = |L: V3, _: V3| {
        if L[2] < 3.0 {
            Some(KB)
        } else {
            (L[2] < 4.6).then_some(WT)
        }
    };
    let mut P = vec![
        b([-1.0, 0.0, 3.0], [18.0, 8.6, 0.8], KB),
        // la pala e il cofanetto che sale verso il portanumero
        dl(u.fr(1.8, [4.6, 13.6, 21.6], 6.6, [2.4, 11.0, 19.8], 3.0, Cp), u, suola).g(1),
        pr(&[[7.0, 3.0], [22.0, 3.0], [20.4, 6.6], [8.0, 11.0]], 6.8, Cp, top(3.8))
            .g(1)
            .dec(|L, h| (h.n[2] > 0.8 && L[0] > 11.0 && L[0] < 18.0 && abs(L[1]) < 3.4).then_some(WT)),
        u.fr(2.6, [1.6, 12.6, -20.8], 7.0, [1.2, 11.4, -20.8], 1.0, KB),
    ];
    for sg in [-1.0, 1.0] {
        let q = Fm::su([0.0, 11.4 * sg, 0.0], SU3);
        P.push(dl(q.fr(1.8, [9.0, 2.6, 0.0], 7.6, [7.2, 1.3, -0.6], 1.0, Cp), q, suola).g(1));
    }
    // sedile a guscio: seduta bassa sotto il bacino, schienale dietro
    P.push(pr(
        &[[-15.0, 3.0], [-3.0, 3.0], [-3.0, 4.6], [-11.0, 4.6], [-12.5, 13.0], [-16.0, 12.5]],
        6.2,
        KB,
        top(5.0),
    ));
    let m = Fm::su([-15.0, -8.4, 4.0 + vb], SU3);
    P.push(dl(m.fr(0.0, [4.4, 3.4, 0.0], 8.4, [3.4, 2.6, 0.0], 0.9, p3(0xc4c9d0, 0x9299a2, 0x5a5f68)), m, |L, _| {
        (L[2] > 3.4 && L[2] < 5.4).then_some(KB)
    }));
    P.push(Fm::su([-17.0, -8.4, 9.0 + vb], [-1.0, -0.12, 0.16]).fr(
        0.0,
        [1.0, 1.0, 0.0],
        6.4,
        [1.9, 1.9, 0.0],
        0.7,
        CH,
    ));
    P.push(tubo([13.0, 0.0, 5.0], [7.0, 0.0, 12.4], 0.7, KB));
    P.push(cy([6.5, 0.0, 12.8], 3.5, 0.6, KB).ax(assi_v).cut(|L, _| {
        let r = hypot(L[0], L[2]);
        r > 1.0 && r < 2.6 && abs(L[2]) > 0.55
    }));
    sterzo.porta(P.last_mut());
    for sg in [-1.0, 1.0] {
        gomma(&mut W, [-14.0, 13.0 * sg, 6.0], 6.0, 4.2, sp, 4.0, CH);
        gomma(&mut W, [13.0, 12.6 * sg, 4.8], 4.8, 3.2, sp, 4.0, CH);
    }
    rider(
        &mut P,
        Rider {
            hip: [-8.0, 0.0, 8.0 + segue(f, 0.45, 0.14)],
            lean: 0.35,
            c: C,
            hands: Some(sym([7.0, 3.0, 13.0]).map(|p| sterzo.p(p))),
            knees: Some(sym([7.0, 4.5, 10.0])),
            feet: sym([15.0, 4.0, 6.0]),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    capo(&mut P, [0.0, segue(f, 0.25, 0.2), 0.0]);
    molle(P, W, f, [-14.0, 13.0], 0.6, 0.2)
}

/// Coupé a cuneo, piegato come un foglio: muso a lama, coda alta e tronca, porte ad ala di
/// gabbiano (le fughe scure salgono dal fianco fino alla spina del tetto).
fn gabbiano(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal_k(C, 1.25, 0.62);
    let sp = giro(f, 4.0, 3.0);
    let (mut P, mut W) = (vec![], vec![]);
    // la porta: due fughe alle stesse x su fianco, vetri e tetto
    let fuga = |x: f64| abs(x - 5.0) < 0.5 || abs(x + 11.0) < 0.5;
    let scocca = pr(
        &[
            [34.6, 6.0],
            [34.4, 9.8],
            [16.0, 13.2],
            [-33.4, 15.4],
            [-34.4, 13.6],
            [-32.4, 4.6],
            [-30.6, 3.0],
            [31.0, 3.0],
        ],
        16.0,
        Cp,
        PO,
    );
    let scocca = piega(scocca, [-33.0, 15.6, 13.8], [34.0, 14.8, 9.2], 0.5, 0.2);
    let scocca = smusso(scocca, 34.6, 14.2, 3.4, 3.0);
    P.push(scocca.g(1).dec(move |L, h| {
        let (n, y, z) = (h.n, abs(L[1]), L[2]);
        if n[2] > 0.9 && y < 11.6 && L[0] < 15.0 && L[0] > -24.0 {
            return Some(INT);
        }
        // vani delle ruote, tagliati nel fianco piatto
        if abs(n[1]) > 0.6 && n[2] < 0.0 && (hypot(L[0] + 20.0, z - 7.0) < 8.0 || hypot(L[0] - 21.0, z - 6.0) < 7.0) {
            return Some(KB);
        }
        if z < 4.8 {
            return Some(KB);
        }
        if n[0] > 0.6 {
            // un solo faro a barra, da spigolo a spigolo
            return Some(if z > 7.4 && y > 4.0 { HL } else { KB });
        }
        if n[0] < -0.6 {
            return Some(if z > 10.6 && z < 13.0 {
                TL
            } else if z < 10.6 {
                KB
            } else {
                return None;
            });
        }
        (abs(n[1]) > 0.6 && fuga(L[0])).then_some(sh3(C, 0.62, 0.5, 0.36))
    }));
    P.push(pr(&[[18.0, 12.4], [4.0, 22.6], [-9.0, 22.6], [-31.0, 14.6]], 13.2, Cp, top(9.6)).g(1).dec(move |L, h| {
        let n = h.n;
        if n[0] > 0.35 {
            return Some(GV);
        }
        if n[0] < -0.25 {
            return (modp(L[0] + 11.0, 6.0) < 3.4 && L[0] < -11.0 && abs(L[1]) < 9.5).then_some(KB);
        }
        if abs(n[1]) > 0.6 {
            if fuga(L[0]) {
                return Some(KB);
            }
            return (L[2] > 14.4 && L[2] < 21.8 && L[0] > -18.0 && L[0] < 14.0 - (L[2] - 14.4) * 1.36).then_some(GV);
        }
        // le porte salgono nel tetto: due pannelli di vetro ai lati della spina
        if n[2] > 0.9 && L[0] > -10.4 && L[0] < 3.4 && abs(L[1]) > 1.6 {
            return (abs(L[1]) < 8.6).then_some(GV);
        }
        None
    }));
    for sg in [-1.0, 1.0] {
        for (c, R, hw) in [([-20.0, 12.0 * sg, 7.0], 7.0, 3.6), ([21.0, 11.6 * sg, 6.0], 6.0, 3.4)] {
            gomma(&mut W, c, R, hw, sp, 4.0, CH);
        }
    }
    let hip = [-6.0, 4.4, 7.2];
    abitacolo(&mut P, hip, 13.6, 11.0, 9.6, None);
    // bassa e tesa: corsa corta, chi guida molleggia dopo
    let seduto = add(hip, [0.0, 0.0, segue(f, 0.55, 0.18)]);
    pilota::al_volante(&mut P, seduto, [4.0, 4.4, 15.0], 22.4, C, Abiti::da(v, f));
    // sale e torna, mai sotto la posa di fermo: il cofano è a filo delle ruote e lo bucherebbero
    let z = |rit: f64| max(0.65 * (cos(rit * TAU) - cos((f as f64 / 8.0 - rit) * TAU)), 0.0);
    Moto::assi(-20.0, 21.0, z(0.14), z(0.0)).porta(&mut P);
    P.extend(W);
    P
}

/// Utilitaria alta: mezza macchina è vetro, ruote ai quattro angoli sotto parafanghi sporgenti,
/// paraurti grigi non verniciati come scarponi, due fari enormi che fanno la faccia.
fn atos(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    // otto razze, una chiara e una scura: contano le quattro coppie
    let sp = giro(f, 4.0, 3.0);
    let (mut P, mut W) = (vec![], vec![]);
    // plastica grezza dei paraurti e delle modanature
    const PG: Pal = p3(0x878c95, 0x60656e, 0x3c4047);
    const FERRO: Pal = p3(0xd8dce2, 0xb4bac3, 0x70767f);
    let solco = sh3(C, 0.62, 0.5, 0.36);
    // muso corto che sale ripido fino al parabrezza, coda a piombo
    let scocca = pr(
        &[
            [26.4, 3.0],
            [27.0, 11.0],
            [25.6, 14.6],
            [22.6, 16.8],
            [12.6, 21.0],
            [-25.4, 21.0],
            [-26.6, 12.0],
            [-26.0, 3.0],
        ],
        14.0,
        Cp,
        PO,
    );
    let scocca = smusso(piega(scocca, [-26.0, 13.0, 13.4], [27.0, 12.4, 12.4], 0.2, 0.15), 27.0, 12.4, 4.6, 3.4);
    P.push(scocca.g(1).dec(move |L, h| {
        let (n, x, y, z) = (h.n, L[0], abs(L[1]), L[2]);
        if n[2] > 0.9 && x < 12.0 {
            return Some(INT);
        }
        if n[0] > 0.45 {
            // la feritoia fra i fari, con lo stemma chiaro
            return (z > 12.0 && z < 14.4 && y < 4.6).then_some(if y < 0.9 { CH } else { KB });
        }
        if n[0] < -0.45 {
            return (z > 14.5 && y > 8.6).then_some(TL);
        }
        if abs(n[1]) > 0.6 {
            // sottoscocca e passaruota
            if z < 4.6 || [17.6, -17.8].iter().any(|c| hypot(x - c, z - 5.8) < 7.4) {
                return Some(KB);
            }
            // la striscia di plastica sulle porte
            if z > 9.2 && z < 10.8 && x > -11.5 && x < 11.5 {
                return Some(PG);
            }
            if z > 5.6 && [9.6, -7.9, -19.0].iter().any(|p| abs(x - p) < 0.45) {
                return Some(solco);
            }
            return (z > 16.4 && z < 17.9 && [-5.4, -16.2].iter().any(|p| abs(x - p) < 1.3)).then_some(KB);
        }
        None
    }));
    // l'abitacolo: parabrezza inclinato quasi come il cofano, tetto alto ad arco, tre luci di lato
    let serra = pr(
        &[[13.4, 20.4], [4.4, 30.2], [-4.0, 32.0], [-14.0, 32.0], [-22.4, 30.6], [-25.0, 27.2], [-25.8, 20.4]],
        11.9,
        Cp,
        top(9.4),
    );
    P.push(serra.g(1).dec(move |L, h| {
        let (n, x, y, z) = (h.n, L[0], abs(L[1]), L[2]);
        if n[0] > 0.6 {
            return (z > 21.4 && z < 29.4 && y < 9.6).then_some(GV);
        }
        if n[0] < -0.8 {
            if y > 9.2 && z < 25.0 {
                return Some(TL);
            }
            return (z > 21.8 && y < 8.4).then_some(GV);
        }
        if abs(n[1]) < 0.6 || z < 21.4 || z > 29.4 {
            return None;
        }
        // lo specchietto nasce dal triangolo nero, dietro c'è la presa d'aria alta e stretta
        let davanti = 11.8 - (z - 21.0) * 0.9;
        if x > davanti {
            return None;
        }
        if x > 9.0 || x < -20.2 && x > -21.8 && z > 22.4 {
            return Some(KB);
        }
        (x > -7.1 || x < -8.7 && x > -18.8).then_some(GV)
    }));
    let u = Fm::su([0.0; 3], SU3);
    // paraurti alti e grigi che girano sul fianco: bocca, targa e fendinebbia tondi
    P.push(u.fr(2.8, [4.6, 12.2, 23.6], 10.6, [4.2, 12.6, 23.4], 3.6, PG).g(2).dec(|L, h| {
        let (y, z) = (abs(L[1]), L[2]);
        if h.n[0] < 0.5 {
            return None;
        }
        if hypot(y - 9.4, z - 6.2) < 1.7 {
            return Some(HL);
        }
        if y < 3.4 && z > 7.2 && z < 9.4 {
            return Some(WT);
        }
        if y < 5.6 && z > 3.8 && z < 6.4 {
            return Some(KB);
        }
        None
    }));
    P.push(u.fr(2.8, [2.8, 12.2, -24.6], 10.6, [2.6, 12.6, -24.6], 2.4, PG).g(2));
    for sg in [-1.0, 1.0] {
        // i fari a goccia sugli spigoli, che salgono verso il cofano
        let q = Fm::su([24.3, 9.3 * sg, 13.6], [0.8, 0.55 * sg, 0.3]).gira(rot_z(0.3 * sg));
        P.push(q.fr(-2.0, [2.6, 3.9, 0.0], 2.1, [2.2, 3.4, 0.0], 1.7, HL).g(3));
        P.push(Fm::su([10.4, 12.9 * sg, 20.6], SU3).fr(0.0, [0.9, 1.5, 0.0], 3.6, [0.8, 1.3, -0.4], 0.4, KB));
        for x in [17.6, -17.8] {
            let c = [x, 10.8 * sg, 5.8];
            gomma(&mut W, c, 5.8, 2.8, sp, 8.0, FERRO);
        }
    }
    let hip = [-3.0, 4.4, 14.5];
    abitacolo(&mut P, hip, 21.0, 10.0, 9.6, None);
    // passo corto: saltella, chi guida arriva dopo
    let seduto = add(hip, [0.0, 0.0, segue(f, 0.8, 0.18)]);
    pilota::al_volante(&mut P, seduto, [5.6, 4.4, 21.4], 31.4, C, Abiti::da(v, f));
    molle(P, W, f, [-17.8, 17.6], 0.8, 0.12)
}

/// Taxi all'antica: tre volumi dritti, tetto alto, paraurti a trave, scacchi grandi sulle porte
/// e un'insegna fuori misura.
fn taxi(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    let (mut P, mut W) = (vec![], vec![]);
    let u = Fm::su([0.0; 3], SU3);
    let scocca = pr(
        &[
            [32.0, 3.4],
            [33.4, 6.0],
            [33.0, 12.6],
            [30.0, 14.4],
            [15.0, 14.8],
            [-20.0, 14.8],
            [-32.4, 14.0],
            [-33.4, 5.0],
            [-31.4, 3.4],
        ],
        16.0,
        Cp,
        PO,
    );
    let scocca = smusso(piega(scocca, [-33.0, 13.6, 9.0], [33.0, 13.4, 9.0], 0.26, 0.24), 33.4, 13.4, 3.0, 2.4);
    P.push(scocca.g(1).dec(move |L, h| {
        let (n, y, z) = (h.n, abs(L[1]), L[2]);
        if n[2] > 0.9 && y < 11.0 && L[0] < 13.0 && L[0] > -22.0 {
            return Some(INT);
        }
        if n[0] > 0.6 {
            // mascherina a barre
            return (y < 5.4 && z > 8.6 && z < 12.6).then_some(if modp(L[1] + 0.8, 3.2) < 1.6 { CH } else { KB });
        }
        if n[0] < -0.6 {
            return (z > 9.4 && z < 13.0 && y > 6.0).then_some(TL);
        }
        if abs(n[1]) > 0.6 {
            if z < 5.0 {
                return Some(KB);
            }
            if z > 9.0 && z < 13.6 && abs(L[0]) < 13.0 {
                return Some(if odd(L[0] / 2.6) != (z > 11.3) { BK } else { WT });
            }
        }
        None
    }));
    P.push(pr(&[[15.4, 14.4], [8.4, 24.8], [-15.0, 24.8], [-22.6, 14.4]], 12.6, Cp, top(9.8)).g(1).dec(|L, h| {
        let (n, z) = (h.n, L[2]);
        if abs(n[0]) > 0.35 {
            return (z > 15.6 && z < 23.8 && abs(L[1]) < 10.2).then_some(GV);
        }
        let x = L[0];
        (abs(n[1]) > 0.6
            && z > 15.6
            && z < 23.4
            && abs(x + 11.0) > 0.9
            && x < 12.6 - (z - 15.6) * 0.68
            && x > -19.8 + (z - 15.6) * 0.72)
            .then_some(GV)
    }));
    // l'insegna accesa: segue il tetto senza inclinarsi, o cambierebbe tono come se lampeggiasse
    let o = [-3.4, 0.0, 26.0];
    let tetto = cassa(f, [-21.0, 21.0], 0.8, 0.25);
    let mut insegna = dl(
        u.fr(24.8, [3.4, 7.6, -3.4], 28.8, [2.2, 6.4, -3.4], 0.8, p3(EM | 0xfffbe0, EM | 0xffe08a, EM | 0xe0a830)),
        u,
        |L, _| (L[2] < 25.8).then_some(KB),
    );
    Moto::via(sub(tetto.p(o), o)).porta([&mut insegna]);
    W.push(insegna);
    for x in [33.2, -33.0] {
        P.push(u.fr(4.2, [1.8, 13.6, x], 7.8, [1.5, 13.2, x], 1.4, CH).g(2));
    }
    for sg in [-1.0, 1.0] {
        let q = Fm::su([31.6, 9.0 * sg, 10.8], AV);
        P.push(dl(q.fr(0.0, [2.7, 2.7, 0.0], 2.6, [2.5, 2.5, 0.0], 1.4, CH), q, |L, n| {
            (n[2] > 0.6 && hypot(L[0], L[1]) < 2.2).then_some(HL)
        }));
        for x in [21.0, -21.0] {
            let c = [x, 12.6 * sg, 6.4];
            P.push(parafango(c, 6.4, 15.4 * sg, 2.4, Cp));
            gomma(&mut W, c, 6.4, 3.2, sp, 4.0, CH);
        }
    }
    let hip = [-5.0, 4.4, 8.6];
    abitacolo(&mut P, hip, 14.8, 10.6, 9.6, None);
    // molle morbide: dondola lungo, chi guida arriva dopo
    let seduto = add(hip, [0.0, 0.0, segue(f, 0.8, 0.18)]);
    pilota::al_volante(&mut P, seduto, [4.0, 4.4, 15.6], 24.4, C, Abiti::da(v, f));
    molle(P, W, f, [-21.0, 21.0], 0.8, 0.25)
}

/// Furgone dei panini: cassone con la piega di cintura, sportello aperto con banco e tenda a
/// righe sui due fianchi, e un panino a strati sfaccettati largo quanto il tetto.
fn furgone(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    let (mut P, mut W) = (vec![], vec![]);
    let u = Fm::su([0.0; 3], SU3);
    const RS: Pal = p3(0xf0524a, 0xd0342e, 0x8a1a18);
    let scocca = pr(
        &[[32.6, 3.4], [33.4, 16.6], [25.0, 34.6], [-33.0, 35.6], [-34.4, 33.6], [-34.0, 5.0], [-32.4, 3.4]],
        17.0,
        Cp,
        PO,
    );
    let scocca = piega(scocca, [-34.0, 15.4, 14.6], [34.6, 15.0, 14.6], 0.2, 0.2);
    // il muso corto, che sporge sotto il parabrezza
    let muso = pr(&[[35.6, 4.0], [36.2, 12.6], [34.4, 16.4], [28.0, 18.0], [28.0, 4.0]], 16.0, Cp, PO);
    let muso = smusso(piega(muso, [28.0, 14.6, 14.0], [36.0, 14.2, 13.0], 0.3, 0.2), 36.2, 14.2, 3.2, 2.8);
    P.push(muso.g(1).dec(|L, h| (h.n[0] > 0.8 && L[2] > 9.6 && L[2] < 13.0 && abs(L[1]) < 5.4).then_some(KB)));
    P.push(scocca.g(1).dec(|L, h| {
        let (n, x, y, z) = (h.n, L[0], abs(L[1]), L[2]);
        if n[0] > 0.75 {
            return (z > 18.0 && z < 33.0 && y < 12.8 - (z - 18.0) * 0.17).then_some(GV);
        }
        if n[0] < -0.8 {
            return (z > 9.0 && z < 14.0 && y > 9.0).then_some(TL);
        }
        if abs(n[1]) > 0.6 {
            if z < 5.2 {
                return Some(KB);
            }
            if z > 19.6 && z < 31.0 && x > 11.0 && x < 28.6 - (z - 19.6) * 0.47 {
                return Some(GV);
            }
            // sportello aperto: dentro scuro, tre salse in fila sul banco
            if x > -27.0 && x < 6.0 && z > 18.0 && z < 29.6 {
                let q = floor((x + 24.0) / 7.0);
                if z < 23.4 && abs(modp(x + 24.0, 7.0) - 3.5) < 1.3 && q >= 0.0 && q < 4.0 {
                    return Some(if odd(q) { YL } else { RS });
                }
                return Some(INT);
            }
            return (z > 12.2 && z < 14.6).then_some(WT);
        }
        None
    }));
    P.push(u.fr(3.6, [2.0, 14.6, 35.0], 7.6, [1.6, 14.2, 35.0], 1.8, KB));
    for sg in [-1.0, 1.0] {
        let q = Fm::su([34.6, 9.2 * sg, 11.6], AV);
        P.push(dl(q.fr(0.0, [3.0, 3.0, 0.0], 2.4, [2.7, 2.7, 0.0], 1.6, CH), q, |L, n| {
            (n[2] > 0.6 && hypot(L[0], L[1]) < 2.4).then_some(HL)
        }));
        // banco e tenda
        P.push(b([-10.5, 15.8 * sg, 18.0], [17.4, 1.8, 0.7], CH));
        P.push(
            b([-10.5, 15.4 * sg, 30.4], [18.0, 3.6, 0.6], WT)
                .ax(rot_x(sg * 0.6))
                .dec(|L, _| (modp(L[0] + 18.0, 8.0) < 4.0).then_some(RS)),
        );
        P.push(Fm::su([26.8, 15.4 * sg, 20.4], SU3).fr(0.0, [0.9, 1.5, 0.0], 4.6, [0.8, 1.3, 0.0], 0.4, KB));
        for x in [22.5, -21.0] {
            let c = [x, 13.0 * sg, 7.0];
            P.push(parafango(c, 7.0, 16.2 * sg, 2.4, Cp));
            gomma(&mut W, c, 7.0, 3.6, sp, 4.0, CH);
        }
    }
    // il panino: pane, insalata, carne, una fetta di formaggio girata con le punte che cadono, pane
    let o = [-7.0, 0.0, 35.0];
    let (dr, gi, qu) = (Fm::su(o, SU3), Fm { o, ax: rot_z(PI / 8.0), k: 1.0 }, Fm { o, ax: rot_z(PI / 4.0), k: 1.0 });
    let ot = |r: f64| [r, r, 0.0];
    let PA = p3(0xf2ba62, 0xd48f3c, 0x8a5420);
    P.push(dr.fr(0.0, ot(11.0), 4.0, ot(13.0), 7.4, PA));
    P.push(dr.fr(4.0, ot(15.2), 5.8, ot(14.2), 8.6, p3(0x8ad84e, 0x56aa30, 0x2e6a14)));
    P.push(dr.fr(5.8, ot(13.8), 8.8, ot(13.4), 8.0, p3(0x7a462a, 0x54301c, 0x30180c)));
    P.push(qu.fr(6.6, ot(12.8), 9.4, ot(10.4), 0.4, p3(0xffe05a, 0xf6b81e, 0xa87410)));
    P.push(gi.fr(9.4, ot(14.0), 13.4, ot(12.5), 7.8, PA).g(3));
    P.push(
        dl(gi.fr(13.4, ot(12.5), 18.4, ot(7.6), 7.4, PA), gi, |L, _| {
            let (x, y) = (modp(L[0] + 2.0 * floor(L[1] / 4.0), 5.0), modp(L[1], 4.0));
            (x < 1.7 && y < 1.3).then_some(p3(0xfff6d8, 0xf6e4b0, 0xb09a68))
        })
        .g(3),
    );
    // il panino balla in ritardo sul tetto, e il coperchio per ultimo
    let n = P.len();
    // (scivola e salta senza inclinarsi: girando, le facce del pane andrebbero a scacchiera)
    let balla = |rit: f64| [segue(f, 0.4, rit), 0.0, max(segue(f, 0.9, rit), -0.5)];
    Moto::via(balla(0.15)).porta(&mut P[n - 6..]);
    Moto::via(balla(0.2)).porta(&mut P[n - 2..]);
    let hip = [16.0, 4.6, 17.5];
    abitacolo(&mut P, hip, 18.4, 28.0, 11.0, Some(12.0));
    // chi guida arriva dopo la cassa
    let seduto = add(hip, [0.0, 0.0, segue(f, 0.7, 0.18)]);
    pilota::al_volante(&mut P, seduto, [25.0, 4.6, 24.0], 33.8, C, Abiti::da(v, f));
    molle(P, W, f, [-21.0, 22.5], 0.7, 0.12)
}

// ---- moto, bici, monopattino, trattore, motocarro, spazzaneve: solidi a facce, come il pilota ----

/// Taglio piano su un solido a facce: via tutto quello che sta oltre `q` nel verso `n`.
fn taglio(mut p: Prim, n: V3, q: V3) -> Prim {
    let n = nrm(n);
    if let Shape::H { planes, .. } = &mut p.shape {
        planes.push((n, dot(n, q)));
    }
    p
}
/// Prua: gli stessi due tagli a destra e a sinistra, col naso in `q` (y = mezza larghezza della punta).
fn prua(p: Prim, n: V3, q: V3) -> Prim {
    taglio(taglio(p, n, q), [n[0], -n[1], n[2]], [q[0], -q[1], q[2]])
}
/// Lama da `a` a `q`: mezze misure [nel piano del mezzo, di traverso] ai due capi.
fn lama(a: V3, q: V3, ra: [f64; 2], rq: [f64; 2], sm: f64, p: Pal) -> Prim {
    Fm::su(a, sub(q, a)).fr(0.0, [ra[0], ra[1], 0.0], len(sub(q, a)), [rq[0], rq[1], 0.0], sm, p)
}
/// Cubetto smussato (neve, fumo) girato di `a`.
fn zolla(c: V3, r: f64, a: f64, p: Pal) -> Prim {
    let f = Fm { o: c, ax: mat(rot_z(a), rot_y(a * 0.7)), k: 1.0 };
    f.fr(-r * 0.8, [r * 0.8, r * 0.8, 0.0], r * 0.8, [r * 0.7, r * 0.7, 0.0], r * 0.4, p)
}
/// Ruota a poche pale larghe: si leggono anche a grandezza di gara. `n` pale, `cop` il cerchio.
fn pale(P: &mut Vec<Prim>, c: V3, R: f64, hw: f64, spin: f64, n: f64, cop: Pal) {
    const GO: Pal = p3(0x2c2f36, 0x2c2f36, 0x15171b);
    let (cop, scuro) = (p3(cop.c[0], cop.c[0], cop.c[2]), liscio(RD));
    P.push(cy(c, R, hw, TY).dec(move |L, _| {
        if (abs(L[1]) - hw).abs() > 0.06 {
            return None;
        }
        let rr = hypot(L[0], L[2]) / R;
        if rr > 0.7 {
            return Some(GO);
        }
        let m = modp(atan2(L[2], L[0]) + spin, TAU / n) / (TAU / n);
        Some(if rr < 0.2 || m > 0.52 { scuro } else { cop })
    }));
}
/// Il fianco verticale vale quasi 0,5 di luce alla cinepresa della gara e verrebbe a scacchiera: sulle
/// facce di lato si usa la stessa tinta media per i due toni chiari.
fn liscio(p: Pal) -> Pal {
    p3(p.c[1], p.c[1], p.c[2])
}
fn fianchi(p: Prim) -> Prim {
    let q = liscio(p.p);
    p.dec(move |_, h| (abs(h.n[1]) > 0.93).then_some(q))
}
/// Acciaio dei pezzi meccanici, piu' scuro della cromatura.
const AC: Pal = p3(0xd9dee6, 0x9ea7b4, 0x5c6472);

/// Moto da pista: una freccia sola dalla coda alla punta, ruota dietro grossa.
fn moto(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    let (mut P, mut W) = (vec![], vec![]);
    pale(&mut W, [-16.5, 0.0, 9.0], 9.0, 3.2, sp, 4.0, RIM);
    pale(&mut W, [18.5, 0.0, 8.2], 8.2, 2.3, sp, 4.0, RIM);
    // carena sopra la cintura: fianchi che rientrano, punta a V
    let naso = pr(&[[2.0, 16.0], [23.0, 14.0], [27.8, 15.6], [16.0, 25.0], [4.0, 21.5]], 5.0, Cp, top(3.4));
    P.push(prua(naso, [0.46, 0.89, 0.0], [27.4, 0.7, 0.0]).g(1).dec(|L, h| {
        let n = h.n;
        if n[0] > 0.45 && n[2] > 0.5 && L[2] > 19.6 {
            return Some(GL);
        }
        // fari: due tagli obliqui sui piani della punta
        if abs(n[1]) > 0.8 && n[0] > 0.3 && L[0] > 21.0 && L[2] > 15.0 && L[2] < 17.4 {
            return Some(HL);
        }
        // il cruscotto dietro il cupolino, come lo vede chi guida: scuro, con due quadranti accesi
        if n[0] < -0.2 && n[2] > 0.3 && L[0] > 5.0 {
            let q = (L[0] - 11.5).powi(2) + (abs(L[1]) - 1.7).powi(2) < 0.8;
            return Some(if q { p3(EM | 0xfff6a0, EM | 0xffd54a, EM | 0xc99a1a) } else { KB });
        }
        None
    }));
    // sotto la cintura rientra; l'orlo chiaro e' la suola della moto
    let sotto = pr(&[[2.0, 16.0], [23.0, 14.0], [12.5, 7.0], [-6.0, 5.0], [-7.0, 9.0]], 3.4, Cp, top(5.0));
    P.push(sotto.g(1).dec(|L, _| (L[2] < 7.6 + (L[0] + 7.0) * 0.12).then_some(WT)));
    // sella e coda a lama
    P.push(
        pr(&[[-12.0, 15.0], [4.0, 14.0], [6.0, 21.4], [-14.0, 21.0]], 4.2, Cp, top(3.2))
            .g(1)
            .dec(|L, h| (h.n[2] > 0.9 && L[0] < 0.0).then_some(KB)),
    );
    let coda = pr(&[[-9.0, 16.0], [-8.0, 21.6], [-23.4, 25.6], [-25.2, 24.0], [-14.0, 17.4]], 3.8, Cp, top(2.5));
    P.push(
        prua(coda, [-0.24, 0.95, 0.18], [-24.8, 0.8, 24.6])
            .g(1)
            .dec(|L, h| (h.n[0] < -0.5 && L[0] < -21.0).then_some(TL)),
    );
    // motore, forcellone e forcella: pezzi unici che abbracciano le ruote (e stanno con loro, non col telaio)
    P.push(pr(&[[-9.0, 8.0], [3.0, 6.5], [4.0, 16.0], [-9.0, 16.0]], 3.6, RD, top(3.2)).g(2));
    W.push(fianchi(pr(&[[-18.4, 7.8], [-17.4, 10.8], [-4.0, 13.5], [-4.0, 9.0]], 4.0, AC, PO)).g(3));
    W.push(fianchi(pr(&[[17.0, 7.0], [20.0, 7.6], [17.6, 16.0], [13.4, 16.0]], 3.2, AC, PO)).g(4));
    P.push(lama([-4.0, -4.6, 7.6], [-21.5, -5.4, 15.6], [1.4, 1.3], [2.3, 1.8], 0.8, CH).g(5));
    rider(
        &mut P,
        Rider {
            hip: [-6.0, 0.0, 23.0 + segue(f, 0.7, 0.14)],
            lean: 1.05 + 0.03 * onda(f, 0.2),
            c: C,
            hands: Some(sym([13.0, 4.0, 22.0])),
            knees: Some(sym([4.0, 5.5, 16.5])),
            feet: sym([-4.0, 5.0, 11.0]),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    // la piega: più si sta in alto più ci si sposta di lato (a strati: girando davvero, il cupolino
    // andrebbe a scacchiera); la testa arriva dopo
    capo(&mut P, [0.0, 0.7 * onda(f, 0.12), segue(f, 0.4, 0.2)]);
    let lato = 0.6 * onda(f, 0.0);
    Moto::via([0.0, lato, 0.0]).porta(&mut P);
    molle(P, W, f, [-16.5, 18.5], 0.7, 0.0)
}

/// Bici da cronometro: tubi a lama, ruota davanti a tre pale, dietro lenticolare, manubrio a corna,
/// pilota raccolto sulle prese basse.
fn bici(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 3.0, 3.0);
    let mut P = vec![];
    let BB = [0.0, 0.0, 10.0];
    const WR: f64 = 10.5;
    const HW: f64 = 0.9;
    let RW = [-19.0, 0.0, WR];
    let FW = [20.0, 0.0, WR];
    const BI: Pal = p3(0xf2f5f9, 0xf2f5f9, 0xa9b0bb);
    const NE: Pal = p3(0x2a2d34, 0x2a2d34, 0x14161a);
    let fianco = move |L: V3| {
        (abs(abs(L[1]) - HW) < 0.06)
            .then(|| (hypot(L[0], L[2]) / WR, modp(atan2(L[2], L[0]) + sp, TAU / 3.0) / (TAU / 3.0)))
    };
    P.push(cy(RW, WR, HW, KB).dec(move |L, _| {
        let (rr, m) = fianco(L)?;
        Some(if rr > 0.84 || rr < 0.18 || ((m < 0.16 || m > 0.84) && rr > 0.3 && rr < 0.72) { NE } else { BI })
    }));
    P.push(
        cy(FW, WR, HW, KB)
            .cut(move |L, _| fianco(L).is_some_and(|(rr, m)| rr > 0.2 && rr < 0.68 && m > 0.18 + 0.055 / rr))
            .dec(move |L, _| fianco(L).map(|(rr, _)| if rr < 0.8 { BI } else { NE })),
    );
    // telaio: lame profonde nel piano della bici, strette di traverso
    let telaio = [
        pr(&[[-3.0, 11.5], [-1.0, 7.8], [2.6, 8.2], [18.6, 18.6], [15.6, 25.4], [13.4, 25.0]], 1.25, Cp, PO).g(1),
        lama([-5.8, 0.0, 23.4], [15.0, 0.0, 24.2], [1.2, 1.0], [1.3, 1.1], 0.4, Cp).g(1),
        lama([-1.0, 0.0, 10.5], [-6.6, 0.0, 25.2], [1.9, 1.1], [1.2, 1.0], 0.4, Cp).g(1),
        lama(BB, [-19.0, 0.0, WR], [1.6, 1.5], [1.0, 1.7], 0.4, Cp).g(1),
        lama([-4.4, 0.0, 19.4], [-19.0, 0.0, WR], [1.2, 1.1], [0.9, 1.7], 0.4, Cp).g(1),
        lama([17.0, 0.0, 20.4], [20.2, 0.0, WR - 0.8], [1.8, 1.6], [1.0, 1.6], 0.4, Cp).g(1),
    ];
    P.extend(telaio.map(fianchi));
    P.extend([
        pr(&[[-13.0, 26.6], [-12.4, 24.8], [-3.6, 24.8], [-2.6, 25.8]], 1.9, KB, top(1.5)).g(2),
        lama([15.4, 0.0, 24.6], [17.2, 0.0, 26.6], [1.3, 1.0], [1.1, 1.0], 0.3, KB).g(3),
        lama([17.4, -4.6, 26.4], [17.4, 4.6, 26.4], [0.9, 1.0], [0.9, 1.0], 0.3, KB).g(3),
    ]);
    for sg in [-1.0, 1.0] {
        P.push(lama([16.8, 3.8 * sg, 26.4], [21.4, 3.8 * sg, 25.2], [0.9, 0.9], [0.9, 0.9], 0.3, KB).g(3));
        P.push(lama([21.0, 3.8 * sg, 26.0], [18.6, 3.8 * sg, 21.4], [0.9, 0.9], [0.9, 0.9], 0.3, KB).g(3));
    }
    // il pedale in alto va in avanti, come le ruote; il bacino va verso la gamba che spinge e
    // il busto sobbalza a ogni spinta
    let cr = -(f as f64) * PI / 4.0;
    let hip = [-6.5, 1.0 * sin(cr), 28.5 - 0.5 * sin(2.0 * cr)];
    let mut knees = [[0.0; 3]; 2];
    let mut feet = [[0.0; 3]; 2];
    for (i, sg) in [(0usize, -1.0), (1, 1.0)] {
        let a = cr + if i > 0 { PI } else { 0.0 };
        let pd = [cos(a) * 5.2, 4.0 * sg, 10.0 + sin(a) * 5.2];
        let hp = add(hip, [0.0, 3.4 * sg, 0.0]);
        let d = hypot(pd[0] - hp[0], pd[2] - hp[2]);
        let L1 = 11.5;
        let h_ = sqrt(max(0.0, L1 * L1 - d * d / 4.0));
        let dx = (pd[0] - hp[0]) / d;
        let dz = (pd[2] - hp[2]) / d;
        knees[i] = [(hp[0] + pd[0]) / 2.0 - dz * h_, 4.4 * sg, (hp[2] + pd[2]) / 2.0 + dx * h_];
        feet[i] = pd;
        P.push(lama([0.0, 2.2 * sg, 10.0], [pd[0], 2.4 * sg, pd[2]], [1.2, 0.6], [0.8, 0.6], 0.2, KB).g(7));
    }
    P.push(cy(BB, 3.3, 1.7, liscio(AC)).g(7));
    rider(
        &mut P,
        Rider {
            hip,
            lean: 1.12,
            c: C,
            hands: Some(sym([19.6, 3.8, 23.4])),
            knees: Some(knees),
            feet,
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    // la caviglia: punta in giù quando il pedale è in basso, tallone in giù quando è in alto
    for (i, pd) in feet.into_iter().enumerate() {
        let a = 0.28 * (10.0 - pd[2]) / 5.2;
        Moto::new(a, 0.0, pd, 0.0).porta(P.iter_mut().filter(|p| p.g == Some(74 + i as i32)));
    }
    // la bici dondola al contrario del bacino
    Moto::new(0.0, 0.04 * sin(cr), [0.0; 3], 0.0).porta(&mut P);
    P
}

/// Monopattino: pedana e piantone come un foglio piegato, ruota davanti fuori misura.
fn monopattino(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    // la spinta: il piede a terra va indietro, si stacca e torna avanti per aria; nella spinta il
    // bacino scende (il ginocchio d'appoggio si piega) e il busto si butta avanti
    let q = f as f64 / 8.0;
    let (av, alza) = passo(0.225 + q, 0.45, 12.0, 5.0);
    let piede = [-7.0 + av, -5.2, 1.5 + alza];
    let hip = [-1.0 + 0.6 * onda(f, 0.05), 0.0, 20.0 - 1.7 * salto(f, 0.0) + 0.5 * salto(f, 0.5)];
    let sotto = |i: f64, p: V3| (add(hip, [0.0, 2.4 * i, 0.0]), add(p, [0.0, 0.0, 1.37]));
    let ((h0, a0), (h1, a1)) = (sotto(-1.0, piede), sotto(1.0, [2.0, 3.0, 5.8]));
    let mut P = vec![];
    pale(&mut P, [-13.4, 0.0, 4.2], 4.2, 1.9, sp, 4.0, RIM);
    pale(&mut P, [14.4, 0.0, 5.3], 5.3, 2.0, sp, 4.0, RIM);
    P.push(pr(&[[-10.5, 1.6], [7.0, 1.6], [10.5, 4.2], [-12.5, 4.2]], 3.7, Cp, top(4.4)).g(1).dec(|L, h| {
        if h.n[2] > 0.9 {
            return (abs(L[1]) < 3.2 && L[0] < 6.0).then_some(KB);
        }
        (L[2] < 2.6).then_some(WT)
    }));
    // il collo sale dietro la ruota e la abbraccia
    P.push(fianchi(pr(&[[5.0, 2.2], [8.6, 2.2], [15.2, 12.0], [11.4, 13.4]], 3.0, Cp, top(2.4))).g(1));
    P.push(fianchi(pr(&[[13.0, 4.8], [15.6, 4.8], [15.2, 12.4], [11.6, 12.4]], 2.7, Cp, PO)).g(1));
    P.push(
        lama([13.0, 0.0, 11.0], [10.9, 0.0, 27.4], [2.1, 1.7], [1.2, 1.1], 0.5, Cp)
            .g(1)
            .dec(move |_, h| (abs(h.n[1]) > 0.93).then_some(liscio(Cp))),
    );
    // faro a barra verticale
    P.push(lama([12.6, 0.0, 20.4], [12.1, 0.0, 24.2], [1.3, 1.5], [1.3, 1.5], 0.3, HL).g(1));
    // parafango a cuneo
    P.push(pr(&[[-19.0, 7.2], [-17.6, 9.0], [-10.0, 9.0], [-8.4, 4.0], [-10.6, 4.0]], 2.4, Cp, top(2.0)).g(1));
    P.push(lama([11.0, -6.6, 28.0], [11.0, 6.6, 28.0], [1.1, 1.1], [1.1, 1.1], 0.4, KB).g(2));
    rider(
        &mut P,
        Rider {
            hip,
            lean: 0.25 + 0.09 * onda(f, 0.0),
            c: C,
            hands: Some(sym([10.0, 5.0, 28.0])),
            knees: Some([ik(h0, a0, 9.0, 9.3, AV), ik(h1, a1, 8.2, 5.4, AV)]),
            feet: [piede, [2.0, 3.0, 5.8]],
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    // la testa resta indietro a ogni spinta
    capo(&mut P, [segue(f, 0.5, 0.15), 0.0, 0.0]);
    P
}

/// Trattore: cofano a prua, ruote dietro enormi, tettoia a lastra, camino a tromba.
fn trattore(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    // l'angolo della ruota davanti; quella dietro, grande il doppio, fa metà giro
    let sp = sp8(f);
    let (mut P, mut W) = (vec![], vec![]);
    const YR: Pal = p3(0xfff08a, 0xf0c040, 0x9a761c);
    // `n` tasselli: il giro di 8 fotogrammi ne scorre un numero intero
    let gomma = |c: V3, R: f64, hw: f64, spin: f64, n: f64| {
        cy(c, R, hw, TY).dec(move |L, _| {
            let m = modp(atan2(L[2], L[0]) + spin, TAU / n) / (TAU / n);
            let scuro = p3(0x2a2d32, 0x15171a, 0x08090a);
            if abs(abs(L[1]) - hw) > 0.06 {
                return (m < 0.42).then_some(scuro);
            }
            let rr = hypot(L[0], L[2]) / R;
            if rr > 0.6 {
                return Some(liscio(if rr > 0.84 && m < 0.42 { scuro } else { p3(0, 0x2e3138, 0x15171b) }));
            }
            // quattro tagli nel cerchio: si vede girare
            let q = modp(atan2(L[2], L[0]) + spin, PI / 2.0);
            Some(if rr < 0.2 || (rr > 0.34 && rr < 0.5 && q < 0.7) {
                liscio(RD)
            } else {
                p3(0xf6cf4c, 0xf6cf4c, 0x9a761c)
            })
        })
    };
    // cofano: due spioventi sopra la cintura, fianchi che rientrano sotto, muso a V
    let muso = |p: Prim| prua(p, [0.5, 0.866, 0.0], [28.4, 1.6, 0.0]);
    let griglia = |L: V3, n: V3| {
        if n[0] < 0.4 || n[2] > 0.6 {
            return None;
        }
        let y = abs(L[1]);
        if L[2] > 17.0 && y > 3.4 {
            return Some(HL);
        }
        Some(if modp(y + 0.6, 2.2) < 1.2 && L[2] > 10.5 { KB } else { AC })
    };
    P.push(muso(pr(&[[-5.0, 15.6], [28.5, 15.6], [27.4, 20.0], [-5.0, 22.4]], 6.8, Cp, top(4.6))).g(1).dec(
        move |L, h| {
            griglia(L, h.n).or_else(|| {
                (abs(h.n[1]) > 0.6 && L[2] > 17.2 && L[2] < 20.0 && L[0] > 3.0 && L[0] < 18.0 && modp(L[0], 5.0) < 2.2)
                    .then_some(KB)
            })
        },
    ));
    P.push(muso(pr(&[[-5.0, 9.0], [23.0, 9.0], [28.5, 15.6], [-5.0, 15.6]], 6.4, Cp, top(6.8))).g(1).dec(
        move |L, h| {
            griglia(L, h.n).or_else(|| (abs(h.n[1]) > 0.93).then_some(liscio(if L[2] > 13.8 { YR } else { Cp })))
        },
    ));
    // telaio dietro, assale davanti, sedile
    P.push(pr(&[[-24.0, 8.0], [-5.0, 8.0], [-5.0, 16.0], [-22.0, 16.0]], 8.0, Cp, top(7.4)).g(1));
    P.push(lama([18.0, -9.0, 6.4], [18.0, 9.0, 6.4], [1.8, 1.8], [1.8, 1.8], 0.6, KB));
    P.push(pr(&[[-21.0, 15.0], [-12.6, 15.0], [-12.6, 17.2], [-21.0, 17.4]], 4.4, KB, top(4.0)).g(2));
    P.push(pr(&[[-22.0, 16.0], [-19.6, 16.0], [-21.4, 25.0], [-23.2, 25.0]], 4.4, KB, top(3.6)).g(2));
    for sg in [-1.0, 1.0] {
        W.push(gomma([-14.0, 13.6 * sg, 12.6], 12.6, 4.2, sp * 0.5, 12.0));
        W.push(gomma([18.0, 10.0 * sg, 6.0], 6.0, 2.8, sp, 6.0));
        // parafango piegato in tre facce
        P.push(
            pr(
                &[[-27.0, 20.0], [-20.5, 27.0], [-7.5, 27.0], [-1.0, 20.0]],
                3.0,
                Cp,
                PrOpt { y: 11.4 * sg, top: Some(2.1), ..PO },
            )
            .g(3),
        );
        P.push(lama([-22.6, 8.6 * sg, 16.0], [-21.6, 8.6 * sg, 40.4], [0.9, 0.9], [0.9, 0.9], 0.2, KB).g(4));
        P.push(lama([-2.8, 8.6 * sg, 16.0], [-4.0, 8.6 * sg, 40.4], [0.9, 0.9], [0.9, 0.9], 0.2, KB).g(4));
    }
    // tettoia: orlo che sporge, cima smussata
    let t = Fm { o: [-13.6, 0.0, 0.0], ax: AX, k: 1.0 };
    P.push(t.fr(39.8, [12.2, 11.4, 0.0], 41.4, [12.6, 11.8, 0.0], 3.0, Cp).g(5));
    P.push(t.fr(41.4, [12.6, 11.8, 0.0], 43.0, [9.6, 8.8, 0.0], 3.0, Cp).g(5));
    // camino a tromba e fumo a blocchi
    P.push(lama([12.0, -3.0, 19.0], [12.0, -3.0, 28.0], [1.3, 1.3], [1.3, 1.3], 0.5, KB).g(6));
    // il coperchio del camino balla a ogni scoppio
    P.push(lama([12.0, -3.0, 27.0], [11.6, -3.0, 32.0], [1.4, 1.4], [2.4, 2.4], 0.9, KB).g(6));
    Moto::via([0.0, 0.0, (f & 1) as f64 * 1.1]).porta(P.last_mut());
    for i in 0..3 {
        let k_ = modp(f as f64 / 8.0 + i as f64 / 3.0, 1.0);
        // cresce, resta indietro e svanisce assottigliandosi (non di colpo)
        W.push(zolla(
            [12.0 - k_ * (4.0 + 8.0 * k_), -3.0, 33.4 + k_ * 9.0],
            0.5 + 2.6 * sin(PI * k_.powf(0.7)),
            i as f64 * 1.1 + k_ * 1.2,
            p3(0xf2f4f8, 0xc4cad4, 0x868e9c),
        ));
    }
    // volante e piantone
    P.push(
        tubo([-3.5, 0.0, 22.9], [-3.9, 0.0, 23.6], 3.3, KB)
            .dec(|L, _| (hypot(L[0], L[2]) < 2.1).then_some(p3(0x23262c, 0x15171b, 0x0c0d10)))
            .g(8),
    );
    P.push(lama([-3.7, 0.0, 23.4], [-1.0, 0.0, 20.0], [0.6, 0.9], [0.7, 0.9], 0.2, KB).g(8));
    rider(
        &mut P,
        Rider {
            hip: [-15.0, 0.0, 18.0 + segue(f, 0.9, 0.16)],
            lean: 0.12 + 0.05 * onda(f, 0.2),
            c: C,
            hands: Some(sym([-4.0, 3.0, 23.0])),
            knees: Some(sym([-7.0, 4.0, 20.0])),
            feet: sym([-4.0, 4.0, 13.5]),
            ab: Abiti::da(v, f),
            tetto: Some(39.8),
            ..Default::default()
        },
    );
    // dietro non ci sono molle: beccheggia il muso
    Moto::assi(-14.0, 18.0, 0.35 * onda(f, 0.15), 0.9 * onda(f, 0.0)).porta(&mut P);
    P.extend(W);
    P
}

/// Motocarro: testone col mento sopra una ruota sola, cassone svasato e troppo carico.
fn motocarro(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    let (mut P, mut W) = (vec![], vec![]);
    const WD: Pal = p3(0xf0dcae, 0xcaa870, 0x7e6038);
    const WS: Pal = p3(0xa8875a, 0x7e6038, 0x4c3820);
    P.push(pr(&[[-4.0, 15.4], [21.4, 15.4], [14.0, 31.0], [-3.4, 31.0]], 8.5, Cp, top(7.1)).g(1).dec(|L, h| {
        let n = h.n;
        if n[0] > 0.3 && L[2] > 17.8 && L[2] < 29.8 && abs(L[1]) < 7.7 - (L[2] - 15.4) * 0.09 {
            return Some(GV);
        }
        (abs(n[1]) > 0.6 && L[2] > 18.0 && L[2] < 28.8 && L[0] > -1.0 && L[0] < 18.9 - (L[2] - 15.4) * 0.47)
            .then_some(GV)
    }));
    let mento = pr(&[[-4.0, 5.4], [7.0, 5.4], [23.0, 11.4], [21.4, 15.4], [-4.0, 15.4]], 7.2, Cp, top(8.5));
    P.push(prua(mento, [0.6, 0.8, 0.0], [23.0, 4.6, 0.0]).g(1).dec(|L, h| {
        let (n, y) = (h.n, abs(L[1]));
        // fari a barra sugli spigoli, come gli occhi del pilota, e una bocca sottile
        if n[0] > 0.4 && abs(n[1]) > 0.5 && y > 5.0 && y < 7.3 && L[2] > 10.6 && L[2] < 14.6 {
            return Some(HL);
        }
        if n[0] > 0.8 && y < 3.0 && L[2] > 11.8 && L[2] < 13.2 {
            return Some(KB);
        }
        if L[2] < 7.4 + max(0.0, L[0] - 7.0) * 0.36 {
            return Some(WT);
        }
        None
    }));
    pale(&mut W, [15.0, 0.0, 6.0], 6.0, 2.4, sp, 4.0, RIM);
    for sg in [-1.0, 1.0] {
        pale(&mut W, [-24.0, 9.6 * sg, 5.4], 5.4, 2.2, sp, 4.0, RIM);
    }
    P.push(pr(&[[-33.0, 5.6], [-4.0, 5.6], [-4.0, 9.0], [-34.0, 9.0]], 6.0, KB, top(6.6)).g(2));
    // cassone svasato: assi larghe fuori, fondo in ombra
    let t = Fm { o: [-20.4, 0.0, 0.0], ax: AX, k: 1.0 };
    P.push(t.fr(8.6, [14.4, 9.0, 0.0], 17.0, [15.8, 11.6, 0.0], 1.0, WD).g(3).dec(|L, h| {
        if h.n[2] > 0.9 {
            return (abs(L[1]) < 10.4 && abs(L[0] + 20.4) < 14.6).then_some(WS);
        }
        (abs(L[2] - 12.8) < 0.5).then_some(WS)
    }));
    let scatola = |x: f64, y: f64, z: f64, r: [f64; 2], h: f64, a: f64, p: Pal| {
        let q = Fm { o: [x, y, z], ax: rot_z(a), k: 1.0 };
        q.fr(0.0, [r[0] * 0.9, r[1] * 0.9, 0.0], h, [r[0], r[1], 0.0], 0.7, p)
    };
    let n = P.len();
    P.extend([
        scatola(-27.6, 4.4, 15.0, [5.6, 5.0], 7.6, 0.08, p3(0xff9a86, 0xe04b3a, 0x902a20)),
        scatola(-13.0, -4.4, 15.0, [5.0, 5.0], 6.6, -0.1, OR),
        scatola(-26.4, -5.6, 15.0, [5.2, 4.4], 4.8, 0.0, p3(0xb4e88a, 0x5aa84a, 0x2a6a2a)),
        scatola(-12.6, 5.6, 15.0, [4.6, 4.2], 4.2, 0.12, YL),
    ]);
    // il carico salta, una cassa dopo l'altra
    for (p, r) in P[n..].iter_mut().zip([0.3, 0.12, 0.38, 0.2]) {
        Moto::via([0.0, 0.0, 1.7 * salto(f, r)]).porta([p]);
    }
    pilota::interno(&mut P, -3.0, 17.0, 15.6, 7.0, [4.0, 0.0, 14.5], true);
    let seduto = [4.0, 0.0, 14.5 + segue(f, 0.7, 0.16)];
    pilota::al_volante(&mut P, seduto, [12.0, 0.0, 20.6], 30.6, C, Abiti::da(v, f));
    molle(P, W, f, [-24.0, 15.0], 0.75, 0.2)
}

/// Spazzaneve: vomere a V da rompighiaccio, cabina a torretta, tramoggia svasata.
fn spazzaneve(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    let (mut P, mut W) = (vec![], vec![]);
    // il vomere struscia e prende le botte per primo, poi la cabina, poi la tramoggia
    let mut vomere = vec![];
    P.push(pr(&[[-8.0, 20.4], [18.8, 20.4], [11.6, 36.0], [-7.2, 36.0]], 12.2, Cp, top(10.9)).g(1).dec(|L, h| {
        let n = h.n;
        if n[0] > 0.3 && L[2] > 21.8 && L[2] < 34.8 && abs(L[1]) < 11.2 - (L[2] - 20.4) * 0.08 {
            return Some(GV);
        }
        (abs(n[1]) > 0.6 && L[2] > 22.0 && L[2] < 33.8 && L[0] > -5.0 && L[0] < 16.4 - (L[2] - 21.0) * 0.47)
            .then_some(GV)
    }));
    let muso = pr(&[[-8.0, 8.0], [17.4, 8.0], [20.6, 13.0], [18.8, 20.4], [-8.0, 20.4]], 10.8, Cp, top(12.2));
    P.push(prua(muso, [0.6, 0.8, 0.0], [20.4, 8.6, 0.0]).g(1).dec(|L, h| {
        let (n, y) = (h.n, abs(L[1]));
        if n[0] > 0.8 && y > 4.8 && y < 8.4 && L[2] > 16.4 && L[2] < 19.6 {
            return Some(HL);
        }
        (abs(n[1]) > 0.5 && L[2] > 18.2).then_some(WT)
    }));
    P.push(pr(&[[-38.6, 8.0], [18.0, 8.0], [18.0, 13.0], [-40.0, 13.0]], 9.4, KB, top(10.4)).g(2));
    // tramoggia del sale: svasata, col coperchio smussato
    let t = Fm { o: [-24.4, 0.0, 0.0], ax: AX, k: 1.0 };
    P.push(t.fr(13.0, [11.0, 8.0, 0.0], 24.0, [14.4, 11.6, 0.0], 2.0, OR).g(3));
    P.push(t.fr(24.0, [14.4, 11.6, 0.0], 27.6, [10.6, 7.6, 0.0], 2.0, OR).g(3));
    let n = P.len();
    Moto::via([0.0, 0.0, max(segue(f, 0.8, 0.2), -0.5)]).porta(&mut P[n - 2..]);
    // il vomere: due ali che si aprono dalla punta e crescono verso fuori, ognuna in due facce
    const NR: Pal = p3(0x33353c, 0x26282e, 0x141518);
    const GI: Pal = p3(0xffe45c, 0xffc928, 0xb8861a);
    for sg in [-1.0, 1.0] {
        let ax = nrm([18.5, 9.5 * sg, 0.0]);
        let q = Fm { o: [23.2, 9.25 * sg, 0.0], ax: [ax, [-ax[1], ax[0], 0.0], [0.0, 0.0, 1.0]], k: 1.0 };
        let righe = move |L: V3, n: V3| (n[0] > 0.2 && modp(L[1] * sg + L[2] * 0.9, 7.0) < 3.1).then_some(NR);
        // tagliate in mezzeria, ai lati e lungo l'orlo che sale
        let ala = |p: Prim| {
            let p = taglio(p, [0.0, -sg, 0.0], [0.0, 0.0, 0.0]);
            let p = taglio(p, [0.0, sg, 0.0], [0.0, 18.6 * sg, 0.0]);
            taglio(p, [0.0, -0.17 * sg, 1.0], [0.0, 0.0, 15.8]).g(4)
        };
        // sotto spiana, sopra sta dritta: quattro facce, quattro toni
        vomere.push(ala(dl(q.fr(0.8, [0.9, 16.0, 7.3], 10.0, [0.9, 16.0, 0.0], 0.1, GI), q, righe)));
        vomere.push(ala(q.fr(10.0, [0.9, 16.0, 0.0], 21.0, [0.9, 16.0, 0.0], 0.1, GI)));
    }
    Moto::via([0.0, 0.0, 1.1 * salto(f, 0.0)]).porta(&mut vomere);
    P.push(lama([16.0, 0.0, 8.6], [27.0, 0.0, 7.6], [2.4, 4.0], [2.0, 2.4], 0.8, KB));
    // lampeggiante a barra: le due metà si alternano, una volta per ciclo
    let b0 = Fm { o: [3.0, 0.0, 0.0], ax: AX, k: 1.0 };
    P.push(
        b0.fr(36.0, [1.7, 4.6, 0.0], 38.0, [1.2, 4.0, 0.0], 0.5, p3(0xc98a3a, 0xa86a20, 0x6a4010))
            .dec(move |L, _| ((L[1] > 0.0) == (f % 8 > 3)).then_some(p3(EM | 0xffe680, EM | 0xffb13b, EM | 0xf28c28))),
    );
    // la neve: zolle vicine partono in momenti lontani (se no fanno una collana), si aprono verso i
    // lati, crescono e si sbriciolano
    for i in 0..9 {
        let k_ = modp(f as f64 / 8.0 + i as f64 * 0.382, 1.0);
        let y = -18.0 + i as f64 * 4.5;
        W.push(zolla(
            [36.0 - abs(y) * 0.4 + k_ * (14.0 - k_ * 5.0), y * (1.0 + k_ * 0.2), 6.0 + sin(k_ * PI) * 17.0],
            0.7 + 1.5 * sin(k_ * PI),
            i as f64 + k_ * 2.0,
            p3(0xffffff, 0xe4edf6, 0xb4c6dc),
        ));
    }
    for sg in [-1.0, 1.0] {
        pale(&mut W, [8.0, 12.0 * sg, 7.6], 7.6, 3.2, sp, 4.0, RIM);
        pale(&mut W, [-26.0, 12.0 * sg, 7.6], 7.6, 3.2, sp, 4.0, RIM);
    }
    pilota::interno(&mut P, -7.0, 15.0, 20.8, 11.0, [1.0, 4.4, 20.0], true);
    let seduto = [1.0, 4.4, 20.0 + segue(f, 0.7, 0.16)];
    pilota::al_volante(&mut P, seduto, [10.0, 4.4, 26.6], 35.6, C, Abiti::da(v, f));
    W.extend(vomere);
    molle(P, W, f, [-26.0, 8.0], 0.7, 0.15)
}

/// Un blocco di schiuma: spigoloso e girato, come i ricci del pilota. Tutti nello stesso gruppo,
/// così la montagna è una massa sola.
fn sbuffo(P: &mut Vec<Prim>, c: V3, r: f64, i: usize) {
    const SCH: Pal = p3(0xffffff, 0xdcebf8, 0xa9c6e2);
    let f = Fm { o: c, ax: mat(rot_z(0.5 + i as f64 * 1.3), rot_x(0.16)), k: 1.0 };
    P.push(f.fr(-r * 0.8, [r * 0.86, r * 0.8, 0.0], r * 0.1, [r, r * 0.94, 0.0], r * 0.5, SCH).g(20));
    P.push(f.fr(r * 0.1, [r, r * 0.94, 0.0], r * 0.8, [r * 0.55, r * 0.5, 0.0], r * 0.5, SCH).g(20));
}

/// Sezione a otto lati con gli spigoli sui fianchi: chiara sopra, piena sotto, scura la pancia.
fn otto(r: f64, z: f64) -> [[f64; 2]; 8] {
    [0, 1, 2, 3, 4, 5, 6, 7].map(|i| {
        let a = i as f64 * TAU / 8.0;
        [cos(a) * r, z + sin(a) * r]
    })
}

fn carrello(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    let (mut P, mut W) = (vec![], vec![]);
    rider(
        &mut P,
        Rider {
            hip: [-2.0, 0.0, 13.0 + max(segue(f, 0.55, 0.16), -0.4)],
            lean: 0.05 + 0.07 * onda(f, 0.15),
            c: C,
            hands: Some(sym([12.0, 7.2, 20.6])),
            knees: Some(sym([7.0, 3.8, 21.5])),
            feet: sym([14.5, 3.4, 20.0]),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    capo(&mut P, [segue(f, 0.3, 0.2), 0.0, 0.0]);
    // il cesto: un cuneo svasato, alto verso il maniglione, con poche finestre grandi
    const BUIO: Pal = p3(0x59647a, 0x3d465a, 0x252b39);
    let griglia = |L: V3, h: &Hit| -> Option<Pal> {
        let n = h.n;
        if n[2] > 0.8 {
            return Some(BUIO);
        }
        let (u, passo) = if abs(n[1]) > 0.6 { (L[0] + 0.4, 4.6) } else { (L[1] + 2.3, 4.6) };
        let riga = L[2] > 11.6 && L[2] < 14.2 || L[2] > 15.6 && L[2] < 18.2;
        (riga && modp(u, passo) < 2.8).then_some(BUIO)
    };
    P.push(pr(&[[-11.0, 9.0], [10.0, 10.4], [13.6, 18.6], [-12.6, 21.4]], 6.4, CH, top(8.6)).dec(griglia).g(1));
    // il bordo e il maniglione, del colore del mezzo
    let (r0, r1) = ([-12.6, 21.4], [13.6, 18.6]);
    for sg in [-1.0, 1.0] {
        P.push(trave([r0[0], 8.5 * sg, r0[1]], [r1[0], 8.1 * sg, r1[1]], [0.9, 0.9], [0.9, 0.9], Cp).g(2));
        P.push(trave([-12.4, 7.4 * sg, 20.6], [-16.6, 7.4 * sg, 24.6], [0.9, 0.8], [0.9, 0.8], Cp).g(2));
    }
    for r in [r0, r1] {
        P.push(trave([r[0], -8.8, r[1]], [r[0], 8.8, r[1]], [0.9, 0.9], [0.9, 0.9], Cp).g(2));
    }
    P.push(trave([-16.6, -9.0, 24.6], [-16.6, 9.0, 24.6], [1.4, 1.4], [1.4, 1.4], Cp).g(3));
    // telaio a C: montanti dietro, longheroni bassi, ruotone con la forcella
    for sg in [-1.0, 1.0] {
        P.push(trave([-11.6, 6.6 * sg, 12.0], [-10.0, 7.0 * sg, 6.0], [0.9, 0.8], [0.9, 0.8], CH).g(4));
        P.push(trave([-11.0, 7.0 * sg, 6.6], [11.6, 6.0 * sg, 6.6], [0.8, 0.8], [0.8, 0.8], CH).g(4));
        for (x, y) in [(-10.0, 7.0), (10.6, 6.0)] {
            let n = W.len();
            W.push(Fm::su([x, y * sg, 0.0], [0.0, 0.0, 1.0]).fr(3.0, [1.1, 1.9, 0.0], 7.2, [1.9, 1.7, 0.0], 0.5, KB));
            wh(&mut W, [x, y * sg, 3.1], 3.1, 1.3, sp, Wo { n: 4.0, ..WN });
            // quelle davanti sfarfallano sul perno, due volte per ciclo e non insieme
            if x > 0.0 {
                let a = 0.45 * sin(f as f64 / 4.0 * TAU) * if sg > 0.0 { 1.0 } else { -0.8 };
                let perno = Moto { r: rot_ypr(a, 0.0, 0.0), pv: [x, y * sg, 0.0], t: [0.0; 3] };
                perno.porta(&mut W[n..]);
            }
        }
    }
    // niente molle: il cesto sobbalza secco, il retro subito dopo il davanti
    molle(P, W, f, [-10.0, 10.6], 0.85, 0.2)
}

fn sedia(C: u32, f: u32, v: u64) -> Vec<Prim> {
    // sedia da gaming a misura del pilota: seduta all'altezza del ginocchio, coscia lunga quanto
    // il busto, piedi a terra davanti alle ruote; guscio da corsa a lastre, con le ali alle spalle
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    // ci si tira coi talloni: i piedi puntano e vengono indietro insieme, poi tornano avanti per
    // aria; busto e schienale vanno avanti con la tirata e ricadono dopo
    let (av, alza) = passo(0.25 + f as f64 / 8.0, 0.5, 6.0, 2.6);
    let hip = [-5.2, 0.0, 12.4];
    let piedi = sym([6.0 + av, 4.4, 1.4 + alza]);
    let ginocchia = [0, 1].map(|i| {
        let s = i as f64 * 2.0 - 1.0;
        let hp = add(hip, [0.0, 2.42 * s, 0.0]);
        ik(hp, add(piedi[i], [0.0, 0.0, 1.37]), 9.8, 10.7, [0.5, 0.06 * s, 1.0])
    });
    let (mut P, mut W) = (vec![], vec![]);
    let su = [0.0, 0.0, 1.0];
    // base a stella ferma (una punta in avanti, tra i piedi): girano solo le ruotine
    for k in 0..5 {
        let a = k as f64 * TAU / 5.0;
        let e_ = [cos(a) * 9.0, sin(a) * 9.0, 3.2];
        W.push(trave([0.0, 0.0, 4.2], e_, [1.3, 1.6], [0.8, 1.1], KB).g(1));
        wh(&mut W, [e_[0], e_[1], 2.1], 2.1, 1.0, sp, Wo { n: 4.0, ..WN });
    }
    W.push(tubo([0.0, 0.0, 3.0], [0.0, 0.0, 6.2], 1.7, KB).g(1));
    W.push(tubo([0.0, 0.0, 6.0], [0.0, 0.0, 8.2], 0.9, CH));
    P.push(Fm::su([-1.0, 0.0, 7.4], su).fr(0.0, [3.0, 2.4, 0.0], 1.4, [4.6, 4.0, 0.0], 0.8, KB));
    let panel = |L: V3, _: &Hit| -> Option<Pal> {
        if abs(L[1]) < 3.2 {
            Some(KB)
        } else {
            (abs(L[1]) < 4.2).then_some(WT)
        }
    };
    // seduta: cuscino a cuneo con i fianchi rialzati
    P.push(pr(&[[-9.0, 8.6], [4.0, 8.6], [5.8, 10.0], [4.6, 11.2], [-9.0, 11.0]], 5.6, Cp, top(6.6)).dec(panel).g(2));
    for sg in [-1.0, 1.0] {
        P.push(Fm::su([-2.2, 6.2 * sg, 9.6], su).fr(0.0, [6.6, 1.3, 0.0], 3.0, [5.2, 0.7, -0.6], 0.5, Cp).g(3));
    }
    // schienale inclinato in tre lastre: lombare che si apre, spalle larghe, testa
    P.push(pr(&[[-12.0, 9.6], [-9.0, 9.6], [-10.7, 22.0], [-13.7, 22.0]], 5.4, Cp, top(7.2)).dec(panel).g(2));
    P.push(pr(&[[-13.7, 22.0], [-10.7, 22.0], [-12.1, 32.0], [-15.0, 32.0]], 7.2, Cp, top(5.2)).dec(panel).g(2));
    P.push(
        pr(
            &[[-15.0, 32.0], [-12.1, 32.0], [-12.7, 36.4], [-13.5, 37.6], [-15.2, 37.6], [-15.7, 36.4]],
            5.2,
            Cp,
            top(3.8),
        )
        .g(2)
        .dec(|L, _| (abs(L[1]) < 2.2 && L[2] < 36.4).then_some(KB)),
    );
    // le ali: lame ai lati di lombare e spalle, che abbracciano il pilota
    for sg in [-1.0, 1.0] {
        let k = Fm::su([-10.4, 6.6 * sg, 12.4], [-1.6, 0.8 * sg, 11.0]);
        P.push(k.fr(0.0, [1.4, 0.9, 0.6], 9.6, [2.2, 1.1, 0.8], 0.5, Cp).g(3));
        let k = Fm::su([-12.0, 7.4 * sg, 22.0], [-1.4, -sg, 9.0]);
        P.push(k.fr(0.0, [2.2, 1.2, 0.8], 8.4, [1.2, 0.8, 0.0], 0.5, Cp).g(3));
    }
    // cuscini: lombare e poggiatesta dietro il casco
    P.push(Fm::su([-9.6, 0.0, 14.6], [-0.15, 0.0, 1.0]).fr(-1.9, [0.9, 3.4, 0.0], 1.9, [0.9, 3.0, 0.0], 0.6, KB));
    P.push(Fm::su([-11.2, 0.0, 27.4], [-0.15, 0.0, 1.0]).fr(-1.9, [1.0, 3.4, 0.0], 1.9, [0.8, 2.8, 0.0], 0.6, KB));
    // braccioli
    for sg in [-1.0, 1.0] {
        P.push(trave([-2.6, 7.6 * sg, 9.0], [-3.0, 8.2 * sg, 15.8], [1.4, 0.8], [1.0, 0.7], KB).g(4));
        P.push(Fm::su([-1.6, 8.2 * sg, 15.4], su).fr(0.0, [3.8, 1.1, 0.0], 1.5, [4.6, 1.6, 0.2], 0.6, KB).g(4));
    }
    rider(
        &mut P,
        Rider {
            hip,
            lean: -0.15 + 0.1 * onda(f, 0.0),
            c: C,
            hands: Some(sym([3.2, 2.2, 16.8 + 0.8 * onda(f, 0.1)])),
            knees: Some(ginocchia),
            feet: piedi,
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    P.push(
        b([3.4, 0.0, 16.9 + 0.8 * onda(f, 0.1)], [1.4, 3.6, 0.9], KB)
            .dec(|L, _| (L[2] > 0.5 && abs(abs(L[1]) - 2.4) < 0.9).then_some(p3(0x7fe0a0, 0xe53935, 0x2b8fd6))),
    );
    capo(&mut P, [segue(f, 0.8, 0.15), 0.0, 0.0]);
    // la seduta dondola sul perno
    Moto::new(0.045 * onda(f, 0.08), 0.0, [0.0, 0.0, 8.0], 0.0)
        .porta(P.iter_mut().filter(|p| !p.g.is_some_and(|g| (70..76).contains(&g))));
    P.extend(W);
    P
}

fn vasca(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let mut P = vec![];
    let q = f as f64 / 8.0;
    // la vasca trotta sui piedoni in diagonale: due sobbalzi per ciclo; l'acqua sciaborda da un capo
    // all'altro in ritardo, e con lei schiuma e papera
    let s2 = |rit: f64| 0.6 * (cos(2.0 * TAU * rit) - cos(2.0 * TAU * (q - rit)));
    let corpo = Moto::new(-0.03 * onda(f, 0.0), 0.0, [0.0, 0.0, 6.0], s2(0.0));
    let sciabordio = |x: f64| -1.3 * x / 15.0 * onda(f, 0.2);
    let mut W = vec![];
    const ORO: Pal = p3(0xffe27a, 0xf2b52e, 0xa8741a);
    const ACQUA: Pal = p3(0xc4ecff, 0x7fc8f0, 0x3a8cc0);
    rider(
        &mut P,
        Rider {
            hip: [-7.0, 0.0, 13.0 + s2(0.12) - s2(0.0)],
            lean: 0.1,
            c: C,
            hands: Some(sym([8.0, 9.4, 18.2])),
            knees: Some(sym([5.0, 4.0, 20.0 + 0.5 * onda(f, 0.15)])),
            feet: sym([12.6, 4.2, 16.8]),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    // assetto da hot rod: dietro alta, muso basso
    let k = Fm { o: [0.0, 0.0, 10.4], ax: rot_y(0.1), k: 1.0 };
    P.push(k.fr(-6.6, [15.0, 5.6, 0.0], -1.4, [21.0, 9.6, 0.0], 7.4, Cp).g(1));
    P.push(
        dl(k.fr(-1.4, [21.0, 9.6, 0.0], 5.2, [23.6, 11.2, 0.0], 7.4, Cp), k, move |_, n| (n[2] > 0.9).then_some(ACQUA))
            .g(1),
    );
    // il bordo grosso e bianco
    P.push(k.fr(5.0, [25.0, 12.2, 0.0], 7.2, [24.4, 11.7, 0.0], 8.2, WT).g(2).cut(move |L, _| {
        let l = k.l(L);
        let (x, y) = (abs(l[0]), abs(l[1]));
        x < 22.0 && y < 9.4 && x + y < 25.0
    }));
    // piedoni a cuneo
    for sx in [-1.0, 1.0] {
        for sg in [-1.0, 1.0] {
            let h = if sx < 0.0 { 8.6 } else { 5.2 };
            let meta = if sx * sg > 0.0 { 0.0 } else { 0.5 };
            let passo_x = -0.8 * cos((q + meta) * TAU);
            let o = Fm::su([15.5 * sx + passo_x, 7.4 * sg, 2.2 * salto(f, meta)], [0.0, 0.0, 1.0]);
            W.push(o.fr(0.0, [3.2, 2.4, 1.0], 2.4, [2.6, 2.0, 0.6], 0.8, ORO).g(3));
            W.push(o.fr(2.4, [1.7, 1.5, 0.0], h, [2.6, 2.2, -0.6 * sx], 0.6, ORO).g(3));
        }
    }
    // rubinetto
    P.push(Fm::su([-24.4, 0.0, 19.0], [0.0, 0.0, 1.0]).fr(0.0, [1.4, 1.6, 0.0], 7.6, [1.0, 0.8, 0.0], 0.5, CH).g(4));
    P.push(trave([-25.6, 0.0, 26.0], [-19.4, 0.0, 25.0], [1.3, 1.4], [1.1, 1.3], CH).g(4));
    // la schiuma: grande dietro, media davanti attorno ai piedi, piccola che trabocca dal bordo
    for (i, (x, y, z, r)) in [
        (-17.0, 0.0, 21.4, 5.4),
        (-14.5, -7.0, 20.2, 4.4),
        (-14.5, 7.0, 20.2, 4.4),
        (15.0, 0.0, 16.6, 4.4),
        (9.6, -5.0, 17.0, 3.0),
        (14.4, -4.4, 17.0, 3.2),
        (13.6, 5.0, 17.0, 3.2),
        (-7.0, -10.8, 18.6, 3.0),
        (-10.4, -11.0, 15.6, 2.3),
        (0.0, 10.8, 17.8, 2.8),
    ]
    .into_iter()
    .enumerate()
    {
        sbuffo(&mut P, [x, y, z + sciabordio(x)], r, i);
    }
    // la papera, a facce anche lei
    let d = Fm::su([14.6, 0.6, 20.6], [0.0, 0.0, 1.0]);
    let n = P.len();
    P.push(d.fr(0.0, [2.6, 1.9, 0.0], 2.2, [2.2, 1.5, -0.5], 0.7, YL).g(5));
    P.push(d.fr(1.8, [1.5, 1.4, 1.0], 4.4, [1.2, 1.1, 0.9], 0.5, YL).g(5));
    P.push(d.fr(2.6, [0.9, 0.8, 2.8], 3.4, [0.7, 0.7, 2.6], 0.2, OR).g(5));
    Moto::new(0.16 * onda(f, 0.3), 0.0, [14.6, 0.6, 20.6], sciabordio(17.0)).porta(&mut P[n..]);
    capo(&mut P, [0.0, 0.0, s2(0.2) - s2(0.12)]);
    corpo.porta(&mut P);
    P.extend(W);
    // due bolle che scappano indietro
    for i in 0..2 {
        let t = modp(q + 0.25 + i as f64 * 0.5, 1.0);
        P.push(e(
            [-21.0 - t * 7.0, -3.0 + i as f64 * 6.0, 24.0 + t * 6.0],
            [1.6 * (1.0 - t * 0.5); 3],
            p3(0xffffff, 0xc4e6fa, 0x86b8dc),
        ));
    }
    P
}

fn razzo(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let mut P = vec![];
    let q = f as f64 / 8.0;
    let z = 11.4;
    // la fiamma: un'onda di spinta che parte dalla campana e corre verso la punta, più lo sfarfallio
    let spinta = |rit: f64| sin((q * 2.0 - rit) * TAU);
    let fl = (f & 1) as f64 * 2.0 + spinta(0.25) + 1.0;
    // il pilota a cavalcioni, sdraiato sul muso come su una moto
    rider(
        &mut P,
        Rider {
            hip: [-8.0, 0.0, z + 7.0 + segue(f, 0.8, 0.14)],
            lean: 0.72 + 0.05 * onda(f, 0.2),
            c: C,
            hands: Some(sym([6.6, 4.6, z + 9.0])),
            knees: Some(sym([-0.6, 7.6, z + 3.2])),
            feet: sym([-8.4, 7.8, z - 3.0]),
            ab: Abiti::da(v, f),
            ..Default::default()
        },
    );
    // siluro panciuto a otto facce: coda, corpo con la fascia, muso a cuneo
    P.push(scafo(-19.0, &otto(5.0, z), -9.0, &otto(6.8, z), WT).g(1));
    P.push(scafo(-9.0, &otto(6.8, z), 9.0, &otto(7.6, z), WT).g(1).dec(move |L, _| (L[0] > 5.4).then_some(Cp)));
    P.push(scafo(9.0, &otto(7.6, z), 18.0, &otto(5.6, z), Cp).g(1));
    P.push(scafo(18.0, &otto(5.6, z), 25.0, &otto(1.6, z), Cp).g(1));
    // sella e manubrio
    P.push(
        scafo(
            -14.0,
            &[[-3.0, z + 5.0], [3.0, z + 5.0], [2.4, z + 9.6], [-2.4, z + 9.6]],
            -11.0,
            &[[-3.4, z + 5.0], [3.4, z + 5.0], [2.6, z + 7.4], [-2.6, z + 7.4]],
            KB,
        )
        .g(2),
    );
    P.push(trave([7.4, -5.6, z + 9.2], [7.4, 5.6, z + 9.2], [0.8, 0.8], [0.8, 0.8], KB).g(2));
    P.push(trave([9.0, 0.0, z + 5.6], [7.4, 0.0, z + 9.4], [1.4, 1.4], [0.9, 0.9], KB).g(2));
    // quattro pinne enormi a X, con la punta bianca
    for sg in [-1.0, 1.0] {
        for (u, l) in [([0.0, 0.86 * sg, 0.5], 16.0), ([0.0, 0.72 * sg, -0.7], 13.6)] {
            let k = ala([-15.0, 0.0, z], u);
            P.push(dl(k.fr(3.0, [6.4, 1.3, 1.0], l, [3.2, 0.6, -5.6], 0.4, Cp), k, move |L, _| {
                (L[2] > l - 2.6).then_some(WT)
            }));
        }
    }
    // campana e fiamma: chiara alla base, scura e aguzza in punta, un tizzone che si stacca
    P.push(scafo(-23.0, &otto(5.4, z), -19.0, &otto(3.6, z), RD));
    const F1: Pal = p3(EM | 0xffffff, EM | 0xfff3a8, EM | 0xffd95a);
    const F2: Pal = p3(EM | 0xffd65a, EM | 0xffab2e, EM | 0xf58220);
    const F3: Pal = p3(EM | 0xff8a3a, EM | 0xf4511e, EM | 0xc8371a);
    let (a, b1, c1) = (-23.0, -27.0 - fl * 0.3, -31.0 - fl * 0.6);
    let (rb, rc) = (4.2 + 0.7 * spinta(0.0), 2.7 + 0.8 * spinta(0.25));
    P.push(scafo(b1, &otto(rb, z), a, &otto(3.8, z), F1).g(6));
    P.push(scafo(c1, &otto(rc, z), b1, &otto(rb, z), F2).g(6));
    P.push(scafo(c1 - 4.0 - fl, &otto(0.3, z), c1, &otto(rc, z), F3).g(6));
    let t = modp(q * 2.0, 1.0);
    P.push(scafo(-37.0 - t * 5.0, &otto(0.2, z + 1.0), -35.0 - t * 4.0, &otto(1.6 * (1.0 - t), z + 1.0), F2).g(6));
    // galleggia: il muso sale per primo, la coda lo segue, il pilota per ultimo
    capo(&mut P, [0.0, 0.0, segue(f, 0.6, 0.18)]);
    Moto::assi(-16.0, 16.0, 1.2 * onda(f, 0.12), 1.3 * onda(f, 0.0)).porta(&mut P);
    P
}

fn aereo(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let Cp = pal(C);
    let sp = giro(f, 4.0, 3.0);
    let mut P = vec![];
    // elica a due pale: tre ottavi di mezzo giro a fotogramma, come le razze
    let pa = giro(f, 2.0, 3.0);
    // fusoliera a sei lati: sopra la cintura si stringe (chiara), sotto anche (piena)
    let sei = |hy: f64, zt: f64, zm: f64, zb: f64| {
        [[-hy * 0.55, zt], [hy * 0.55, zt], [hy, zm], [hy * 0.62, zb], [-hy * 0.62, zb], [-hy, zm]]
    };
    let riga = |L: V3, _: &Hit| (abs(L[2] - 12.6) < 0.9).then_some(WT);
    P.push(scafo(-25.0, &sei(1.4, 14.6, 12.8, 11.4), -5.0, &sei(5.2, 16.6, 12.4, 7.2), Cp).g(1).dec(riga));
    P.push(scafo(-5.0, &sei(5.2, 16.6, 12.4, 7.2), 13.0, &sei(6.0, 17.2, 12.2, 6.0), Cp).g(1).dec(riga));
    // il motore: cofano enorme, bocca scura, ogiva
    P.push(scafo(12.0, &otto(7.0, 12.0), 19.6, &otto(7.3, 12.0), Cp).g(2));
    P.push(
        scafo(19.6, &otto(7.3, 12.0), 22.6, &otto(5.8, 12.0), WT)
            .g(2)
            .dec(|L, h| (h.n[0] > 0.9 && hypot(L[1], L[2] - 12.0) < 4.6).then_some(KB)),
    );
    P.push(scafo(22.6, &otto(2.6, 12.0), 27.6, &otto(0.8, 12.0), Cp));
    // elica: due pale larghe con la punta gialla
    for s in [0.0, PI] {
        let k = ala([25.2, 0.0, 12.0], [0.0, sin(pa + s), cos(pa + s)]);
        P.push(
            dl(k.fr(1.0, [0.5, 1.0, 0.0], 10.8, [0.4, 1.7, 0.0], 0.3, KB), k, |L, _| (L[2] > 8.4).then_some(YL)).g(3),
        );
    }
    // ali spesse che si stringono, piani di coda, deriva
    for sg in [-1.0, 1.0] {
        let k = ala([4.0, 0.0, 8.8], [0.0, sg, 0.07]);
        P.push(dl(k.fr(3.0, [7.4, 1.7, 0.0], 25.0, [4.4, 0.7, -1.6], 0.6, Cp), k, |L, _| (L[2] > 19.0).then_some(WT)));
        let k = ala([-20.6, 0.0, 13.0], [0.0, sg, 0.0]);
        P.push(k.fr(0.5, [4.2, 1.0, 0.0], 10.0, [2.6, 0.5, -1.4], 0.4, Cp).g(4));
    }
    let k = ala([-20.6, 0.0, 13.4], [0.0, 0.0, 1.0]);
    P.push(dl(k.fr(0.0, [5.0, 1.6, 0.6], 12.2, [2.6, 0.4, -2.6], 0.3, Cp), k, |L, _| (L[2] > 9.0).then_some(WT)).g(4));
    // il posto di guida: bordo scuro, pilota con le spalle fuori, parabrezza
    P.push(Fm::su([-1.4, 0.0, 15.6], [0.0, 0.0, 1.0]).fr(0.0, [5.0, 3.4, 0.0], 1.8, [4.6, 3.0, 0.0], 1.4, KB).g(5));
    pilota::dal_posto(&mut P, [-1.0, 0.0, 20.8], 3.3, sym([3.6, 2.0, 17.6]), pal(C), Abiti::da(v, f), C);
    P.push(pr(&[[3.4, 16.4], [7.6, 16.4], [4.6, 19.6], [3.6, 19.6]], 3.6, p3(0xe8f6ff, 0xa8d4f2, 0x5a8ab0), top(2.2)));
    // carrello: ruote dentro scarpe a cuneo, con la suola chiara come quelle del pilota
    for sg in [-1.0, 1.0] {
        let k = Fm::su([9.6, 7.6 * sg, 0.0], [0.0, 0.0, 1.0]);
        P.push(trave([9.0, 3.4 * sg, 8.6], [9.4, 6.6 * sg, 6.0], [1.6, 0.8], [1.2, 0.6], KB));
        P.push(dl(k.fr(2.8, [5.0, 2.3, -0.6], 7.4, [2.6, 1.2, 0.0], 0.9, Cp), k, |L, _| (L[2] < 4.0).then_some(WT)));
        wh(&mut P, [9.6, 7.6 * sg, 3.2], 3.2, 1.5, sp, Wo { n: 4.0, ..WN });
    }
    P.push(trave([-20.4, 0.0, 11.4], [-22.6, 0.0, 8.2], [1.0, 0.7], [0.7, 0.6], KB));
    // sta per staccarsi da terra: si solleva, il muso sale per primo, le ali si inclinano da una
    // parte (dall'altra la deriva andrebbe a scacchiera); chi guida resta indietro
    capo(&mut P, [0.0, 0.4 * onda(f, 0.2), segue(f, 0.6, 0.15)]);
    let su = 1.1 * (1.0 - cos(f as f64 / 8.0 * TAU));
    Moto::new(-0.03 * onda(f, 0.0), -0.04 * su, [0.0, 0.0, 9.0], su).porta(&mut P);
    P
}

fn ufo(C: u32, f: u32, v: u64) -> Vec<Prim> {
    let mut P = vec![];
    let q = f as f64 / 8.0;
    let bob = sin(q * TAU) * 1.2;
    // il disco vola alto: sotto, nel raggio traente, c'è il pilota in caduta libera
    let z = 36.0 + bob;
    let k = Fm { o: [0.0, 0.0, z], ax: AX, k: 1.0 };
    let Cp = pal(C);
    // ottagono regolare di raggio interno r
    let ott = |k: Fm, z0: f64, r0: f64, z1: f64, r1: f64, p: Pal| {
        k.fr(z0, [r0, r0, 0.0], z1, [r1, r1, 0.0], max(r0, r1) * 0.5858, p)
    };
    const LUCE: Pal = p3(EM | 0xd8ffe8, EM | 0x8cf5b8, EM | 0x48c888);
    const ACC: Pal = p3(0xeef1f4, 0xaab1bd, 0x5f6672);
    // due piatti e la fascia con le lampade a coppie, che girano di un quarto di disegno ogni due
    // fotogrammi (alternate una sì e una no lampeggerebbero sul posto)
    P.push(ott(k, -4.4, 7.6, -1.2, 16.2, ACC).g(1));
    P.push(
        dl(ott(k, -1.2, 16.2, 1.2, 16.2, p3(0x4a5160, 0x363c48, 0x22262f)), k, move |L, n| {
            if abs(n[2]) > 0.5 {
                return None;
            }
            let i = (atan2(n[1], n[0]) / (TAU / 8.0)).round() as i32;
            let t = L[1] * n[0] - L[0] * n[1];
            (abs(t) < 4.6).then_some(if (i - (f / 2) as i32).rem_euclid(4) < 2 {
                Pal::one(EM | 0xffe066)
            } else {
                Pal::one(EM | 0x5fe08c)
            })
        })
        .g(1),
    );
    P.push(ott(k, 1.2, 16.2, 5.2, 9.6, Cp).g(1));
    // l'emettitore sotto il disco
    P.push(ott(k, -5.6, 5.0, -4.4, 6.0, LUCE));
    // la cupola di vetro a facce con l'alieno ai comandi
    P.push(ott(k, 5.0, 9.4, 6.2, 9.0, ACC));
    P.push(ott(k, 6.2, 8.4, 11.4, 8.0, GV).g(2));
    P.push(ott(k, 11.4, 8.0, 16.2, 4.6, GV).g(2));
    const AL: Pal = p3(0xc8f7b0, 0x7fd65a, 0x3f8a2a);
    let su = [0.0, 0.0, 1.0];
    // sedile, busto verde (l'alieno non porta vestiti), testa a cuneo rovesciato
    P.push(Fm::su([-4.4, 0.0, z + 5.0], su).fr(0.0, [1.2, 3.6, 0.0], 6.0, [1.0, 4.4, -0.4], 0.8, KB));
    P.push(Fm::su([-1.4, 0.0, z + 4.6], su).fr(0.0, [1.9, 2.2, 0.0], 4.6, [1.3, 2.1, 0.2], 0.7, AL).g(3));
    let hd = [0.2, 0.0, z + 12.0];
    let cloche = 1.2 * onda(f, 0.0);
    let h = Fm::su(hd, su);
    let occhi = |L: V3, n: V3| {
        let y = abs(L[1]);
        (n[0] > 0.4 && L[2] > -0.8 && L[2] < 1.7 && y > 1.1 && y < 3.0).then_some(Pal::one(0x0c120e))
    };
    P.push(h.fr(-3.4, [1.4, 1.2, 0.6], -0.9, [3.0, 3.9, 0.0], 0.8, AL).g(4));
    P.push(dl(h.fr(-0.9, [3.0, 3.9, 0.0], 2.0, [3.2, 4.5, 0.0], 0.8, AL), h, occhi).g(4));
    P.push(h.fr(2.0, [3.2, 4.5, 0.0], 4.0, [1.9, 2.8, -0.3], 0.8, AL).g(4));
    for sg in [-1.0, 1.0] {
        // le antenne frustano in ritardo sul disco
        let tip = add(hd, [-0.8 + 1.1 * onda(f, 0.3), 2.4 * sg + 0.9 * onda(f, 0.2), 5.2]);
        P.push(trave(add(hd, [-0.4, 1.4 * sg, 2.8]), tip, [0.45, 0.45], [0.35, 0.35], AL).g(4));
        P.push(b(tip, [0.8, 0.8, 0.8], Pal::one(EM | 0xffe066)));
        // braccia fino alla cloche
        let s0 = [-0.8, 2.2 * sg, z + 8.2];
        let mano = [4.0, 0.9 * sg + cloche, z + 7.0];
        P.push(trave(s0, mano, [0.7, 0.7], [0.7, 0.7], AL).g(5));
    }
    // cloche e cruscotto
    P.push(trave([4.6, 0.0, z + 4.0], [4.2, cloche, z + 7.2], [0.7, 0.7], [0.5, 0.5], KB));
    P.push(
        b([6.4, 0.0, z + 6.0], [1.0, 3.4, 1.0], KB)
            .dec(|L, h| (h.n[2] > 0.5 && abs(L[1]) < 2.4).then_some(Pal::one(EM | 0x4ad0f0))),
    );
    // la testa resta indietro, poi tutto il disco si inclina, alieno compreso
    Moto::via([0.0, -0.7 * onda(f, 0.15), 0.0]).porta(P.iter_mut().filter(|p| p.g == Some(4)));
    Moto::new(0.0, 0.075 * onda(f, 0.0), [0.0, 0.0, z], 0.0).porta(&mut P);
    // il raggio traente: una parete di luce a otto facce dietro al pilota, a fasce che scendono; la
    // metà davanti non c'è (si vede solo chi guarda da dentro), così lui resta pulito
    let (zt, rt, rg) = (z - 6.0, 5.4, 11.4);
    for i in 0..8 {
        let a = i as f64 * TAU / 8.0;
        let (fuori, y) = ([cos(a), sin(a), 0.0], [-sin(a), cos(a), 0.0]);
        let giu = mul(fuori, rg);
        let w = nrm(sub(add(mul(fuori, rt), [0.0, 0.0, zt]), giu));
        let k = Fm { o: giu, ax: [cross(y, w), y, w], k: 1.0 };
        P.push(
            k.fr(0.0, [0.2, rg * 0.42, 0.0], len([rg - rt, 0.0, zt]), [0.2, rt * 0.42, 0.0], 0.05, LUCE)
                .g(6)
                .dec(move |L, _| Some(Pal::one(EM | if modp(L[2] + 8.0 * q, 8.0) < 1.4 { 0xe6fff0 } else { 0x8cf5b8 })))
                .cut(move |L, h| dot(h.n, fuori) > -0.5 || modp(L[2] + 8.0 * q, 8.0) > 3.0),
        );
    }
    let t0 = Fm::su([0.0; 3], su);
    P.push(
        dl(ott(t0, 0.0, 11.8, 0.3, 11.8, LUCE), t0, |L, _| {
            let (x, y) = (abs(L[0]), abs(L[1]));
            Some(Pal::one(EM | if max(max(x, y), (x + y) * 0.707) < 8.2 { 0xe6fff0 } else { 0x8cf5b8 }))
        })
        .g(6),
    );
    // il pilota, preso nel raggio, cade senza mai arrivare a terra
    // galleggia su e giù nel raggio, sfasato rispetto al disco, senza mai fermarsi
    let gal = cos(q * TAU) * 4.5;
    // si agita due volte per ogni galleggio e si inclina piano, sempre a pancia in giù
    let c = [0.0, 0.0, 16.0 + gal];
    let n = P.len();
    pilota::in_caduta(&mut P, c, q * 2.0, C, Abiti::da(v, f));
    Moto::new(-0.14 * onda(f, 0.1), 0.08 * onda(f, 0.3), c, 0.0).porta(&mut P[n..]);
    P
}
