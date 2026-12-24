//! «Scendi in pista»: tre secondi in prima persona quando la propria monoposto entra in gara.
//! Si guarda dagli occhi del pilota del proprio mezzo, cioè dal modello stesso (senza la sua
//! testa e il suo busto): davanti il muso, le braccia, il volante o il manubrio, l'animale, in
//! prospettiva e con la stessa lente della pista. Poi il semaforo con cinque rosse, «VIA!», la
//! partenza e una dissolvenza a pixel nella gara. Con le animazioni ridotte non si mostra.

use crate::canvas::{rgb, text_w, Frame};
use crate::js::round;
use crate::models::pilota::{G_BUSTO, G_TESTA};
use crate::scene::Camera;
use crate::sol::{render_view, Prim, Sky, Sprite, V3};

/// Quando si spengono le rosse.
pub const GO: f64 = 2.4;
/// Durata, dissolvenza compresa.
pub const DUR: f64 = 3.5;
/// Dissolvenza in entrata e in uscita.
pub const FADE: f64 = 0.35;

/// Cosa si tiene davanti.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Seat {
    /// muso e ruote davanti, volante (monoposto, kart)
    Muso,
    /// cruscotto, montanti e volante, vetri trasparenti
    Volante,
    /// serbatoio e manubrio
    Moto,
    /// manubrio sottile e campanello
    Campanello,
    /// pannello con le leve
    Comandi,
    /// maniglia del carrello
    Maniglia,
    /// braccioli della sedia
    Braccioli,
    /// bordo della vasca e paperella
    Vasca,
    /// testa dell'animale e briglie
    Briglie,
}

/// Il posto di guida di ogni skin.
pub fn seat(skin: &str) -> Seat {
    match skin {
        "mono" | "kart" => Seat::Muso,
        "gabbiano" | "atos" | "taxi" | "furgone" | "trattore" | "motocarro" | "spazzaneve" => Seat::Volante,
        "moto" => Seat::Moto,
        "bici" | "monopattino" => Seat::Campanello,
        "razzo" | "aereo" | "ufo" => Seat::Comandi,
        "carrello" => Seat::Maniglia,
        "sedia" => Seat::Braccioli,
        "vasca" => Seat::Vasca,
        _ => Seat::Briglie,
    }
}

/// Quanto si è avanzati dopo `u` secondi (fermi fino al via, poi in accelerazione).
pub fn advance(u: f64) -> f64 {
    let a = (u - GO).max(0.0);
    170.0 * a * a
}

/// Gli occhi del pilota nel modello (davanti al centro della testa) e il raggio della testa;
/// senza pilota, in cima al mezzo poco dietro il centro.
pub fn eye_of(prims: &[Prim]) -> (V3, f64) {
    let hs: Vec<&Prim> = prims.iter().filter(|p| p.g == Some(G_TESTA)).collect();
    if hs.is_empty() {
        let top = prims.iter().map(|p| p.c[2] + p.r[2]).fold(0.0f64, f64::max);
        return ([-4.0, 0.0, top + 2.0], 3.0);
    }
    let n = hs.len() as f64;
    let c = [0, 1, 2].map(|k| hs.iter().map(|p| p.c[k]).sum::<f64>() / n);
    let r = hs.iter().map(|p| p.r[0].max(p.r[2])).fold(0.0f64, f64::max).max(1.0);
    ([c[0] + r * 0.55, c[1], c[2] + r * 0.1], r)
}

/// Le forme del mezzo come le vede chi guida: senza la sua testa, il busto e quello che sta
/// attaccato alla testa (visiera, occhiali, cappello). In sella gli occhi vanno un po' indietro
/// e in su, perché manubrio e mani entrino nel quadro stretto del telefono; appesi sotto l'UFO
/// si guarda dal centro del raggio, con gli anelli di luce tutt'intorno.
pub fn cockpit_prims(prims: Vec<Prim>, skin: &str) -> (Vec<Prim>, V3) {
    let hs: Vec<V3> = prims.iter().filter(|p| p.g == Some(G_TESTA)).map(|p| p.c).collect();
    let (mut eye, r) = eye_of(&prims);
    // a piedi («Stile Carletto») come in sella: un passo indietro, così le mani che pompano
    // entrano dagli angoli
    if seat(skin) == Seat::Moto || skin == "carletto" {
        eye = [eye[0] - r * 1.6, eye[1], eye[2] + r * 0.3];
    } else if skin == "ufo" {
        // il pilota galleggia nel raggio: la vista ondeggia, ma meno del corpo
        let (media, _) = galleggio();
        eye = [2.0, 0.0, media + (eye[2] - media) * 0.35];
    }
    let near = |c: V3| {
        hs.iter().any(|h| ((c[0] - h[0]).powi(2) + (c[1] - h[1]).powi(2) + (c[2] - h[2]).powi(2)).sqrt() < r * 1.6)
    };
    let keep = prims
        .into_iter()
        .filter(|p| p.g != Some(G_BUSTO) && !crate::models::abiti::sulla_testa(p) && !near(p.c))
        .collect();
    (keep, eye)
}

/// Altezza media e più bassa degli occhi del pilota appeso sotto l'UFO, nei suoi 8 fotogrammi
/// (già smorzata come la vista).
fn galleggio() -> (f64, f64) {
    static G: std::sync::OnceLock<(f64, f64)> = std::sync::OnceLock::new();
    *G.get_or_init(|| {
        let Some(m) = crate::models::model("ufo") else { return (20.0, 20.0) };
        let zs: Vec<f64> = (0..8).map(|f| eye_of(&m(0x808080, f, 0)).0[2]).collect();
        let media = zs.iter().sum::<f64>() / 8.0;
        let basso = zs.iter().copied().fold(f64::MAX, f64::min);
        (media, media + (basso - media) * 0.35)
    })
}

/// Dove sta chi guida: altezza degli occhi (unità della pista, come i modelli) e di quanto
/// guarda in giù (radianti) per vedere la punta del proprio mezzo; in su (negativo) se il mezzo
/// gli sta sopra (il pilota risucchiato dall'UFO).
pub fn posto(skin: &str) -> (f64, f64) {
    let Some(m) = crate::models::model(skin).or_else(|| crate::models::model("mono")) else {
        return (12.0, 0.3);
    };
    let (prims, mut eye) = cockpit_prims(m(0x808080, 0, 0), skin);
    if skin == "ufo" {
        // la lente si calcola dal punto più basso del galleggio: il disco resta sempre nel quadro
        eye[2] = galleggio().1;
    }
    // la punta: la forma che arriva più avanti, sotto gli occhi e non per terra
    let mut fr: Option<(f64, f64)> = None;
    for p in &prims {
        let (x, z) = (p.c[0] + p.r[0] * 0.7, p.c[2] + p.r[2] * 0.7);
        let sotto = skin != "ufo" && z < eye[2] - 1.0 && z > 0.15 * eye[2];
        if sotto && x > eye[0] + 2.0 && fr.is_none_or(|f| x > f.0) {
            fr = Some((x, z));
        }
    }
    // in sella le mani stanno più in basso della punta: si guarda fin lì (le forme ai lati,
    // davanti agli occhi, con l'angolo più ripido)
    if seat(skin) == Seat::Moto {
        let giu = prims
            .iter()
            .filter(|p| p.c[1].abs() > 2.0 && p.c[0] > eye[0] + 2.0 && p.c[2] < eye[2] - 1.0)
            .map(|p| (eye[2] - p.c[2] + p.r[2]).atan2(p.c[0] - eye[0]))
            .fold(None, |m: Option<f64>, a| Some(m.map_or(a, |m| m.max(a))));
        if let Some(g) = giu {
            return (eye[2], g);
        }
    }
    if let Some((x, z)) = fr {
        return (eye[2], (eye[2] - z).atan2(x - eye[0]));
    }
    // niente sotto (il pilota appeso sotto l'UFO): il bordo davanti della forma più larga che
    // sta sopra (il disco)
    let su = prims
        .iter()
        .filter(|p| p.c[2] > eye[2] + 1.0 && p.c[0] + p.r[0] > eye[0] + 2.0)
        .max_by(|a, b| a.r[0].total_cmp(&b.r[0]))
        .map(|p| (p.c[0] + p.r[0], p.c[2]));
    (eye[2], su.map_or(0.5, |(x, z)| (eye[2] - z).atan2(x - eye[0])))
}

/// La cinepresa dagli occhi del pilota di `skin` a (x, y), verso `h`; `foot` = pixel coperti in
/// basso. La lente si adatta al quadro: orizzonte al 46% dell'altezza visibile sul telefono in
/// verticale, al 30% sullo schermo largo; si guarda in giù quanto basta perché la punta del
/// mezzo stia nel quadro, senza mai perdere l'orizzonte.
#[allow(clippy::too_many_arguments)]
pub fn camera(x: f64, y: f64, h: f64, skin: &str, w: usize, hh: usize, foot: f64) -> Camera {
    let (eye, giu) = posto(skin);
    let vis = (hh as f64 - foot).max(1.0);
    let alto = (w as f64) < vis;
    let mut f = (w as f64 * if alto { 0.9 } else { 0.55 }).min(vis);
    let cy = vis
        * if giu < 0.0 {
            0.62
        } else if alto {
            0.46
        } else {
            0.30
        };
    if giu < 0.0 {
        // appeso sotto il mezzo si guarda dritto, con la lente larga quanto basta perché il
        // bordo di sopra entri nel 15% più alto
        f = f.min((cy - vis * 0.15) / (-giu).tan().max(0.1)).max(w as f64 * 0.3);
    }
    // la punta all'85% dell'altezza visibile (o, se sta sopra, al 15%); l'orizzonte resta tra
    // l'8% e il 75%
    let p = if giu >= 0.0 { (giu - ((vis * 0.85 - cy) / f).atan()).max(0.0) } else { 0.0 };
    let p = p.clamp(-((vis * 0.75 - cy) / f).max(0.0).atan(), ((cy - vis * 0.08) / f).max(0.0).atan());
    let sh = Some((0.0, cy - hh as f64 * 0.5));
    let (c, s) = (p.cos(), p.sin());
    Camera::new(x + h.cos() * c, y + h.sin() * c, eye - s, h, 1.0, f, w, hh, std::f64::consts::PI, p, 0.0, sh)
}

/// Il mezzo visto da dentro, già disegnato per ogni fotogramma (si rifà solo se cambia il
/// mezzo, il colore, il quadro o la luce).
/// Cosa decide il disegno del mezzo visto da dentro: mezzo, colore, quadro, lente e luce.
type CockpitKey = (String, u32, u64, usize, usize, u64, u64, u64, u8);

#[derive(Default)]
pub struct Cockpit {
    key: Option<CockpitKey>,
    frames: Vec<Option<Sprite>>,
    /// la posa in lavorazione: quale, quante righe sono fatte, e l'ultima buona
    fetta: Option<(usize, usize, Sprite)>,
    ultima: usize,
}

/// Righe di quadro disegnate per volta quando si fa una posa un po' alla volta.
const FETTA: usize = 28;

impl Cockpit {
    /// Come [`Cockpit::sprite`], ma senza mai fermarsi a disegnare una posa intera (30-45 ms): se
    /// manca se ne fa una striscia per quadro, e intanto resta l'ultima posa pronta.
    #[allow(clippy::too_many_arguments)]
    fn a_fette(&mut self, skin: &str, col: u32, v: u64, f: u32, cam: &Camera, sky: Sky) -> Option<&Sprite> {
        let i = (f % 8) as usize;
        let altra = self.key.as_ref().is_none_or(|k| {
            (k.0.as_str(), k.1, k.2, k.3, k.4, k.5, k.6, k.7, k.8)
                != (skin, col, v, cam.w, cam.h, cam.f.to_bits(), cam.cx.to_bits(), cam.cy.to_bits(), sky as u8)
        });
        if altra || self.frames.iter().all(|f| f.is_none()) {
            // la prima posa serve subito
            (self.fetta, self.ultima) = (None, i);
            return self.sprite(skin, col, v, f, cam, sky);
        }
        if self.frames[i].is_some() {
            self.ultima = i;
        }
        if self.fetta.is_none() {
            if let Some(n) = (0..8).map(|k| (i + k) % 8).find(|k| self.frames[*k].is_none()) {
                let n_px = cam.w * cam.h;
                self.fetta =
                    Some((n, 0, Sprite { w: cam.w, h: cam.h, ox: 0, oy: 0, px: vec![0; n_px], up: vec![0; n_px] }));
            }
        }
        if let Some((n, y, mut sp)) = self.fetta.take() {
            let m = crate::models::model(skin).or_else(|| crate::models::model("mono"))?;
            let (_, eye) = cockpit_prims(m(col, n as u32, 0), skin);
            let (prims, _) = cockpit_prims(m(col, n as u32, v), skin);
            let fw = [(1.0 - cam.f3[2] * cam.f3[2]).max(0.0).sqrt(), 0.0, cam.f3[2]];
            // due righe in più sopra e sotto, per i contorni (pari: la trama non si sposta)
            let y1 = (y + FETTA).min(cam.h);
            let (a, b) = (y.saturating_sub(2), (y1 + 2).min(cam.h));
            let r = render_view(&prims, eye, fw, cam.f, cam.cx, cam.cy - a as f64, cam.w, b - a, 0.8, sky);
            sp.px[y * cam.w..y1 * cam.w].copy_from_slice(&r.px[(y - a) * cam.w..(y1 - a) * cam.w]);
            if y1 == cam.h {
                self.frames[n] = Some(sp);
            } else {
                self.fetta = Some((n, y1, sp));
            }
        }
        self.frames[self.ultima].as_ref()
    }

    #[allow(clippy::too_many_arguments)]
    fn sprite(&mut self, skin: &str, col: u32, v: u64, f: u32, cam: &Camera, sky: Sky) -> Option<&Sprite> {
        let k =
            (skin.to_string(), col, v, cam.w, cam.h, cam.f.to_bits(), cam.cx.to_bits(), cam.cy.to_bits(), sky as u8);
        if self.key.as_ref() != Some(&k) {
            self.key = Some(k);
            self.frames = vec![None; 8];
        }
        let i = (f % 8) as usize;
        if self.frames[i].is_none() {
            let m = crate::models::model(skin).or_else(|| crate::models::model("mono"))?;
            // gli occhi sono quelli del pilota di serie: un cappello non sposta la vista
            let (_, eye) = cockpit_prims(m(col, f % 8, 0), skin);
            let (prims, _) = cockpit_prims(m(col, f % 8, v), skin);
            // la stessa inclinazione della cinepresa della scena
            let fw = [(1.0 - cam.f3[2] * cam.f3[2]).max(0.0).sqrt(), 0.0, cam.f3[2]];
            self.frames[i] = Some(render_view(&prims, eye, fw, cam.f, cam.cx, cam.cy, cam.w, cam.h, 0.8, sky));
        }
        self.frames[i].as_ref()
    }
}

/// Il mezzo visto da dentro, il semaforo e il «VIA!» sopra la scena, dopo `u` secondi; `cam` è
/// la cinepresa della scena (stessa lente), `t` il tempo per le andature.
#[allow(clippy::too_many_arguments)]
pub fn overlay(fr: &mut Frame, ck: &mut Cockpit, skin: &str, col: u32, v: u64, u: f64, t: f64, cam: &Camera, sky: Sky) {
    let (w, h) = (fr.w as i64, fr.h as i64);
    if w < 8 || h < 8 || cam.w != fr.w || cam.h != fr.h {
        return;
    }
    let k = ((w as f64 / 210.0).round() as i64).max(1);
    let on = u > 0.55;
    let st = seat(skin);
    // il motore acceso fa tremare tutto; gli animali invece si muovono al passo
    // appesi nel raggio dell'UFO non trema niente: si galleggia, sempre
    let sospeso = skin == "ufo";
    let shake = match st {
        Seat::Briglie => 0,
        _ if sospeso => 0,
        Seat::Campanello | Seat::Maniglia | Seat::Braccioli | Seat::Vasca => 0,
        _ if on && u < GO + 0.6 => [0, 1, 0, -1][((u * 22.0) as usize) % 4] * k,
        _ => 0,
    };
    // fermi fino al via (gli animali respirano), poi ruote e zampe al loro passo
    let fps = crate::models::cadence(skin);
    let f = if sospeso {
        ((t * fps) as i64).rem_euclid(8) as u32
    } else if st == Seat::Briglie {
        ((t * fps * if u < GO { 0.25 } else { 1.0 }) as i64).rem_euclid(8) as u32
    } else if u < GO {
        0
    } else {
        ((t * fps) as i64).rem_euclid(8) as u32
    };
    if let Some(sp) = ck.sprite(skin, col, v, f, cam, sky) {
        fr.sprite(sp, 0, shake, 1.0);
    }
    if sospeso {
        beam(fr);
    }
    lights(fr, k, u);
}

/// Il mezzo visto da dentro mentre corre, senza semaforo (per la strada vera).
#[allow(clippy::too_many_arguments)]
pub fn abitacolo(fr: &mut Frame, ck: &mut Cockpit, skin: &str, col: u32, v: u64, t: f64, cam: &Camera, sky: Sky) {
    if fr.w < 8 || fr.h < 8 || cam.w != fr.w || cam.h != fr.h {
        return;
    }
    let f = ((t * crate::models::cadence(skin)) as i64).rem_euclid(8) as u32;
    if let Some(sp) = ck.a_fette(skin, col, v, f, cam, sky) {
        fr.sprite(sp, 0, 0, 1.0);
    }
    if skin == "ufo" {
        beam(fr);
    }
}

/// La luce del raggio traente su tutto il quadro: più forte in alto, verso il disco, e al
/// centro del cono.
fn beam(fr: &mut Frame) {
    let (w, h) = (fr.w, fr.h);
    for y in 0..h {
        let v = 1.0 - y as f64 / h as f64;
        for x in 0..w {
            let c = 1.0 - ((x as f64 + 0.5) / w as f64 - 0.5).abs() * 2.0;
            let a = 0.08 + 0.14 * v * v + 0.06 * c * v;
            let i = y * w + x;
            fr.px[i] = crate::canvas::blend(fr.px[i], rgb(0x8cf5b8), a);
        }
    }
}

/// Dissolvenza a pixel: `a` = parte coperta di nero (0..1), a trama ordinata.
pub fn dither(fr: &mut Frame, a: f64) {
    const B4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
    if a <= 0.0 {
        return;
    }
    let n = (a.min(1.0) * 16.0).round() as u8;
    let (w, h) = (fr.w, fr.h);
    // a blocchi di 2 pixel: si vede la trama anche sul telefono
    for y in 0..h {
        for x in 0..w {
            if B4[(y / 2) % 4][(x / 2) % 4] < n {
                fr.px[y * w + x] = rgb(0x05060a);
            }
        }
    }
}

/// Il semaforo in alto: cinque rosse, poi «VIA!».
fn lights(fr: &mut Frame, k: i64, u: f64) {
    let w = fr.w as i64;
    let n = if u < 0.8 { 0 } else { (((u - 0.8) / 0.3) as i64 + 1).min(5) };
    if u < GO {
        let (bw, x0) = (5 * 11 * k + 3 * k, w / 2 - (5 * 11 * k + 3 * k) / 2);
        fr.rect(x0, 3 * k, bw, 12 * k, rgb(0x1b1f27));
        for i in 0..5 {
            let x = x0 + 2 * k + i * 11 * k;
            fr.rect(x, 5 * k, 9 * k, 8 * k, rgb(0x0d0f14));
            let lit = i < n;
            fr.rect(x + k, 6 * k, 7 * k, 6 * k, rgb(if lit { 0xff3b30 } else { 0x3a1414 }));
            if lit {
                fr.rect(x + 2 * k, 7 * k, 2 * k, 2 * k, rgb(0xff9a8a));
            }
        }
    } else if u < GO + 0.8 {
        let sc = 4 * k;
        let tw = text_w("VIA!", sc);
        let y = 10 * k + round(((u - GO) * 30.0).min(4.0)) as i64 * k;
        fr.text("VIA!", w / 2 - tw / 2 + k, y + k, rgb(0x0d0f14), sc);
        fr.text("VIA!", w / 2 - tw / 2, y, rgb(0x4cd37b), sc);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ogni_skin_ha_un_posto() {
        let mut ck = Cockpit::default();
        for s in crate::models::SKINS {
            let _ = seat(s);
            let (e, giu) = posto(s);
            assert!((8.0..60.0).contains(&e), "{s}: occhi a {e}");
            assert!((-1.5..1.5).contains(&giu), "{s}: punta a {giu}");
            for (w, h) in [(0, 0), (1, 1), (8, 8), (37, 61), (64, 40)] {
                let mut fr = Frame::new(w, h);
                let cam = camera(0.0, 0.0, 0.0, s, w, h, (h / 3) as f64);
                for u in [0.0, 1.6, GO + 0.3, DUR] {
                    overlay(&mut fr, &mut ck, s, 0xe53935, 0, u, u, &cam, Sky::Day);
                    dither(&mut fr, u / DUR);
                }
            }
        }
        assert_eq!(seat("mucca"), Seat::Briglie);
        assert_eq!(seat("taxi"), Seat::Volante);
    }

    #[test]
    fn senza_la_propria_testa() {
        let m = crate::models::model("moto").unwrap();
        let all = m(0xe53935, 0, 0);
        let (keep, eye) = cockpit_prims(all.clone(), "moto");
        assert!(keep.len() < all.len());
        assert!(keep.iter().all(|p| p.g != Some(G_TESTA) && p.g != Some(G_BUSTO)));
        // gli occhi stanno in alto, davanti al casco
        assert!(eye[2] > 20.0, "{eye:?}");
    }

    #[test]
    fn fermi_fino_al_via() {
        assert_eq!(advance(GO - 0.01), 0.0);
        assert!(advance(GO + 1.0) > 100.0);
    }
}

#[cfg(test)]
mod prova_fette {
    use super::*;

    /// La posa fatta a strisce è identica a quella fatta intera.
    #[test]
    fn a_fette_come_intera() {
        let cam = camera(0.0, 0.0, 0.3, "kart", 120, 144, 0.0);
        let (mut a, mut b) = (Cockpit::default(), Cockpit::default());
        for _ in 0..80 {
            a.a_fette("kart", 0xe0453a, 0, 0, &cam, Sky::Day);
        }
        for f in 0..8 {
            let intera = b.sprite("kart", 0xe0453a, 0, f, &cam, Sky::Day).unwrap().px.clone();
            assert_eq!(a.frames[f as usize].as_ref().unwrap().px, intera, "posa {f}");
        }
    }
}
