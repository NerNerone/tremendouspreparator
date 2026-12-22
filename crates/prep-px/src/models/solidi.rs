//! I solidi a facce piane con cui sono fatti il pilota e i mezzi: tronchi di piramide smussati,
//! gemme e cilindri veri, posati in un riferimento locale. Ogni faccia prende un tono solo.

use super::*;

/// Un riferimento: origine, assi (avanti, sinistra, su) e unità di misura.
#[derive(Clone, Copy)]
pub(crate) struct Fm {
    pub o: V3,
    pub ax: M3,
    pub k: f64,
}

impl Fm {
    /// Con l'alto lungo `u` e la sinistra il più possibile di lato.
    pub fn su(o: V3, u: V3) -> Fm {
        let z = nrm(u);
        let y0 = if abs(z[1]) > 0.95 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let y = nrm(sub(y0, mul(z, dot(y0, z))));
        Fm { o, ax: [cross(y, z), y, z], k: 1.0 }
    }
    /// Con l'avanti lungo `u` (le scarpe).
    pub fn avanti(o: V3, u: V3) -> Fm {
        let x = nrm(u);
        let y0 = if abs(x[1]) > 0.95 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let y = nrm(sub(y0, mul(x, dot(y0, x))));
        Fm { o, ax: [x, y, cross(x, y)], k: 1.0 }
    }
    /// Le stesse cose misurate in unità lunghe `k`.
    pub fn per(self, k: f64) -> Fm {
        Fm { k, ..self }
    }
    /// Il riferimento spostato in (x, y, z) locali.
    pub fn a(self, x: f64, y: f64, z: f64) -> Fm {
        Fm { o: self.p(x, y, z), ..self }
    }
    /// Il riferimento girato (vedi [`rot_x`], [`rot_y`], [`rot_z`]).
    pub fn gira(self, r: M3) -> Fm {
        Fm { ax: mat(r, self.ax), ..self }
    }
    /// Il punto locale (x, y, z) nel mondo.
    pub fn p(&self, x: f64, y: f64, z: f64) -> V3 {
        add(self.o, mul(self.v([x, y, z]), self.k))
    }
    /// Come [`Fm::p`], col punto intero.
    pub fn w(&self, q: V3) -> V3 {
        self.p(q[0], q[1], q[2])
    }
    fn v(&self, v: V3) -> V3 {
        add(add(mul(self.ax[0], v[0]), mul(self.ax[1], v[1])), mul(self.ax[2], v[2]))
    }
    /// Il punto del mondo in coordinate locali.
    pub fn l(&self, w: V3) -> V3 {
        mul(self.n(sub(w, self.o)), 1.0 / self.k)
    }
    /// La direzione del mondo vista da qui.
    pub fn n(&self, w: V3) -> V3 {
        self.ax.map(|e| dot(w, e))
    }
    /// Tronco di piramide smussato tra le quote `z0` e `z1`: di ogni base le mezze misure (x, y) e
    /// lo scarto in avanti; `sm` è lo smusso degli spigoli.
    pub fn fr(&self, z0: f64, a: [f64; 3], z1: f64, b: [f64; 3], sm: f64, p: Pal) -> Prim {
        const S: [[f64; 4]; 8] = [
            [1.0, -1.0, 0.0, 1.0],
            [1.0, 1.0, 0.0, -1.0],
            [1.0, 1.0, -1.0, 0.0],
            [-1.0, 1.0, 1.0, 0.0],
            [-1.0, 1.0, 0.0, -1.0],
            [-1.0, -1.0, 0.0, 1.0],
            [-1.0, -1.0, 1.0, 0.0],
            [1.0, -1.0, -1.0, 0.0],
        ];
        let base = |q: [f64; 3], z: f64| {
            let k = sm.min(q[0] * 0.95).min(q[1] * 0.95);
            S.map(|s| [q[2] + s[0] * q[0] + s[2] * k, s[1] * q[1] + s[3] * k, z])
        };
        let (A, B) = (base(a, z0), base(b, z1));
        let m = [(a[2] + b[2]) / 2.0, 0.0, (z0 + z1) / 2.0];
        let mut planes = Vec::with_capacity(10);
        let mut faccia = |n: V3, q: V3| {
            let n = nrm(n);
            let n = self.v(if dot(n, sub(q, m)) < 0.0 { mul(n, -1.0) } else { n });
            planes.push((n, dot(n, self.p(q[0], q[1], q[2]))));
        };
        faccia([0.0, 0.0, -1.0], A[0]);
        faccia([0.0, 0.0, 1.0], B[0]);
        for i in 0..8 {
            let j = (i + 1) % 8;
            let (e1, e2) = (sub(A[j], A[i]), sub(B[j], B[i]));
            let lato = if len(e1) > len(e2) { e1 } else { e2 };
            if len(lato) > 1e-6 {
                let su = sub(add(B[i], B[j]), add(A[i], A[j]));
                faccia(cross(lato, su), A[i]);
            }
        }
        solido(self.p(m[0], m[1], m[2]), planes, A.iter().chain(&B).map(|q| self.p(q[0], q[1], q[2])), p)
    }
    /// Una palla sfaccettata di semiassi `r` centrata qui.
    pub fn gemma(&self, r: V3, p: Pal) -> Prim {
        let mut planes = Vec::with_capacity(26);
        for i in 0..27 {
            let n = [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1].map(f64::from);
            if n == [0.0; 3] {
                continue;
            }
            // il piano che tocca l'ellissoide in quella direzione
            let n = nrm(n);
            let q = [n[0] * r[0], n[1] * r[1], n[2] * r[2]];
            let w = self.v(nrm([n[0] / r[0], n[1] / r[1], n[2] / r[2]]));
            planes.push((w, dot(w, self.p(q[0], q[1], q[2]))));
        }
        // gli spigoli escono di poco dall'ellissoide
        let punte = [0, 1, 2].map(|i| add(self.o, mul(self.ax[i], r[i] * 1.13 * self.k)));
        solido(self.o, planes, punte.into_iter(), p)
    }
}

/// Il solido convesso teso tra i punti dati.
pub(crate) fn guscio(v: &[V3], p: Pal) -> Prim {
    let m = mul(v.iter().fold([0.0; 3], |a, q| add(a, *q)), 1.0 / v.len() as f64);
    let mut planes: Vec<(V3, f64)> = vec![];
    for i in 0..v.len() {
        for j in i + 1..v.len() {
            for k in j + 1..v.len() {
                let n = cross(sub(v[j], v[i]), sub(v[k], v[i]));
                if len(n) < 1e-6 {
                    continue;
                }
                let n = nrm(n);
                let n = if dot(n, sub(v[i], m)) < 0.0 { mul(n, -1.0) } else { n };
                let d = dot(n, v[i]);
                if v.iter().all(|q| dot(n, *q) < d + 1e-6)
                    && !planes.iter().any(|(o, e)| dot(*o, n) > 0.99999 && abs(e - d) < 1e-3)
                {
                    planes.push((n, d));
                }
            }
        }
    }
    solido(m, planes, v.iter().copied(), p)
}
/// Il solido chiuso dai piani, col centro e l'ingombro (nel mondo) dei suoi vertici: la prima
/// persona guarda da lì dov'è la punta del mezzo.
fn solido(c: V3, planes: Vec<(V3, f64)>, vertici: impl Iterator<Item = V3>, p: Pal) -> Prim {
    let (mut r, mut rad) = ([0.0f64; 3], 0.0f64);
    for q in vertici {
        let d = sub(q, c);
        rad = rad.max(len(d));
        for k in 0..3 {
            r[k] = r[k].max(d[k].abs());
        }
    }
    Prim { shape: Shape::H { planes, rad }, r, ..e(c, [1.0; 3], p) }
}

/// Tronco di piramide quadrato da `a` (mezza misura `ra`) a `z` (`rz`): arti, ciocche, manici.
pub(crate) fn asta(a: V3, z: V3, ra: f64, rz: f64, p: Pal) -> Prim {
    let v = sub(z, a);
    Fm::su(a, v).fr(0.0, [ra, ra, 0.0], len(v).max(0.01), [rz, rz, 0.0], ra.max(rz) * 0.4, p)
}

/// Trave a sezione smussata da `a` a `z`, mezze misure `s` in partenza e `t` in arrivo; girata di
/// poco sul suo asse, perché un fianco a piombo finirebbe a mezza luce, tutto a quadretti.
pub(crate) fn trave(a: V3, z: V3, s: [f64; 2], t: [f64; 2], p: Pal) -> Prim {
    let v = sub(z, a);
    let f = Fm::su(a, v).gira(rot_z(0.2));
    f.fr(0.0, [s[0], s[1], 0.0], len(v), [t[0], t[1], 0.0], s[0].min(s[1]) * 0.45, p)
}

/// Scafo: solido convesso fra due sezioni (y, z) con gli stessi vertici, alle quote `x0` e `x1`.
pub(crate) fn scafo(x0: f64, a: &[[f64; 2]], x1: f64, z: &[[f64; 2]], p: Pal) -> Prim {
    let punti = |s: &[[f64; 2]], x: f64| s.iter().map(|v| [x, v[0], v[1]]).collect::<Vec<V3>>();
    let (A, B) = (punti(a, x0), punti(z, x1));
    let n = A.len();
    let m = mul(A.iter().chain(&B).fold([0.0; 3], |s, v| add(s, *v)), 0.5 / n as f64);
    let mut planes = Vec::with_capacity(n + 2);
    let mut faccia = |v: V3, lati: &[V3]| {
        let v = nrm(v);
        let v = if dot(v, sub(lati[0], m)) < 0.0 { mul(v, -1.0) } else { v };
        // il vertice più in fuori: con lati non paralleli la faccia non taglia gli angoli
        planes.push((v, lati.iter().map(|q| dot(v, *q)).fold(f64::MIN, f64::max)));
    };
    faccia([1.0, 0.0, 0.0], &A[..1]);
    faccia([1.0, 0.0, 0.0], &B[..1]);
    for i in 0..n {
        let j = (i + 1) % n;
        let (e1, e2) = (sub(A[j], A[i]), sub(B[j], B[i]));
        let lato = if len(e1) > len(e2) { e1 } else { e2 };
        if len(lato) > 1e-6 {
            faccia(cross(lato, sub(add(B[i], B[j]), add(A[i], A[j]))), &[A[i], A[j], B[i], B[j]]);
        }
    }
    solido(m, planes, A.iter().chain(&B).copied(), p)
}

/// Riferimento per ali e pinne: x resta in avanti, z va verso la punta `u` (di traverso a x).
pub(crate) fn ala(o: V3, u: V3) -> Fm {
    let z = nrm([0.0, u[1], u[2]]);
    Fm { o, ax: [[1.0, 0.0, 0.0], cross(z, [1.0, 0.0, 0.0]), z], k: 1.0 }
}

/// Cilindro vero da `a` a `z`.
pub(crate) fn tubo(a: V3, z: V3, r: f64, p: Pal) -> Prim {
    let v = sub(z, a);
    let y = nrm(v);
    let x = nrm(cross(y, if abs(y[2]) < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] }));
    cy(mul(add(a, z), 0.5), r, len(v) / 2.0, p).ax([x, y, cross(x, y)])
}

/// Disegno sulla superficie di un solido, in coordinate di `f`: punto e normale.
pub(crate) fn dl(p: Prim, f: Fm, g: impl Fn(V3, V3) -> Option<Pal> + 'static) -> Prim {
    p.dec(move |L, h| g(f.l(L), f.n(h.n)))
}

/// Taglia la forma: resta quello che sta sotto il piano `n · x = d`.
pub(crate) fn sotto(p: &mut Prim, n: V3, d: f64) {
    if let Shape::H { planes, .. } = &mut p.shape {
        planes.push((n, d));
        return;
    }
    let (c, ax, prima) = (p.c, p.ax, p.cut.take());
    p.cut = Some(std::rc::Rc::new(move |L, h| {
        let w = add(c, add(add(mul(ax[0], L[0]), mul(ax[1], L[1])), mul(ax[2], L[2])));
        dot(w, n) > d || prima.as_ref().is_some_and(|f| f(L, h))
    }));
}
