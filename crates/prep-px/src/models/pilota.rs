//! Il pilota come modello a sé, uguale su tutti i mezzi: pelle, capelli, tuta, guanti e casco sono
//! parametri, così l'armadietto potrà cambiarli senza toccare i veicoli. Tre pose: seduto al volante
//! (dentro le auto, a viso scoperto dietro i vetri), in sella (`rider`) e in caduta libera (sotto
//! l'UFO, nel raggio traente).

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
pub(crate) const G_TESTA: i32 = 61;
pub(crate) const G_BUSTO: i32 = 60;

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
    P.push(b([x1 - 1.6, 0.0, z + 1.8], [1.6, hw, 1.6], INT));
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
