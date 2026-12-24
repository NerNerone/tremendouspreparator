//! Il tratto come lo descrive il file (`tratto.md`): forma, pezzi di strada, segnali, cose ai
//! lati, palazzi e fondo. Tutte le distanze sono in metri dalla partenza; di lato, d > 0 = a
//! sinistra di chi viaggia.

use super::colori::Terreno;
use super::json::{leggi, J};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Via {
    Autostrada,
    Superstrada,
    Rampa,
    Statale,
    Provinciale,
    Locale,
    Via,
}

/// Che posto sembra: decide sezione della strada, case e arredo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scena {
    Autostrada,
    Superstrada,
    Svincolo,
    Statale,
    Campagna,
    Periferia,
    Viale,
    Centro,
    Lungomare,
    Montagna,
}

impl Scena {
    pub const ALL: [Scena; 10] = [
        Scena::Autostrada,
        Scena::Superstrada,
        Scena::Svincolo,
        Scena::Statale,
        Scena::Campagna,
        Scena::Periferia,
        Scena::Viale,
        Scena::Centro,
        Scena::Lungomare,
        Scena::Montagna,
    ];
    pub fn urbana(self) -> bool {
        matches!(self, Scena::Periferia | Scena::Viale | Scena::Centro | Scena::Lungomare)
    }
    pub fn veloce(self) -> bool {
        matches!(self, Scena::Autostrada | Scena::Superstrada)
    }
}

#[derive(Clone, Debug)]
pub struct Pezzo {
    pub da: f64,
    pub a: f64,
    pub via: Via,
    pub scena: Scena,
    /// corsie nel proprio senso
    pub corsie: u32,
    pub uno: bool,
    pub limite: u32,
    pub nome: String,
    pub sigla: String,
    pub galleria: bool,
    pub ponte: bool,
    /// sotto il ponte c'è acqua
    pub acqua: bool,
    /// sul lungomare: il mare sta a destra
    pub mare_dx: bool,
}

#[derive(Clone, Debug)]
pub struct Cosa {
    pub s: f64,
    pub d: f64,
    pub k: String,
    pub n: String,
}

#[derive(Clone, Debug)]
pub struct Segnale {
    pub s: f64,
    pub k: String,
    pub n: String,
    pub num: String,
    pub v: u32,
    pub dir: Vec<String>,
    pub sopra: bool,
}

/// Un palazzo della prima fila: centro, facciata, larghezza (metri) e piani (0 = non si sa).
#[derive(Clone, Copy, Debug)]
pub struct Casa {
    pub s: f64,
    pub d: f64,
    pub w: f64,
    pub piani: u32,
}

#[derive(Clone, Debug)]
pub struct Fondo {
    pub da: f64,
    pub a: f64,
    pub sinistra: bool,
    pub ter: Terreno,
    /// falso se la mappa non diceva niente (il terreno è indovinato)
    pub noto: bool,
    /// i colori della foto satellitare (0xRRGGBB), se ci sono
    pub colori: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct Tratto {
    pub da: String,
    pub a: String,
    pub m: f64,
    pub linea: Vec<[f64; 2]>,
    pub pezzi: Vec<Pezzo>,
    pub segnali: Vec<Segnale>,
    pub cose: Vec<Cosa>,
    pub case: Vec<Casa>,
    pub fondi: Vec<Fondo>,
    pub fonte: String,
    /// alberi veri vicino alla strada: metro e distanza
    pub alberi: Vec<(f64, f64)>,
    /// profilo vero delle colline: passo in metri, direzioni, decimi di grado
    pub orizzonte: Option<(f64, usize, Vec<f32>)>,
    /// dove comincia la sabbia e dove l'acqua, lungo la costa
    pub costa: Vec<super::costa::Riva>,
    /// la forma vera di acqua e spiaggia: celle fini vicino, larghe più in là
    pub acque: Vec<std::rc::Rc<super::costa::Acque>>,
    /// le altezze lungo la strada: passo e metri sul mare
    pub quota: (f64, Vec<f64>),
    /// strade che si staccano: metro, direzione (gradi da nord) e larghezza (metri)
    pub incroci: Vec<[f64; 3]>,
    /// rotonde: centro e raggio (metri), da che metro a che metro
    pub rotonde: Vec<[f64; 5]>,
    /// tutta la zona dall'alto
    pub pianta: Option<std::rc::Rc<super::costa::Pianta>>,
}

fn terreno(k: &str) -> Option<Terreno> {
    Some(match k {
        "campo" | "cantiere" | "terra" => Terreno::Campi,
        // in Toscana le «serre» sono vivai: piante in fila
        "vigna" | "serre" => Terreno::Vigna,
        "uliveto" | "frutteto" => Terreno::Ulivi,
        "prato" | "parco" | "palude" => Terreno::Prato,
        "bosco" => Terreno::Bosco,
        "macchia" | "incolto" => Terreno::Macchia,
        "roccia" | "cava" => Terreno::Roccia,
        "spiaggia" => Terreno::Sabbia,
        "acqua" => Terreno::Acqua,
        "mare" => Terreno::Mare,
        "case" | "costruito" => Terreno::Paese,
        "negozi" => Terreno::Citta,
        "industria" | "ferrovia" => Terreno::Industria,
        _ => return None,
    })
}

fn colore(j: &J) -> Option<u32> {
    match j {
        J::Num(v) => Some(*v as u32 & 0xff_ffff),
        J::Str(s) => u32::from_str_radix(s.trim_start_matches('#'), 16).ok().map(|c| c & 0xff_ffff),
        _ => None,
    }
}

impl Tratto {
    /// Legge il file del tratto; `None` se non è un tratto.
    pub fn da_json(testo: &str) -> Option<Tratto> {
        let j = leggi(testo)?;
        let (xs, ys) = (j.get("x").arr(), j.get("y").arr());
        let linea: Vec<[f64; 2]> = xs.iter().zip(ys).filter_map(|(x, y)| Some([x.num()?, y.num()?])).collect();
        if linea.len() < 2 {
            return None;
        }
        let n = |j: &J, k: &str| j.get(k).num().unwrap_or(0.0);
        let st = |j: &J, k: &str| j.get(k).str().to_string();
        let mut t = Tratto {
            da: st(&j, "da"),
            a: st(&j, "a"),
            m: n(&j, "m"),
            linea,
            fonte: {
                let f = j.get("dati").get("fonte").str();
                if f.is_empty() { "© OpenStreetMap contributors" } else { f }.to_string()
            },
            ..Default::default()
        };
        if t.m <= 0.0 {
            t.m = t.linea.windows(2).map(|w| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1])).sum();
        }
        let alti = j.get("alti").arr();
        for (i, p) in j.get("palazzi").arr().iter().enumerate() {
            let v: Vec<f64> = p.arr().iter().filter_map(|v| v.num()).collect();
            if let [s, d, w, h, ..] = v[..] {
                // dove si sa l'altezza vera, i piani vengono da lì (3,7 m l'uno)
                let alto = alti.get(i).and_then(|v| v.num()).unwrap_or(0.0);
                let piani = if alto > 0.0 { (alto / 3.7).round().max(1.0) } else { h };
                t.case.push(Casa { s, d, w, piani: piani as u32 });
            }
        }
        for q in j.get("case").get("r").arr() {
            let v: Vec<f64> = q.arr().iter().filter_map(|v| v.num()).collect();
            if let [s, d, w, alto] = v[..] {
                t.case.push(Casa { s, d, w, piani: (alto / 3.7).round().max(1.0) as u32 });
            }
        }
        for q in j.get("alberi").arr() {
            if let [s, d] = q.arr() {
                t.alberi.push((s.num().unwrap_or(0.0), d.num().unwrap_or(0.0)));
            }
        }
        t.alberi.sort_by(|a, b| a.0.total_cmp(&b.0));
        let o = j.get("orizzonte");
        let h: Vec<f32> = o.get("h").arr().iter().filter_map(|v| Some(v.num()? as f32)).collect();
        let nn = n(o, "n") as usize;
        if nn > 0 && h.len() >= nn && n(o, "p") > 0.0 {
            t.orizzonte = Some((n(o, "p"), nn, h));
        }
        let numeri = |j: &J| -> Vec<f64> { j.arr().iter().filter_map(|v| v.num()).collect() };
        for r in j.get("costa").arr() {
            let (mare, sabbia) = (numeri(r.get("m")), numeri(r.get("b")));
            if !mare.is_empty() && mare.len() == sabbia.len() && n(r, "p") > 0.0 {
                t.costa.push(super::costa::Riva {
                    sinistra: st(r, "l") == "sx",
                    da: n(r, "da"),
                    passo: n(r, "p"),
                    mare,
                    sabbia,
                });
            }
        }
        for g in j.get("acque").arr() {
            let l = n(g, "n") as usize;
            let b: Vec<_> = g
                .get("b")
                .arr()
                .iter()
                .filter_map(|q| match q.arr() {
                    [i, y, k] if l <= 256 => {
                        Some((i.num()? as i64, y.num()? as i64, super::costa::corse(k.str(), l * l)?))
                    }
                    _ => None,
                })
                .collect();
            t.acque.extend(super::costa::Acque::nuove(n(g, "p"), l, &b).map(std::rc::Rc::new));
        }
        t.incroci = j.get("incroci").arr().iter().filter_map(|v| numeri(v).try_into().ok()).collect();
        t.rotonde = j.get("rotonde").arr().iter().filter_map(|v| numeri(v).try_into().ok()).collect();
        let q = j.get("quota");
        t.quota = (n(q, "p"), numeri(q.get("z")));
        let p = j.get("pianta");
        let alt = numeri(p.get("alt")).into_iter().map(|v| v as f32).collect();
        t.pianta = super::costa::Pianta::leggi(
            n(p, "x"),
            n(p, "y"),
            n(p, "l"),
            n(p, "n") as usize,
            p.get("k").str(),
            n(p, "na") as usize,
            alt,
        )
        .map(std::rc::Rc::new);
        t.case.sort_by(|a, b| a.s.total_cmp(&b.s));
        // i colori stanno in una tavolozza del tratto; ogni fondo dice quali usa
        // (meglio quelli senza ritocchi: li porta in chiaro la nostra tavolozza)
        let tinte: Vec<u32> = j.uno(&["tinte_vere", "tinte"]).arr().iter().filter_map(colore).collect();
        for f in j.get("fondo").arr() {
            let colori = match f.get("c").arr() {
                [] => f.uno(&["col", "colori"]).arr().iter().filter_map(colore).collect(),
                c => c.iter().filter_map(|i| tinte.get(i.num()? as usize).copied()).collect(),
            };
            let k = terreno(f.get("k").str());
            t.fondi.push(Fondo {
                da: n(f, "da"),
                a: n(f, "a"),
                sinistra: st(f, "l") == "sx",
                ter: k.unwrap_or(Terreno::Campi),
                noto: k.is_some(),
                colori,
            });
        }
        t.fondi.sort_by(|a, b| a.da.total_cmp(&b.da));
        for q in j.get("segnali").arr() {
            t.segnali.push(Segnale {
                s: n(q, "s"),
                k: st(q, "k"),
                n: st(q, "n"),
                num: st(q, "num"),
                v: n(q, "v") as u32,
                dir: q.get("dir").arr().iter().map(|d| d.str().to_string()).collect(),
                sopra: q.get("sopra").vero(),
            });
        }
        for q in j.get("lati").arr() {
            t.cose.push(Cosa { s: n(q, "s"), d: n(q, "d"), k: st(q, "k"), n: st(q, "n") });
        }
        let mut pz: Vec<Pezzo> = vec![];
        for q in j.get("pezzi").arr() {
            let (da, a) = (n(q, "da"), n(q, "a"));
            if a <= da {
                continue;
            }
            let via = match q.get("t").str() {
                "autostrada" => Via::Autostrada,
                "superstrada" => Via::Superstrada,
                "rampa" => Via::Rampa,
                "statale" => Via::Statale,
                "provinciale" => Via::Provinciale,
                "locale" => Via::Locale,
                _ => Via::Via,
            };
            // in una rotonda nessuno viene incontro
            let (uno, urb) = (q.get("uno").vero() || q.get("rot").vero(), q.get("urb").vero());
            let corsie = (n(q, "c") as u32).clamp(1, 5);
            let scena = t.scena(da, a, via, uno, urb, corsie);
            let acqua = t.segnali.iter().any(|z| z.k == "fiume" && z.s > da - 30.0 && z.s < a + 30.0);
            pz.push(Pezzo {
                da,
                a,
                via,
                scena,
                corsie,
                uno,
                // un limite di ripiego (non scritto sulla mappa) in città è 50, non 90
                limite: {
                    let l = (n(q, "lim") as u32).clamp(5, 150);
                    let ripiego = q.get("lim_v").num() == Some(0.0);
                    if ripiego && l > 50 && scena.urbana() {
                        50
                    } else {
                        l
                    }
                },
                nome: st(q, "n"),
                sigla: st(q, "sigla"),
                // un arco o un sottopasso di pochi metri non è una galleria
                galleria: q.get("gal").vero() && a - da > 40.0,
                ponte: q.get("ponte").vero(),
                acqua,
                mare_dx: {
                    let v = |sin| t.riva((da + a) / 2.0, sin).map_or(1e9, |r| r.1);
                    v(false) < v(true)
                },
            });
        }
        if pz.is_empty() {
            return None;
        }
        t.pezzi = unisci(pz);
        // dove la mappa tace: cortili in città, sennò campi
        for i in 0..t.fondi.len() {
            let f = &t.fondi[i];
            if !f.noto && t.pezzo((f.da + f.a) / 2.0).scena.urbana() {
                t.fondi[i].ter = Terreno::Paese;
            }
        }
        Some(t)
    }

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
        // il cartello del paese dove si torna: dove ricominciano le case
        if let Some(i) = t.pezzi.iter().rposition(|p| !p.scena.urbana()) {
            if let Some(p) = t.pezzi.get(i + 1) {
                t.segnali.push(nuovo(p.da, "localita", &t.a, 0));
            }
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
        t
    }

    fn scena(&self, da: f64, a: f64, via: Via, uno: bool, urb: bool, corsie: u32) -> Scena {
        // quanto è fitta la prima fila di case, e quanto è vicina
        let vicine: Vec<&Casa> = self.case.iter().filter(|c| c.s > da - 60.0 && c.s < a + 60.0).collect();
        let fronte: f64 = vicine.iter().map(|c| c.w.min(80.0)).sum::<f64>() / (a - da + 120.0) / 2.0;
        let strette = vicine.iter().filter(|c| c.d.abs() < 9.5).count() * 2 >= vicine.len().max(1);
        let mare = |k| self.fondi.iter().any(|f| f.ter == k && f.da < a && f.a > da);
        // con la riva vera: lungomare solo dove il mare è lì davanti e ci sono case
        let riva = (0..=4).any(|i| {
            let s = da + (a - da) * i as f64 / 4.0;
            [true, false].iter().any(|l| self.riva(s, *l).is_some_and(|r| r.1 < 130.0))
        });
        let riva = riva && (urb || fronte > 0.12);
        match via {
            Via::Autostrada => Scena::Autostrada,
            Via::Superstrada if uno => Scena::Superstrada,
            Via::Rampa => Scena::Svincolo,
            _ if riva || self.costa.is_empty() && (mare(Terreno::Mare) || mare(Terreno::Sabbia)) => Scena::Lungomare,
            _ if fronte > 0.45 && strette => Scena::Centro,
            _ if (urb || fronte > 0.3) && corsie >= 2 => Scena::Viale,
            _ if urb || fronte > 0.3 => Scena::Periferia,
            _ if mare(Terreno::Roccia) => Scena::Montagna,
            Via::Locale | Via::Via => Scena::Campagna,
            _ => Scena::Statale,
        }
    }

    /// Il limite di velocità al metro `m`.
    pub fn pezzo(&self, m: f64) -> &Pezzo {
        let i = self.pezzi.partition_point(|p| p.a <= m).min(self.pezzi.len() - 1);
        &self.pezzi[i]
    }
}

/// I pezzetti corti cambierebbero faccia alla strada per un attimo: prendono quella del vicino.
fn unisci(mut v: Vec<Pezzo>) -> Vec<Pezzo> {
    for i in 1..v.len() {
        if v[i].a - v[i].da < 90.0 && !v[i].galleria {
            let p = v[i - 1].clone();
            // autostrada, svincolo e città restano distinti solo se durano
            (v[i].scena, v[i].corsie, v[i].uno) = (p.scena, p.corsie, p.uno);
        }
    }
    v
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) const PROVA: &str = r#"{"v":1,"da":"Qui","a":"Là","m":900,"dati":{"fonte":"prova"},
      "x":[0,300,600,900],"y":[0,0,40,40],
      "pezzi":[{"da":0,"a":400,"t":"autostrada","c":3,"lim":130,"uno":1,"sigla":"A1"},
               {"da":400,"a":620,"t":"statale","c":1,"lim":70,"ponte":1},
               {"da":620,"a":901,"t":"via","c":1,"lim":30,"urb":1,"n":"Via Roma"}],
      "segnali":[{"s":100,"k":"autovelox"},{"s":500,"k":"fiume","n":"Rio"}],
      "lati":[{"s":700,"d":6,"k":"bar","n":"Caffè Prova"}],
      "palazzi":[[700,6,60,3],[760,6,60,0],[820,5,60,4],[700,-6,60,3],[780,-6,90,3],[860,-6,60,3]],
      "fondo":[{"da":0,"a":900,"l":"sx","k":"campo","col":["6b7a3a","a08a50","41502a"]}]}"#;

    #[test]
    fn legge_un_tratto() {
        let t = Tratto::da_json(PROVA).unwrap();
        assert_eq!(t.pezzi.len(), 3);
        assert_eq!(t.pezzi[0].scena, Scena::Autostrada);
        assert_eq!(t.pezzi[2].scena, Scena::Centro);
        assert!(t.pezzi[1].acqua && !t.pezzi[0].acqua);
        assert_eq!(t.fondi[0].colori, vec![0x6b7a3a, 0xa08a50, 0x41502a]);
        assert_eq!(t.pezzo(650.0).limite, 30);
        assert!(Tratto::da_json("{}").is_none());
    }

    #[test]
    fn si_torna_sulla_stessa_strada() {
        let t = Tratto::da_json(PROVA).unwrap();
        let r = t.ritorno();
        assert_eq!((r.da.as_str(), r.a.as_str()), ("Là", "Qui"));
        // lo stesso posto: stesso limite, il bar dall'altra parte, il campo a destra
        for s in [50.0, 300.0, 500.0, 700.0] {
            assert_eq!(t.pezzo(s).limite, r.pezzo(t.m - s).limite);
            assert_eq!(t.pezzo(s).scena, r.pezzo(t.m - s).scena);
        }
        assert_eq!((r.cose[0].s, r.cose[0].d), (200.0, -6.0));
        assert!(!r.fondi[0].sinistra);
        assert!(r.segnali.iter().all(|q| q.k != "autovelox"));
        let l: Vec<u32> = r.segnali.iter().filter(|q| q.k == "limite").map(|q| q.v).collect();
        assert_eq!(l, vec![70, 130]);
        assert!(r.pezzi.windows(2).all(|w| (w[0].a - w[1].da).abs() < 1e-9));
        assert_eq!(r.linea[0], [900.0, 40.0]);
        // due volte: di nuovo l'andata
        assert_eq!(r.ritorno().cose[0].d, 6.0);
    }
}
