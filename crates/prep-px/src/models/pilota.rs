//! Il pilota come modello a sé, uguale su tutti i mezzi: pelle, capelli, tuta, guanti e casco sono
//! parametri, così l'armadietto potrà cambiarli senza toccare i veicoli. Quattro pose: seduto al
//! volante (dentro le auto, a viso scoperto dietro i vetri), in sella (`rider`), in caduta libera
//! (sotto l'UFO, nel raggio traente) e di corsa a piedi («Stile Carletto»).

use super::*;

/// L'aspetto del pilota. Per ora c'è solo quello di base; l'armadietto lo renderà personale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pilota {
    pub pelle: u32,
    pub capelli: u32,
    pub tuta: u32,
    pub guanti: u32,
    /// colore del casco; `None` a viso scoperto
    pub casco: Option<u32>,
}

impl Default for Pilota {
    fn default() -> Self {
        Pilota { pelle: 0xe0ac85, capelli: 0x3a2a1e, tuta: 0x3a4252, guanti: 0x2a2b30, casco: None }
    }
}

impl Pilota {
    /// Lo stesso pilota col casco del colore dato.
    pub fn col_casco(self, c: u32) -> Pilota {
        Pilota { casco: Some(c), ..self }
    }
}

/// Gruppi delle forme del pilota: la prima persona li riconosce e toglie testa e busto.
pub const G_TESTA: i32 = 61;
pub const G_BUSTO: i32 = 60;

/// La testa vista di fronte lungo +x: viso, occhi, capelli; o il casco con la visiera.
pub(crate) fn testa(P: &mut Vec<Prim>, c: V3, r: f64, pil: &Pilota) {
    if let Some(k) = pil.casco {
        P.push(helm(c, pal(k), r * 1.25).g(G_TESTA));
        return;
    }
    let SK = pal(pil.pelle);
    let HR = pal(pil.capelli);
    P.push(e(c, [r, r * 0.9, r * 1.05], SK).g(G_TESTA).dec(move |L, _| {
        // occhi e bocca sul davanti
        if L[0] > r * 0.7 && abs(abs(L[1]) - r * 0.36) < r * 0.16 && abs(L[2] - r * 0.12) < r * 0.2 {
            return Some(Pal::one(0x241a12));
        }
        (L[0] > r * 0.8 && abs(L[1]) < r * 0.25 && abs(L[2] + r * 0.45) < r * 0.08).then_some(Pal::one(0x8a3b2a))
    }));
    // capelli: calotta sopra e dietro, il viso resta scoperto
    P.push(
        e(add(c, [-r * 0.2, 0.0, r * 0.25]), [r * 1.02, r * 0.98, r * 0.92], HR)
            .g(G_TESTA)
            .cut(move |L, _| L[0] > r * 0.15 && L[2] < r * 0.35),
    );
}

/// Seduto al volante: bacino `hip`, centro del volante `ruota` (davanti, più in alto). Busto, testa
/// a viso scoperto (o col casco), braccia fino al volante, mani sui lati del volante.
pub(crate) fn al_volante(P: &mut Vec<Prim>, hip: V3, ruota: V3, pil: &Pilota) {
    let TU = pal(pil.tuta);
    let GU = pal(pil.guanti);
    let sh = add(hip, [-1.0, 0.0, 7.6]);
    P.push(cap(hip, sh, 2.7, TU).g(G_BUSTO));
    testa(P, add(sh, [0.7, 0.0, 3.4]), 2.4, pil);
    // volante: corona scura con il piantone verso il cruscotto
    P.push(cy(ruota, 2.3, 0.35, KB).ax(rot_z(PI / 2.0)));
    P.push(cap(ruota, add(ruota, [3.5, 0.0, -1.6]), 0.45, KB));
    for sg in [-1.0, 1.0] {
        let s0 = add(sh, [0.2, 2.4 * sg, -0.8]);
        let mano = add(ruota, [-0.4, 1.9 * sg, 0.5]);
        let gomito = add(mul(add(s0, mano), 0.5), [-0.6, 0.9 * sg, -1.6]);
        P.push(cap(s0, gomito, 1.0, TU));
        P.push(cap(gomito, mano, 0.9, TU));
        P.push(e(mano, [0.95, 0.95, 0.95], GU));
    }
}

/// L'interno scuro di un abitacolo coi vetri trasparenti: pavimento da `x0` a `x1` alla quota `z`,
/// largo `hw` per lato, cruscotto davanti, schienale dietro il pilota e, se `muro`, la parete di
/// fondo (nei furgoni, dove dietro c'è il cassone).
pub(crate) fn interno(P: &mut Vec<Prim>, x0: f64, x1: f64, z: f64, hw: f64, hip: V3, muro: bool) {
    const INT: Pal = p3(0x5e5a54, 0x3c3832, 0x221f1b);
    P.push(b([(x0 + x1) / 2.0, 0.0, z], [(x1 - x0) / 2.0, hw, 0.4], INT));
    // il cruscotto: basso, più stretto e un po' indietro, sotto il parabrezza (prima sporgeva
    // dal vetro inclinato)
    P.push(b([x1 - 3.2, 0.0, z + 1.2], [1.4, hw * 0.78, 1.0], INT));
    for y in [hip[1], -hip[1]] {
        P.push(cap(add([hip[0], y, hip[2]], [-2.6, 0.0, 0.5]), add([hip[0], y, hip[2]], [-3.6, 0.0, 9.0]), 2.0, INT));
    }
    if muro {
        P.push(b([x0 + 0.4, 0.0, z + 6.0], [0.4, hw, 6.0], INT));
    }
}

/// In caduta libera a pancia in giù, braccia e gambe aperte che si agitano; `c` è il centro del
/// busto, `q` la fase dell'animazione (0..1).
pub(crate) fn in_caduta(P: &mut Vec<Prim>, c: V3, q: f64, pil: &Pilota) {
    let TU = pal(pil.tuta);
    let GU = pal(pil.guanti);
    let w = sin(q * TAU);
    let w2 = sin(q * TAU + 1.7);
    let a = add(c, [3.6, 0.0, 0.0]);
    let z = add(c, [-3.6, 0.0, 0.0]);
    P.push(cap(z, a, 2.7, TU).g(G_BUSTO));
    testa(P, add(a, [3.2, 0.0, 0.9]), 2.4, pil);
    for sg in [-1.0, 1.0] {
        // braccia aperte in avanti e in alto, si agitano
        let s0 = add(a, [0.0, 2.4 * sg, 0.4]);
        let gomito = add(s0, [1.8, 3.4 * sg, 1.4 + w * 0.8 * sg]);
        let mano = add(gomito, [2.4, 2.0 * sg, 1.8 - w * 1.2 * sg]);
        P.push(cap(s0, gomito, 1.0, TU));
        P.push(cap(gomito, mano, 0.9, TU));
        P.push(e(mano, [0.95, 0.95, 0.95], GU));
        // gambe divaricate indietro, ginocchia piegate
        let h0 = add(z, [0.0, 1.6 * sg, -0.2]);
        let gin = add(h0, [-3.6, 2.2 * sg, 0.6 + w2 * 0.6 * sg]);
        let piede = add(gin, [-3.4, 1.2 * sg, 2.4 - w2 * 1.0 * sg]);
        P.push(cap(h0, gin, 1.4, TU));
        P.push(cap(gin, piede, 1.2, TU));
        P.push(e(add(piede, [-0.4, 0.0, 0.4]), [1.1, 0.9, 1.6], BK));
    }
}

/// Di corsa a piedi, a scatto pieno con l'andatura di Carletto (busto in avanti, ginocchia alte,
/// braccia che pompano): `q` 0..1 è il punto del passo, `c` il colore del mezzo, che fa da riga
/// sulla tuta. Alla grandezza dei mezzi, non dei piloti seduti.
pub(crate) fn di_corsa(P: &mut Vec<Prim>, q: f64, c: u32, pil: &Pilota) {
    let TU = pal(pil.tuta);
    let TS = p3(shade(TU.c[0], 0.9), TU.c[1], TU.c[2]);
    let GU = pal(pil.guanti);
    let SK = pal(pil.pelle);
    let RG = pal(c);
    let bob = abs(cos(q * TAU)) * 2.2;
    let hip = [0.0, 0.0, 21.0 + bob];
    let lean = 0.42;
    let sh = add(hip, [sin(lean) * 15.0, 0.0, cos(lean) * 15.0]);
    let gamba = |P: &mut Vec<Prim>, ph: f64, sg: f64, LP: Pal| {
        let a = ph * TAU;
        let th = 1.2 * sin(a);
        let kb = 0.3 + 2.1 * max(0.0, sin(a - 1.25));
        let hp = add(hip, [0.0, 2.8 * sg, 0.0]);
        let k = add(hp, [sin(th) * 11.0, 0.0, -cos(th) * 11.0]);
        let t2 = th - kb;
        let an = add(k, [sin(t2) * 11.0, 0.0, -cos(t2) * 11.0]);
        P.push(cap(hp, k, 2.6, LP));
        P.push(cap(k, an, 2.1, LP));
        // stivaletti da pilota, del colore dei guanti
        P.push(e(add(an, [1.6, 0.0, -0.4]), [2.9, 1.7, 1.4], GU));
    };
    let braccio = |P: &mut Vec<Prim>, ph: f64, sg: f64, AP: Pal| {
        let a = -1.3 * sin(ph * TAU);
        let s0 = add(sh, [0.0, 4.2 * sg, -1.2]);
        let el = add(s0, [sin(a) * 7.0, 0.0, -cos(a) * 7.0]);
        let b_ = a + 1.7;
        let hd = add(el, [sin(b_) * 6.0, 0.0, -cos(b_) * 6.0]);
        P.push(cap(s0, el, 1.8, AP));
        P.push(cap(el, hd, 1.5, AP));
        P.push(e(hd, [1.6, 1.4, 1.6], GU));
    };
    gamba(P, q + 0.5, 1.0, TS);
    braccio(P, q, 1.0, TS);
    P.push(e(hip, [4.6, 4.4, 3.8], TU).g(G_BUSTO));
    // busto con la riga del colore del mezzo sul petto e sulla schiena
    P.push(cap(hip, sh, 4.3, TU).g(G_BUSTO).dec(move |L, _| (abs(L[1]) < 1.3).then_some(RG)));
    // collo e testa a viso scoperto (il casco resta sul mezzo)
    let Hd = add(sh, [3.4, 0.0, 5.4]);
    P.push(cap(add(sh, [0.8, 0.0, 1.0]), add(Hd, [-0.8, 0.0, -2.4]), 1.6, SK).g(G_BUSTO));
    testa(P, Hd, 3.5, &Pilota { casco: None, ..*pil });
    gamba(P, q, -1.0, TU);
    braccio(P, q + 0.5, -1.0, TU);
    // la polvere sollevata dai piedi
    for i in 0..3 {
        let k_ = modp(q * 2.0 + i as f64 / 3.0, 1.0);
        P.push(e(
            [-6.0 - k_ * 14.0, -2.0 + i as f64 * 2.0, 1.0 + sin(k_ * PI) * 3.0],
            [1.4 + k_ * 1.5, 1.4 + k_ * 1.5, 1.0 + k_],
            p3(0xe8dcc8, 0xc9b79a, 0x8a7a60),
        ));
    }
}
