//! Il tratto percorso al contrario: i lati si scambiano, i cartelli dei paesi si incontrano
//! dall'altra parte, le rotonde si girano sempre in senso antiorario.

use super::dati::{Segnale, Tratto, Via};
use std::f64::consts::TAU;

/// Una spezzata crescente: a che metro nuovo sta il metro `m`. Fuori dalle punte si va avanti pari.
fn porta(v: &[[f64; 2]], m: f64) -> f64 {
    let i = v.partition_point(|p| p[0] <= m);
    match (i.checked_sub(1).map(|i| v[i]), v.get(i)) {
        (Some(a), Some(b)) => a[1] + (b[1] - a[1]) * (m - a[0]) / (b[0] - a[0]).max(1e-9),
        (Some(a), None) => m - a[0] + a[1],
        (None, Some(b)) => m - b[0] + b[1],
        _ => m,
    }
}

impl Tratto {
    /// La stessa strada nel verso contrario, dallo stesso file: i lati si scambiano, i limiti
    /// cambiano dall'altra parte. Quello che vale solo per chi va (stop, precedenze, cartelli di
    /// direzione, autovelox) non c'è: per il ritorno il file non lo dice.
    pub fn ritorno(&self) -> Tratto {
        let m = self.m;
        // dove le carreggiate sono separate si torna sull'altra: il mondo si sposta di tanto
        let altra = |s: f64| {
            let p = self.pezzo(s);
            if p.uno && matches!(p.via, Via::Autostrada | Via::Superstrada) {
                14.0
            } else {
                0.0
            }
        };
        let lato = |s: f64, d: f64| {
            let n = altra(s) - d;
            // mai dall'altra parte della strada
            if d > 0.0 {
                n.min(-1.0)
            } else {
                n
            }
        };
        let mut t = Tratto { da: self.a.clone(), a: self.da.clone(), ..self.clone() };
        t.linea.reverse();
        t.quota.1.reverse();
        for q in &mut t.incroci {
            q[0] = m - q[0];
        }
        t.incroci.reverse();
        for q in &mut t.rotonde {
            (q[3], q[4]) = (m - q[4], m - q[3]);
        }
        t.rotonde.reverse();
        let paesi = self.paesi_al_ritorno();
        let gira = |da: &mut f64, a: &mut f64| (*da, *a) = (m - *a, m - *da);
        t.pezzi.reverse();
        for p in &mut t.pezzi {
            gira(&mut p.da, &mut p.a);
            p.mare_dx = !p.mare_dx;
        }
        if let Some(p) = t.pezzi.first_mut() {
            p.da = 0.0;
        }
        for f in &mut t.fondi {
            gira(&mut f.da, &mut f.a);
            f.sinistra = !f.sinistra;
        }
        t.fondi.sort_by(|a, b| a.da.total_cmp(&b.da));
        for r in &mut t.costa {
            r.gira(m);
        }
        for c in &mut t.cose {
            (c.d, c.s) = (lato(c.s, c.d), m - c.s);
        }
        t.cose.sort_by(|a, b| a.s.total_cmp(&b.s));
        for c in &mut t.case {
            (c.d, c.s) = (lato(c.s, c.d), m - c.s);
        }
        t.case.sort_by(|a, b| a.s.total_cmp(&b.s));
        for a in &mut t.alberi {
            *a = (m - a.0, lato(a.0, a.1));
        }
        t.alberi.sort_by(|a, b| a.0.total_cmp(&b.0));
        t.segnali.retain(|q| {
            !matches!(q.k.as_str(), "limite" | "stop" | "precedenza" | "direzioni" | "localita" | "autovelox")
        });
        for q in &mut t.segnali {
            q.s = m - q.s;
        }
        let nuovo = |s: f64, k: &str, n: &str, v: u32| Segnale {
            s,
            k: k.into(),
            n: n.into(),
            num: String::new(),
            v,
            dir: vec![],
            sopra: false,
        };
        for w in t.pezzi.windows(2) {
            if w[0].limite != w[1].limite {
                t.segnali.push(nuovo(w[1].da, "limite", "", w[1].limite));
            }
        }
        for (s, n) in &paesi {
            t.segnali.push(nuovo(*s, "localita", n, 0));
        }
        t.segnali.sort_by(|a, b| a.s.total_cmp(&b.s));
        if let Some((p, n, h)) = &mut t.orizzonte {
            let v: Vec<f32> = (0..h.len() / *n)
                .flat_map(|k| {
                    let r = (((m - k as f64 * *p) / *p).round().max(0.0) as usize).min(h.len() / *n - 1);
                    h[r * *n..][..*n].to_vec()
                })
                .collect();
            *h = v;
        }
        t.rotonde_dal_verso_giusto();
        t
    }

    /// Dai metri di chi viaggia (contati sull'andata) a quelli di questo tratto.
    pub fn sul_tratto(&self, m: f64) -> f64 {
        porta(&self.passi, m)
    }

    /// Dove si incontrano i cartelli dei paesi tornando (metri del ritorno, nome): un paese
    /// comincia dove, all'andata, finivano le sue case o cominciava quello dopo.
    fn paesi_al_ritorno(&self) -> Vec<(f64, String)> {
        let v: Vec<(f64, &str)> =
            self.segnali.iter().filter(|q| q.k == "localita" && !q.n.is_empty()).map(|q| (q.s, q.n.as_str())).collect();
        let mut o: Vec<(f64, String)> = vec![];
        for (i, &(s, n)) in v.iter().enumerate() {
            let poi = v[i + 1..].iter().find(|q| q.1 != n).map_or(self.m, |q| q.0);
            // le case finiscono dove per 300 metri non ce ne sono più
            let mut fine = s + 60.0;
            for p in self.pezzi.iter().filter(|p| p.a > s && p.scena.urbana()) {
                if p.da > fine + 300.0 {
                    break;
                }
                fine = fine.max(p.a);
            }
            let fine = fine.min(poi);
            // il paese da cui si riparte non ha un cartello: ci si è già dentro
            if fine < self.m - 150.0 && !o.iter().any(|q| q.1 == n && (q.0 - (self.m - fine)).abs() < 1500.0) {
                o.push((self.m - fine, n.to_string()));
            }
        }
        // il nome del posto dove si arriva, se la mappa non lo dava
        if !self.da.is_empty() && !v.iter().any(|q| q.1 == self.da) {
            if let Some(p) = self.pezzi.iter().find(|p| !p.scena.urbana()).filter(|p| p.da > 0.0) {
                o.push((self.m - p.da, self.da.clone()));
            }
        }
        o
    }

    /// Una rotonda si gira sempre verso destra: tornando si passa dall'altra parte dell'isola. La
    /// linea lì si rifà attorno al centro, e tutto quello che viene dopo si sposta di conseguenza.
    fn rotonde_dal_verso_giusto(&mut self) {
        let mut cum = vec![0.0];
        for w in self.linea.windows(2) {
            cum.push(cum[cum.len() - 1] + (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]));
        }
        // metri del file per metro della linea
        let ro = self.m / cum[cum.len() - 1].max(1e-9);
        cum.iter_mut().for_each(|c| *c *= ro);
        let linea = std::mem::take(&mut self.linea);
        let punto = |m: f64| -> [f64; 2] {
            let i = cum.partition_point(|c| *c <= m).clamp(1, cum.len() - 1);
            let u = ((m - cum[i - 1]) / (cum[i] - cum[i - 1]).max(1e-9)).clamp(0.0, 1.0);
            [0, 1].map(|k| linea[i - 1][k] + (linea[i][k] - linea[i - 1][k]) * u)
        };
        let mut nuova: Vec<[f64; 2]> = vec![];
        // da metro vecchio a metro nuovo: per le cose, preciso; per chi viaggia, a passo morbido
        let (mut cose, mut passi) = (vec![[0.0, 0.0]], vec![[0.0, 0.0]]);
        let (mut fatta, mut piu) = (0usize, 0.0);
        let mut prima = 0.0;
        for k in 0..self.rotonde.len() {
            let [x, y, r, a, b] = self.rotonde[k];
            let dist = |p: [f64; 2]| (p[0] - x).hypot(p[1] - y);
            let ang = |p: [f64; 2]| (p[1] - y).atan2(p[0] - x);
            let poi = self.rotonde.get(k + 1).map_or(self.m, |q| (b + q[3]) / 2.0);
            // si lascia la strada dell'andata un po' prima dell'anello, dove è ancora una sola
            let cerca = |da: f64, passo: f64, fine: f64| {
                let mut m = da;
                while dist(punto(m)) < r + 13.0 && (m - fine) * passo < 0.0 && (m - da).abs() < 45.0 {
                    m += passo;
                }
                m.clamp(da.min(fine), da.max(fine))
            };
            let (m0, m1) = (cerca(a, -1.0, prima), cerca(b, 1.0, poi));
            let (p0, p1) = (punto(m0), punto(m1));
            let gira = (0..12).map(|i| punto(a + (b - a) * i as f64 / 12.0)).collect::<Vec<_>>();
            let verso: f64 = gira.windows(2).map(|w| (ang(w[1]) - ang(w[0])).sin()).sum();
            // una punta del viaggio dentro la rotonda, o una rotonda che già va dalla parte giusta
            if verso >= 0.0 || r < 4.0 || dist(p0) < r + 2.0 || dist(p1) < r + 2.0 {
                prima = b;
                continue;
            }
            // si entra e si esce tenendo la destra, a un passo dalla strada
            let di_lato = (7.0 / r).clamp(0.12, 0.6);
            let (t0, t1) = (ang(p0) + di_lato, ang(p1) - di_lato);
            let mut giro = (t1 - t0).rem_euclid(TAU);
            if giro > TAU - 0.4 {
                giro = 0.0;
            }
            while fatta < cum.len() && cum[fatta] < m0 {
                nuova.push(linea[fatta]);
                fatta += 1;
            }
            let n = (giro * r / 2.0).ceil().max(1.0) as usize;
            let mut pezzo = vec![p0];
            pezzo.extend((0..=n).map(|i| {
                let t = t0 + giro * i as f64 / n as f64;
                [x + r * t.cos(), y + r * t.sin()]
            }));
            pezzo.push(p1);
            let lunga = pezzo.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum::<f64>() * ro;
            nuova.extend(pezzo);
            while fatta < cum.len() && cum[fatta] <= m1 {
                fatta += 1;
            }
            let d = lunga - (m1 - m0);
            cose.extend([[m0, m0 + piu], [m1, m1 + piu + d]]);
            // chi viaggia recupera la differenza in un centinaio di metri per parte
            let l = 130f64.min((m0 - prima) * 0.9).min((poi - m1) * 0.9).max(0.0);
            passi.extend([[m0 - l, m0 - l + piu], [m1 + l, m1 + l + piu + d]]);
            // le strade che entrano nella rotonda restano dove sono, ora dall'altra parte
            self.incroci.retain(|q| {
                if q[0] <= m0 || q[0] >= m1 {
                    return true;
                }
                let p = punto(q[0]);
                if dist(p) < r + 6.0 {
                    self.bracci.push([p[0], p[1], q[1], q[2]]);
                }
                false
            });
            self.rotonde[k] = [x, y, r, m0 + piu + dist(p0) - r, m1 + piu + d - (dist(p1) - r)];
            piu += d;
            prima = m1 + l;
        }
        nuova.extend_from_slice(&linea[fatta..]);
        self.linea = nuova;
        if cose.len() < 2 {
            return;
        }
        // tutto quello che ha un metro si sposta con la strada
        let vecchio = self.m;
        self.m += piu;
        let f = |m: f64| porta(&cose, m);
        let dietro: Vec<[f64; 2]> = cose.iter().map(|p| [p[1], p[0]]).collect();
        let ex = |m: f64| porta(&dietro, m);
        for p in &mut self.pezzi {
            (p.da, p.a) = (f(p.da), f(p.a));
        }
        for q in &mut self.fondi {
            (q.da, q.a) = (f(q.da), f(q.a));
        }
        self.segnali.iter_mut().for_each(|q| q.s = f(q.s));
        self.cose.iter_mut().for_each(|q| q.s = f(q.s));
        self.case.iter_mut().for_each(|q| q.s = f(q.s));
        self.alberi.iter_mut().for_each(|q| q.0 = f(q.0));
        self.incroci.iter_mut().for_each(|q| q[0] = f(q[0]));
        // quello che è a passo fisso si legge di nuovo
        let rifai = |n: usize, da: f64, passo: f64| -> Vec<usize> {
            let quanti = ((f(da + (n.max(1) - 1) as f64 * passo) - f(da)) / passo).round().max(0.0) as usize + 1;
            let i = |k: usize| ((ex(f(da) + k as f64 * passo) - da) / passo).round().clamp(0.0, (n.max(1) - 1) as f64);
            (0..quanti).map(|k| i(k) as usize).collect()
        };
        for r in &mut self.costa {
            let v = rifai(r.mare.len(), r.da, r.passo);
            r.mare = v.iter().map(|i| r.mare[*i]).collect();
            r.sabbia = v.iter().map(|i| r.sabbia[*i]).collect();
            r.da = f(r.da);
        }
        if self.quota.0 > 0.0 && !self.quota.1.is_empty() {
            let (p, z) = (self.quota.0, &self.quota.1);
            let n = (self.m / p).ceil() as usize + 1;
            let q = (0..n).map(|k| {
                let u = (ex(k as f64 * p).min(vecchio) / p).clamp(0.0, (z.len() - 1) as f64);
                let j = (u as usize + 1).min(z.len() - 1);
                z[u as usize] * (1.0 - u.fract()) + z[j] * u.fract()
            });
            self.quota.1 = q.collect();
        }
        if let Some((p, n, h)) = &mut self.orizzonte {
            let v = rifai(h.len() / *n, 0.0, *p);
            *h = v.iter().flat_map(|i| h[i * *n..][..*n].to_vec()).collect();
        }
        self.passi = passi;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Una rotonda di raggio 20 col centro in (300, 0): si arriva da ovest, si gira sotto e si esce a
    /// nord (tre quarti di giro) oppure a est (mezzo).
    fn tratto(nord: bool) -> Tratto {
        let mut p = vec![[0.0, 0.0], [280.0, 0.0]];
        let fino = if nord { 27 } else { 18 };
        p.extend((1..=fino).map(|i| {
            let t = (180.0 + 10.0 * i as f64).to_radians();
            [300.0 + 20.0 * t.cos(), 20.0 * t.sin()]
        }));
        p.push(if nord { [300.0, 400.0] } else { [700.0, 0.0] });
        let l: f64 = p.windows(2).map(|w: &[[f64; 2]]| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        let (x, y): (Vec<f64>, Vec<f64>) = p.iter().map(|q| (q[0], q[1])).unzip();
        let b = 280.0 + 20.0 * (fino as f64 * 10.0).to_radians();
        let j = format!(
            r#"{{"da":"Qui","a":"Là","m":{l},"x":{x:?},"y":{y:?},
            "pezzi":[{{"da":0,"a":{l},"t":"locale","c":1,"lim":50,"urb":1}}],
            "segnali":[{{"s":100,"k":"semaforo"}},{{"s":0,"k":"localita","n":"Qui"}}],
            "quota":{{"p":50,"z":[0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15]}},
            "incroci":[[{},180,6]],"rotonde":[[300,0,20,280,{b}]]}}"#,
            280.0 + 31.4
        );
        Tratto::da_json(&j).unwrap()
    }

    #[test]
    fn al_ritorno_la_rotonda_si_gira_dalla_sua_parte() {
        for nord in [true, false] {
            let t = tratto(nord);
            let r = t.ritorno();
            // la linea tiene l'isola a sinistra, come all'andata
            let giro = |t: &Tratto| -> f64 {
                let vicini: Vec<_> = t.linea.iter().filter(|p| (p[0] - 300.0).hypot(p[1]) < 21.0).collect();
                let a: Vec<f64> = vicini.iter().map(|p| p[1].atan2(p[0] - 300.0)).collect();
                a.windows(2).map(|w| (w[1] - w[0]).sin()).sum()
            };
            assert!(giro(&t) > 1.0 && giro(&r) > 0.5, "{} {}", giro(&t), giro(&r));
            let lunga: f64 = r.linea.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
            assert!((lunga - r.m).abs() < 1.0, "{lunga} {}", r.m);
            assert!((r.pezzi.last().unwrap().a - r.m).abs() < 1.0);
            // quello che sta lontano dalla rotonda è rimasto al suo posto
            let q = r.segnali.iter().find(|q| q.k == "semaforo").unwrap();
            assert!((r.m - q.s - 100.0).abs() < 1.0);
            // chi viaggia parte e arriva alle punte, e va sempre avanti
            assert_eq!(r.sul_tratto(0.0), 0.0);
            assert!((r.sul_tratto(t.m) - r.m).abs() < 1.0);
            let v: Vec<f64> = (0..=700).map(|k| r.sul_tratto(k as f64)).collect();
            assert!(v.windows(2).all(|w| w[1] - w[0] > 0.3 && w[1] - w[0] < 2.0));
            // il braccio a sud non è più sulla strada, ma si vede ancora
            assert!(r.incroci.is_empty() && r.bracci.len() == 1);
            assert!((r.bracci[0][1] + 20.0).abs() < 1.0);
        }
    }

    #[test]
    fn i_paesi_si_incontrano_anche_tornando() {
        let t = Tratto::da_json(
            r#"{"da":"Uno","a":"Tre","m":9000,"x":[0,9000],"y":[0,0],
            "pezzi":[{"da":0,"a":1000,"t":"locale","c":1,"lim":50,"urb":1},
                     {"da":1000,"a":4000,"t":"statale","c":1,"lim":90},
                     {"da":4000,"a":5000,"t":"locale","c":1,"lim":50,"urb":1},
                     {"da":5000,"a":7000,"t":"statale","c":1,"lim":90},
                     {"da":7000,"a":9000,"t":"locale","c":1,"lim":50,"urb":1}],
            "segnali":[{"s":0,"k":"localita","n":"Uno"},{"s":4000,"k":"localita","n":"Due"},
                       {"s":7000,"k":"localita","n":"Tre"}]}"#,
        )
        .unwrap();
        let r = t.ritorno();
        let v: Vec<(f64, &str)> = r.segnali.iter().filter(|q| q.k == "localita").map(|q| (q.s, q.n.as_str())).collect();
        assert_eq!(v, vec![(4000.0, "Due"), (8000.0, "Uno")]);
    }
}
