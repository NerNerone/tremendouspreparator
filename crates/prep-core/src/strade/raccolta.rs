//! Raccoglie quel che serve per una strada, a tratte, e ne fa il file. Tutto può mancare tranne il
//! percorso: senza un servizio la strada esce lo stesso.

use super::genera::{genera, Costa, Fonti, Lato, Parte, Quadri, Ramo, BORDO};
use super::mvt::{leggi, Tessera};
use super::piano::{lunghezze, polilinea, sfoltisci, tratte, tx, ty, Percorso, Z};
use super::pianta::{zona, Pianta};
use super::suolo::Suolo;
use super::tondo;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet, VecDeque};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;

const VALHALLA: &str = "https://valhalla1.openstreetmap.de/";
const TESSERE: &str = "https://tiles.openfreemap.org/planet";
const ALTEZZE: &str = "https://s3.amazonaws.com/elevation-tiles-prod/terrarium/";
const COLORI: &str = "https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless_3857/default/g/";
/// Zoom delle tessere rade; tratte per ogni richiesta dei lati (120 km).
const ZB: u32 = 12;
const PEZZO: usize = 4;
/// Da qui in su è città: tessere piene.
const DENSA: u32 = 7;
/// OpenFreeMap: al massimo 3000 tessere e 50 MB per scaricamento chiesto da una persona; ci si
/// ferma prima, e il resto della strada esce senza case.
const MAX_TESSERE: usize = 2800;
const MAX_BYTE: usize = 45_000_000;
/// immagini tenute aperte insieme
const MAX_FOTO: usize = 60;

#[derive(Debug, Clone, PartialEq)]
pub struct Posto {
    pub nome: String,
    pub lat: f64,
    pub lon: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Richiesta {
    pub url: String,
    /// corpo JSON (allora è una POST)
    pub corpo: Option<String>,
    /// solo questi byte, primo e ultimo compresi
    pub pezzo: Option<(u64, u64)>,
}

impl Richiesta {
    pub fn get(url: String) -> Richiesta {
        Richiesta { url, corpo: None, pezzo: None }
    }
    pub fn pezzo(url: String, da: u64, a: u64) -> Richiesta {
        Richiesta { url, corpo: None, pezzo: Some((da, a)) }
    }
}

/// Un'immagine aperta: quadrata, tre byte per punto.
pub struct Immagine {
    pub lato: usize,
    pub rgb: Vec<u8>,
}

type Futuro<'a, T> = Pin<Box<dyn Future<Output = T> + 'a>>;

/// Quello che serve dal mondo di fuori. Le regole di buona educazione coi servizi (quante insieme,
/// ogni quanto, quando smettere) le tiene chi porta la rete.
pub trait Servizi {
    /// Prende tutto; `None` dove non è andata.
    fn prendi(&self, r: Vec<Richiesta>) -> Futuro<'_, Vec<Option<Vec<u8>>>>;
    fn immagine(&self, b: &[u8]) -> Option<Immagine>;
    /// A che punto è (0-1); `false` = smettere.
    fn avanti(&self, quanto: f64, cosa: &str) -> bool;
    /// Autovelox fissi: lat, lon.
    fn velox(&self) -> Vec<[f64; 2]>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Errore {
    /// il servizio delle strade non risponde (o si è senza rete)
    Rete,
    /// fra i due posti non c'è una strada
    NonTrovata,
    /// ci vuole il traghetto
    Traghetto,
    /// lo stesso posto due volte
    Corta,
    Annullato,
}

async fn uno(s: &dyn Servizi, r: Richiesta) -> Option<Vec<u8>> {
    s.prendi(vec![r]).await.pop()?
}

async fn gson(s: &dyn Servizi, url: String, corpo: Option<Value>) -> Option<Value> {
    let b = uno(s, Richiesta { url, corpo: corpo.map(|c| c.to_string()), pezzo: None }).await?;
    serde_json::from_slice(&b).ok()
}

type Chiave = (u32, u32, u32);

/// Le immagini lette a pixel, tenute per tutta la strada.
#[derive(Default)]
struct Foto {
    im: HashMap<(bool, Chiave), Immagine>,
    ordine: VecDeque<(bool, Chiave)>,
}

impl Foto {
    /// `alte` = altezze, se no colori.
    async fn carica(&mut self, s: &dyn Servizi, alte: bool, l: impl IntoIterator<Item = Chiave>) {
        let mut visti = HashSet::new();
        let l: Vec<Chiave> = l.into_iter().filter(|k| !self.im.contains_key(&(alte, *k)) && visti.insert(*k)).collect();
        let url = |(z, x, y): &Chiave| {
            Richiesta::get(if alte { format!("{ALTEZZE}{z}/{x}/{y}.png") } else { format!("{COLORI}{z}/{y}/{x}.jpg") })
        };
        for (k, b) in l.iter().zip(s.prendi(l.iter().map(url).collect()).await) {
            let Some(im) = b.and_then(|b| s.immagine(&b)) else { continue };
            if im.lato == 0 || im.rgb.len() < im.lato * im.lato * 3 {
                continue;
            }
            self.im.insert((alte, *k), im);
            self.ordine.push_back((alte, *k));
            if self.ordine.len() > MAX_FOTO {
                if let Some(k) = self.ordine.pop_front() {
                    self.im.remove(&k);
                }
            }
        }
    }

    fn ha(&self, alte: bool, z: u32) -> bool {
        self.im.keys().any(|k| k.0 == alte && k.1 .0 == z)
    }

    fn pixel(&self, alte: bool, z: u32, [la, lo]: [f64; 2]) -> Option<[u8; 3]> {
        let f = 2f64.powi(z as i32 - Z as i32);
        let (x, y) = (tx(lo) * f, ty(la) * f);
        let im = self.im.get(&(alte, (z, x.floor() as u32, y.floor() as u32)))?;
        let c = |v: f64| ((v - v.floor()) * im.lato as f64) as usize;
        let i = (c(y).min(im.lato - 1) * im.lato + c(x).min(im.lato - 1)) * 3;
        im.rgb.get(i..i + 3)?.try_into().ok()
    }

    fn quota(&self, z: u32, g: [f64; 2]) -> f64 {
        let c = self.pixel(true, z, g).map(|c| c.map(f64::from));
        c.map_or(0.0, |[r, g, b]| r * 256.0 + g + b / 256.0 - 32768.0)
    }
}

fn casella(z: u32, la: f64, lo: f64) -> Chiave {
    let f = 2f64.powi(z as i32 - Z as i32);
    (z, (tx(lo) * f).floor() as u32, (ty(la) * f).floor() as u32)
}

/// Le tessere vettoriali della tratta: piene dove ci sono case da vedere, rade sull'autostrada.
#[derive(Default)]
struct Tessere {
    modello: Option<String>,
    prese: usize,
    byte: usize,
    v: Vec<(Chiave, Option<Rc<Tessera>>)>,
    /// quelle di prima, per i bordi in comune fra una tratta e l'altra
    copia: HashMap<Chiave, Rc<Tessera>>,
}

impl Tessere {
    fn coperta(&self, (x, y): (u32, u32)) -> bool {
        self.v.iter().any(|(k, _)| *k == (Z, x, y) || *k == (ZB, x >> (Z - ZB), y >> (Z - ZB)))
    }

    async fn scarica(&mut self, s: &dyn Servizi, l: &[Chiave]) -> Vec<Option<Rc<Tessera>>> {
        let Some(m) = &self.modello else { return vec![None; l.len()] };
        if self.prese + l.len() > MAX_TESSERE || self.byte > MAX_BYTE {
            return vec![None; l.len()];
        }
        let nuove: Vec<Chiave> = l.iter().filter(|k| !self.copia.contains_key(k)).copied().collect();
        let url = |(z, x, y): &Chiave| {
            let u = m.replace("{z}", &z.to_string()).replace("{x}", &x.to_string());
            Richiesta::get(u.replace("{y}", &y.to_string()))
        };
        let v = s.prendi(nuove.iter().map(url).collect()).await;
        for (k, b) in nuove.into_iter().zip(v) {
            if let Some(b) = b {
                self.prese += 1;
                self.byte += b.len();
                if let Some(t) = leggi(&b) {
                    self.copia.insert(k, Rc::new(t));
                }
            }
        }
        l.iter().map(|k| self.copia.get(k).cloned()).collect()
    }

    async fn porta(&mut self, s: &dyn Servizi, l: Vec<Chiave>) {
        let v = self.scarica(s, &l).await;
        self.v.extend(l.into_iter().zip(v));
    }

    /// Quali tessere per queste caselle z14: `che` dice piena (2), rada (1) o niente (0).
    fn scelte(&self, c: &[((u32, u32), Vec<f64>)], che: impl Fn(f64) -> u8) -> Vec<Chiave> {
        let mut p: Vec<Chiave> = vec![];
        let mut rade: Vec<(Chiave, Vec<(u32, u32)>)> = vec![];
        for (k, ss) in c {
            match ss.iter().map(|s| che(*s)).max() {
                None | Some(0) => {}
                _ if self.coperta(*k) => {}
                Some(1) => {
                    let q = (ZB, k.0 >> (Z - ZB), k.1 >> (Z - ZB));
                    match rade.iter_mut().find(|r| r.0 == q) {
                        Some(r) => r.1.push(*k),
                        None => rade.push((q, vec![*k])),
                    }
                }
                _ => p.push((Z, k.0, k.1)),
            }
        }
        p.extend(rade.into_iter().map(|(q, v)| if v.len() > 1 { q } else { (Z, v[0].0, v[0].1) }));
        p
    }

    /// Le caselle z14 toccate dal bordo dell'acqua che esce dalle tessere prese.
    fn acqua(&self) -> HashSet<(u32, u32)> {
        let mut o = HashSet::new();
        for ((z, x, y), t) in self.v.iter().filter_map(|(k, t)| Some((k, t.as_ref()?))) {
            let q = 2f64.powi(Z as i32 - *z as i32);
            for f in t.get("water").into_iter().flatten().filter(|f| f.t == 3) {
                for w in f.g.iter().flat_map(|r| r.windows(2)) {
                    for t in 0..5 {
                        let t = f64::from(t) / 4.0;
                        let [u, v] = [0, 1].map(|j| w[0][j] + (w[1][j] - w[0][j]) * t);
                        if u <= 0.0 || v <= 0.0 || u >= 1.0 || v >= 1.0 {
                            let c = |a: u32, u: f64| ((f64::from(a) + u.clamp(-0.001, 1.001)) * q).floor() as u32;
                            o.insert((c(*x, u), c(*y, v)));
                        }
                    }
                }
            }
        }
        o
    }
}

const CAMPI: [&str; 21] = [
    "edge.names",
    "edge.length",
    "edge.speed_limit",
    "edge.lane_count",
    "edge.road_class",
    "edge.use",
    "edge.tunnel",
    "edge.bridge",
    "edge.roundabout",
    "edge.toll",
    "edge.begin_shape_index",
    "edge.end_shape_index",
    "edge.traffic_signal",
    "edge.traversability",
    "edge.end_heading",
    "edge.density",
    "node.type",
    "node.intersecting_edge.begin_heading",
    "node.intersecting_edge.road_class",
    "node.intersecting_edge.use",
    "node.intersecting_edge.driveability",
];

fn testo(j: &Value) -> String {
    j.as_str().unwrap_or("").into()
}

/// I lati della rete stradale fra due metri, dalla risposta di Valhalla.
fn lati(v: &Value, p: &Percorso, i0: usize, i1: usize) -> Option<Vec<Lato>> {
    // la forma che torna può avere qualche punto in più: si va coi metri, non con gli indici
    let l: Vec<[f64; 2]> = polilinea(v["shape"].as_str()?).into_iter().map(|g| p.p.xy(g)).collect();
    if l.len() < 2 {
        return None;
    }
    let q = lunghezze(&l);
    let g = (p.q[i1] - p.q[i0]) / q[q.len() - 1].max(1e-9);
    let e = v["edges"].as_array()?;
    let o = e.iter().map(|e| {
        let m = |k: &str| p.q[i0] + q[(e[k].as_u64().unwrap_or(0) as usize).min(q.len() - 1)] * g;
        let n = |k: &str| e[k].as_f64().unwrap_or(0.0).clamp(0.0, 1e6) as u32;
        let si = |k: &str| e[k].as_bool().unwrap_or(false);
        let nodo = &e["end_node"];
        let rami = nodo["intersecting_edges"].as_array().into_iter().flatten();
        Lato {
            da: m("begin_shape_index"),
            a: m("end_shape_index"),
            nomi: e["names"].as_array().into_iter().flatten().map(testo).collect(),
            limite: n("speed_limit"),
            corsie: n("lane_count"),
            classe: testo(&e["road_class"]),
            uso: testo(&e["use"]),
            galleria: si("tunnel"),
            ponte: si("bridge"),
            rotonda: si("roundabout"),
            pedaggio: si("toll"),
            semaforo: si("traffic_signal"),
            doppio: e["traversability"].as_str().is_none_or(|t| t == "both"),
            verso: e["end_heading"].as_f64().unwrap_or(0.0),
            densa: n("density"),
            casello: nodo["type"].as_str() == Some("toll_booth"),
            rami: rami
                .map(|r| Ramo {
                    verso: r["begin_heading"].as_f64().unwrap_or(0.0),
                    classe: testo(&r["road_class"]),
                    uso: testo(&r["use"]),
                    chiusa: r["driveability"].as_str() == Some("none"),
                })
                .collect(),
        }
    });
    Some(o.collect())
}

/// Senza il servizio dei lati: quel che si capisce dalle manovre.
fn lati_dalle_manovre(p: &Percorso, s0: f64, s1: f64) -> Vec<Lato> {
    let man = p.man.iter().filter(|m| m.e > m.s && m.e > s0 && m.s < s1);
    man.map(|m| {
        let nomi: Vec<String> = m.j["street_names"].as_array().into_iter().flatten().map(testo).collect();
        let t = nomi.join(" ");
        let veloce = m.j["highway"].as_bool().unwrap_or(false);
        let tipo = m.j["type"].as_u64().unwrap_or(0);
        let kmh = m.j["length"].as_f64().unwrap_or(0.0) / m.j["time"].as_f64().unwrap_or(1.0).max(1.0) * 3600.0;
        let classe = match () {
            () if veloce => "motorway",
            () if t.contains("SS") => "primary",
            () if t.contains("SP") || t.contains("SR") => "secondary",
            () if kmh > 60.0 => "tertiary",
            () => "residential",
        };
        Lato {
            da: m.s,
            a: m.e,
            nomi,
            classe: classe.into(),
            uso: if (17..=21).contains(&tipo) { "ramp" } else { "road" }.into(),
            rotonda: tipo == 26,
            pedaggio: m.j["toll"].as_bool().unwrap_or(false),
            doppio: !veloce,
            ..Default::default()
        }
    })
    .collect()
}

async fn chiedi_lati(s: &dyn Servizi, p: &Percorso, s0: f64, s1: f64, tutta: bool) -> Vec<Lato> {
    let (mut i0, mut i1) = (0, p.pt.len() - 1);
    if !tutta {
        while i0 < i1 && p.q[i0 + 1] <= s0 {
            i0 += 1;
        }
        while i1 > i0 && p.q[i1 - 1] >= s1 {
            i1 -= 1;
        }
    }
    let forma: Vec<Value> = p.pt[i0..=i1].iter().map(|[la, lo]| json!({"lat": la, "lon": lo})).collect();
    let mut campi: Vec<&str> = CAMPI.to_vec();
    campi.push("shape");
    let corpo = json!({
        "shape": forma,
        "shape_match": if tutta { "edge_walk" } else { "map_snap" },
        "costing": "auto",
        "filters": {"attributes": campi, "action": "include"},
    });
    let v = gson(s, format!("{VALHALLA}trace_attributes"), Some(corpo)).await;
    v.and_then(|v| lati(&v, p, i0, i1)).filter(|l| !l.is_empty()).unwrap_or_else(|| lati_dalle_manovre(p, s0, s1))
}

/// Quanto dettaglio serve a `s` metri: 2 case e negozi, 1 autostrada in campagna, 0 galleria.
fn dettaglio(qui: &[&Lato], svincoli: &[f64], s: f64) -> u8 {
    let Some(e) = qui.iter().find(|e| e.a >= s).or(qui.last()) else { return 1 };
    if e.galleria && e.a - e.da > 200.0 && s - e.da > 100.0 && e.a - s > 100.0 {
        return 0;
    }
    if !veloce(e) || e.densa >= DENSA || svincoli.iter().any(|q| (q - s).abs() < 150.0) {
        2
    } else {
        1
    }
}

fn veloce(e: &Lato) -> bool {
    matches!(e.classe.as_str(), "motorway" | "trunk") && !e.doppio && !e.rotonda
}

/// Prepara la strada fra due posti: il file del tratto, in JSON (docs/FORMATI.md).
pub async fn prepara(da: &Posto, a: &Posto, s: &dyn Servizi) -> Result<Vec<u8>, Errore> {
    let dico = |q: f64, t: &str| if s.avanti(q, t) { Ok(()) } else { Err(Errore::Annullato) };
    dico(0.0, "Cerco la strada")?;
    let corpo = json!({
        "locations": [{"lat": da.lat, "lon": da.lon}, {"lat": a.lat, "lon": a.lon}],
        "costing": "auto",
        "directions_options": {"language": "it-IT"},
        "elevation_interval": 50,
    });
    let r = gson(s, format!("{VALHALLA}route"), Some(corpo)).await.ok_or(Errore::Rete)?;
    if r["trip"]["summary"]["has_ferry"].as_bool() == Some(true) {
        return Err(Errore::Traghetto);
    }
    let p = Percorso::new(&r["trip"]).ok_or(Errore::NonTrovata)?;
    if p.m < 1000.0 {
        return Err(Errore::Corta);
    }
    let tagli = tratte(p.m);
    let zc = if p.m > 3e5 { 11 } else { 12 };
    dico(0.1, "Disegno la mappa")?;
    let indice = gson(s, TESSERE.into(), None).await;
    let mut tess =
        Tessere { modello: indice.and_then(|j| Some(j["tiles"].get(0)?.as_str()?.to_string())), ..Default::default() };
    let mut foto = Foto::default();
    let (pianta, mappa) = mappa(s, &p, &mut tess, &mut foto).await;

    let velox = s.velox();
    let mut suolo = Suolo::default();
    let mut lati_di: Vec<Option<Vec<Lato>>> = vec![None; tagli.len().div_ceil(PEZZO)];
    let mut file = File::default();
    for (i, &(s0, s1)) in tagli.iter().enumerate() {
        let quanto = 0.15 + 0.8 * i as f64 / tagli.len() as f64;
        dico(quanto, "Metto case, negozi e campi")?;
        let k = i / PEZZO;
        if lati_di[k].is_none() {
            let ultima = ((k + 1) * PEZZO).min(tagli.len()) - 1;
            let (a, b) = ((tagli[k * PEZZO].0 - BORDO).max(0.0), (tagli[ultima].1 + BORDO).min(p.m));
            lati_di[k] = Some(chiedi_lati(s, &p, a, b, tagli.len() <= PEZZO).await);
        }
        let e = lati_di[k].as_deref().unwrap_or_default();
        let (e0, e1) = ((s0 - BORDO).max(0.0), (s1 + BORDO).min(p.m));

        // quali tessere
        let qui: Vec<&Lato> = e.iter().filter(|e| e.a > e0 - 500.0 && e.da < e1 + 500.0).collect();
        let autostrada = |c: &str| c.contains("motorway") || c.contains("trunk");
        let svincolo = |l: &&&Lato| l.rami.iter().any(|r| r.uso == "ramp" || autostrada(&r.classe) && r.uso != "road");
        let svincoli: Vec<f64> = qui.iter().filter(|l| veloce(l)).filter(svincolo).map(|l| l.a).collect();
        tess.v.clear();
        let l = tess.scelte(&p.caselle(e0, e1, 130.0), |s| dettaglio(&qui, &svincoli, s));
        tess.porta(s, l).await;
        // il margine fino a 310 m (la riva si cerca fin lì) serve solo se nelle tessere accanto c'è
        // acqua che arriva al bordo
        let acqua = tess.acqua();
        let mut largo = p.caselle(e0, e1, 310.0);
        largo.retain(|(k, _)| acqua.contains(k) && !tess.coperta(*k));
        let l = tess.scelte(&largo, |_| 1);
        tess.porta(s, l).await;

        // colori, monti, campi
        let (l, q) = p.fetta(e0, e1);
        let mut geo = vec![p.p.geo(l[0])];
        for j in 1..l.len() {
            let n = ((q[j] - q[j - 1]) / 400.0).ceil().max(1.0);
            geo.extend(
                (1..=n as usize).map(|t| p.p.geo([0, 1].map(|c| l[j - 1][c] + (l[j][c] - l[j - 1][c]) * t as f64 / n))),
            );
        }
        const LATI: [(f64, f64); 4] = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
        let vicine = geo.iter().flat_map(|[a, o]| LATI.map(|(i, j)| casella(zc, a + i * 0.0011, o + j * 0.0015)));
        foto.carica(s, false, vicine).await;
        let monti = geo.iter().step_by(4).flat_map(|[a, o]| {
            LATI.map(|(i, j)| casella(8, a + i * 0.25, o + j * 0.33)).into_iter().chain([casella(8, *a, *o)])
        });
        foto.carica(s, true, monti).await;
        let campi = suolo.carica(&geo, s).await;
        let prese: Vec<(Chiave, Rc<Tessera>)> = tess.v.iter().filter_map(|(k, t)| Some((*k, t.clone()?))).collect();
        let colore = |g| foto.pixel(false, zc, g);
        let quota = |g| foto.quota(8, g);
        let terra = |g| suolo.qui(g);
        let op = Fonti {
            colore: foto.ha(false, zc).then_some(&colore),
            quota: foto.ha(true, 8).then_some(&quota),
            terra: campi.then_some(&terra),
            pianta: pianta.as_ref(),
            velox: &velox,
        };
        file.metti(genera(&p, (s0, s1), e, &prese, &da.nome, &op));
        // resta solo quello che può servire alla prossima
        let tenute: HashSet<Chiave> = tess.v.iter().map(|t| t.0).collect();
        tess.copia.retain(|k, _| tenute.contains(k));
    }
    dico(1.0, "Pronta")?;
    file.chiudi(da, a, &p, mappa).ok_or(Errore::NonTrovata)
}

/// La zona intera, da al massimo 4 tessere rade e 4 di altezze.
async fn mappa(s: &dyn Servizi, p: &Percorso, t: &mut Tessere, foto: &mut Foto) -> (Option<Pianta>, Option<Value>) {
    let (x, y, r) = zona(&p.l);
    let (mut la, mut lo) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
    for i in 0..=8 {
        for j in 0..=8 {
            let v = |k: i32| f64::from(k) / 4.0 - 1.0;
            let [a, o] = p.p.geo([x + r * v(i), y + r * v(j)]);
            la = (la.0.min(a), la.1.max(a));
            lo = (lo.0.min(o), lo.1.max(o));
        }
    }
    let celle = |z: u32| {
        let ((_, x0, y0), (_, x1, y1)) = (casella(z, la.1, lo.0), casella(z, la.0, lo.1));
        (x0, x1, y0, y1)
    };
    let quante = |z| {
        let (x0, x1, y0, y1) = celle(z);
        u64::from(x1 - x0 + 1) * u64::from(y1 - y0 + 1)
    };
    let lista = |z| -> Vec<Chiave> {
        let (x0, x1, y0, y1) = celle(z);
        (x0..=x1).flat_map(|x| (y0..=y1).map(move |y| (z, x, y))).collect()
    };
    let z = (5..=11).rev().find(|z| quante(*z) <= 4).unwrap_or(4);
    let l = lista(z);
    let v = t.scarica(s, &l).await;
    let v: Vec<_> = l
        .into_iter()
        .zip(v)
        .filter_map(|((_, x, y), t)| Some(((x, y), Rc::try_unwrap(t?).unwrap_or_else(|t| (*t).clone()))))
        .collect();
    let zq = (4..=z.min(8)).rev().find(|z| quante(*z) <= 4).unwrap_or(3);
    foto.carica(s, true, lista(zq)).await;
    if v.is_empty() {
        return (None, None);
    }
    let pi = Pianta::new(z, v);
    let quota = |g| foto.quota(zq, g);
    let m = pi.fai(p, if foto.ha(true, zq) { Some(&quota) } else { None });
    (Some(pi), Some(m))
}

/// Il file, una tratta dopo l'altra.
#[derive(Default)]
struct File {
    linea: Vec<[f64; 2]>,
    p: Parte,
}

impl File {
    fn metti(&mut self, t: Parte) {
        let o = &mut self.p;
        // il primo punto ripete l'ultimo della tratta prima
        self.linea.extend(t.linea.into_iter().skip(usize::from(!self.linea.is_empty())));
        for p in t.pezzi {
            // al taglio lo stesso pezzo di strada torna uno
            match o.pezzi.last_mut() {
                Some(q) if q["a"] == p["da"] && uguali(q, &p) => q["a"] = p["a"].clone(),
                _ => o.pezzi.push(p),
            }
        }
        // il limite è già detto se non è cambiato davvero
        let ultimo = o.segnali.iter().rev().find(|q| q["k"] == "limite").map(|q| q["v"].clone());
        let mut primo = true;
        o.segnali.extend(t.segnali.into_iter().filter(|q| {
            let ripete = primo && q["k"] == "limite" && Some(&q["v"]) == ultimo.as_ref();
            primo &= q["k"] != "limite";
            !ripete
        }));
        o.incroci.extend(t.incroci);
        o.rotonde.extend(t.rotonde);
        o.lati.extend(t.lati);
        o.palazzi.extend(t.palazzi);
        o.alti.extend(t.alti);
        let n = o.tinte.len();
        o.tinte.extend(t.tinte);
        for mut f in t.fondo {
            f.c.iter_mut().for_each(|c| *c += n);
            o.fondo.push(f);
        }
        for c in t.costa {
            let attacca = |q: &&mut Costa| q.sx == c.sx && q.lago == c.lago && q.da + q.m.len() as i64 * 20 == c.da;
            match o.costa.iter_mut().find(attacca) {
                Some(q) => {
                    q.m.extend(c.m);
                    q.b.extend(c.b);
                }
                None => o.costa.push(c),
            }
        }
        for g in t.acque {
            match o.acque.iter_mut().find(|q| q.p == g.p) {
                Some(q) => {
                    let gia: HashSet<(i64, i64)> = q.b.iter().map(|b| (b.0, b.1)).collect();
                    q.b.extend(g.b.into_iter().filter(|b| !gia.contains(&(b.0, b.1))));
                }
                None => o.acque.push(g),
            }
        }
        o.orizzonte.extend(t.orizzonte);
        o.quota.extend(t.quota);
    }

    fn chiudi(self, da: &Posto, a: &Posto, p: &Percorso, mappa: Option<Value>) -> Option<Vec<u8>> {
        let mut o = self.p;
        let ultimo = tondo(p.m);
        // la strada comincia a zero e finisce in fondo, senza buchi
        o.pezzi.first_mut()?["da"] = 0.into();
        o.pezzi.last_mut()?["a"] = ultimo.into();
        let n = |p: &Value, k: &str| p[k].as_f64().unwrap_or(0.0);
        let sec: f64 = o.pezzi.iter().map(|p| (n(p, "a") - n(p, "da")) * 3.6 / n(p, "lim").max(5.0)).sum();
        let linea = sfoltisci(&self.linea, 0.3);
        let decimi = |j: usize| -> Vec<f64> { linea.iter().map(|p| tondo(p[j] * 10.0) as f64 / 10.0).collect() };
        let mut f = json!({
            "v": 1,
            "da": da.nome,
            "a": a.nome,
            "m": ultimo,
            "sec": tondo(sec),
            "dati": {
                "fonte": "© OpenStreetMap contributors",
                "licenza": "ODbL 1.0",
                "strada": "Valhalla (FOSSGIS)",
                "tessere": "OpenFreeMap © OpenMapTiles",
                "satellite": ["© ESA WorldCover 2021, CC BY 4.0", "EOxCloudless 2016 by EOX, CC BY 4.0"],
                "altezze": "Terrain Tiles (AWS)",
            },
            "x": decimi(0),
            "y": decimi(1),
            "pezzi": o.pezzi,
            "segnali": o.segnali,
            "incroci": o.incroci,
            "rotonde": o.rotonde,
            "lati": o.lati,
            "palazzi": o.palazzi,
            "alti": o.alti,
        });
        f["fondo"] = o
            .fondo
            .iter()
            .map(|f| {
                let mut j = json!({"da": f.da, "a": f.a, "l": if f.sx { "sx" } else { "dx" }, "k": f.k});
                if !f.c.is_empty() {
                    j["c"] = json!(f.c);
                }
                j
            })
            .collect();
        if !o.tinte.is_empty() {
            f["tinte_vere"] = json!(o.tinte);
        }
        f["costa"] = o
            .costa
            .iter()
            .map(|c| {
                let l = if c.sx { "sx" } else { "dx" };
                let mut j = json!({"l": l, "da": c.da, "p": 20, "m": c.m, "b": c.b});
                if c.lago {
                    j["t"] = "lago".into();
                }
                j
            })
            .collect();
        o.acque.sort_by_key(|q| q.p);
        f["acque"] = o.acque.iter().map(|Quadri { p, b }| json!({"p": p, "n": 32, "b": b})).collect();
        if !o.orizzonte.is_empty() {
            f["orizzonte"] = json!({"p": 2000, "n": 36, "h": o.orizzonte});
        }
        if !o.quota.is_empty() {
            f["quota"] = json!({"p": 50, "z": o.quota});
        }
        if let Some(m) = mappa {
            f["pianta"] = m;
        }
        serde_json::to_vec(&f).ok()
    }
}

fn uguali(a: &Value, b: &Value) -> bool {
    let senza = |j: &Value| {
        let mut j = j.clone();
        if let Some(o) = j.as_object_mut() {
            o.remove("da");
            o.remove("a");
        }
        j
    };
    senza(a) == senza(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studyday::{pack, Tract};
    use std::cell::RefCell;
    use std::task::{Context, Poll, Waker};

    /// Solo il percorso: nessun altro servizio risponde.
    struct Povero {
        viaggio: Value,
        chieste: RefCell<Vec<String>>,
        fino: f64,
    }

    impl Servizi for Povero {
        fn prendi(&self, r: Vec<Richiesta>) -> Futuro<'_, Vec<Option<Vec<u8>>>> {
            let uno = |r: Richiesta| {
                self.chieste.borrow_mut().push(r.url.clone());
                r.url.ends_with("/route").then(|| self.viaggio.to_string().into_bytes())
            };
            Box::pin(std::future::ready(r.into_iter().map(uno).collect()))
        }
        fn immagine(&self, _: &[u8]) -> Option<Immagine> {
            None
        }
        fn avanti(&self, q: f64, _: &str) -> bool {
            q <= self.fino
        }
        fn velox(&self) -> Vec<[f64; 2]> {
            vec![[45.0, 9.02], [40.0, 9.0]]
        }
    }

    /// La forma di Valhalla: differenze per un milione, cinque bit per volta.
    fn forma(p: &[[f64; 2]]) -> String {
        let (mut o, mut u) = (String::new(), [0i64; 2]);
        for q in p {
            for j in 0..2 {
                let v = (q[j] * 1e6).round() as i64;
                let d = v - u[j];
                u[j] = v;
                let mut d = if d < 0 { !(d << 1) } else { d << 1 } as u64;
                while d >= 32 {
                    o.push(char::from((d as u8 & 31 | 32) + 63));
                    d >>= 5;
                }
                o.push(char::from(d as u8 + 63));
            }
        }
        o
    }

    fn viaggio(p: &[[f64; 2]], traghetto: bool) -> Value {
        json!({"trip": {"summary": {"has_ferry": traghetto}, "legs": [{
            "shape": forma(p),
            "summary": {"time": 300.0, "length": 5.0},
            "elevation": [100.0, 110.0, 120.0],
            "maneuvers": [{"type": 1, "begin_shape_index": 0, "end_shape_index": p.len() - 1,
                "street_names": ["SP12", "Via Emilia"], "length": 5.0, "time": 300.0}],
        }]}})
    }

    fn fai(viaggio: Value, fino: f64) -> (Result<Vec<u8>, Errore>, Vec<String>) {
        let s = Povero { viaggio, chieste: RefCell::default(), fino };
        let p = |n: &str| Posto { nome: n.into(), lat: 45.0, lon: 9.0 };
        let (a, b) = (p("Partenza"), p("Arrivo"));
        let r = {
            let mut f = std::pin::pin!(prepara(&a, &b, &s));
            match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
                Poll::Ready(r) => r,
                Poll::Pending => panic!("in attesa"),
            }
        };
        (r, s.chieste.into_inner())
    }

    #[test]
    fn con_il_solo_percorso_la_strada_esce_lo_stesso() {
        let l: Vec<[f64; 2]> = (0..=60).map(|i| [45.0, 9.0 + f64::from(i) * 0.001]).collect();
        let (r, chieste) = fai(viaggio(&l, false), 1.0);
        let b = r.unwrap();
        let t = Tract::open(&b).unwrap();
        assert!((4600..4850).contains(&t.m), "{} m", t.m);
        assert_eq!((t.da.as_str(), t.a.as_str()), ("Partenza", "Arrivo"));
        assert!(pack(&b).is_some());
        // tutto quello che si è chiesto è cifrato, e il percorso una volta sola
        assert!(chieste.iter().all(|u| u.starts_with("https://")));
        assert_eq!(chieste.iter().filter(|u| u.ends_with("/route")).count(), 1);
        let j: Value = serde_json::from_slice(&b).unwrap();
        assert_eq!(j["pezzi"][0]["sigla"], "SP12");
        let velox = j["segnali"].as_array().unwrap().iter().filter(|s| s["k"] == "autovelox").count();
        assert_eq!(velox, 1);
    }

    #[test]
    fn quando_non_si_puo_si_dice_perche() {
        let l = [[45.0, 9.0], [45.0, 9.05]];
        assert_eq!(fai(viaggio(&l, true), 1.0).0, Err(Errore::Traghetto));
        assert_eq!(fai(viaggio(&[[45.0, 9.0], [45.0, 9.001]], false), 1.0).0, Err(Errore::Corta));
        assert_eq!(fai(json!({"error": "no"}), 1.0).0, Err(Errore::NonTrovata));
        assert_eq!(fai(viaggio(&l, false), 0.05).0, Err(Errore::Annullato));
    }
}
