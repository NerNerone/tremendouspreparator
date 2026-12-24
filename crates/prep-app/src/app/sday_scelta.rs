//! Study day: il foglio dove chi ha vinto sceglie giorno e strada. I posti si cercano nell'elenco
//! che sta nell'app; la strada si prepara in sottofondo ([`crate::strade`]) e, scelta, parte agli
//! altri come le foto.

use super::sday::{chiave, km, lunedi};
use super::strada::{Percorso, Via};
use super::*;
use chrono::Datelike;
use prep_core::strade::{luoghi, Errore, Posto};
use prep_core::studyday;
use prep_px::strada::carta::Carta;
use slint::{Rgba8Pixel, SharedPixelBuffer};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

static LUOGHI: &[u8] = include_bytes!("../../assets/strade/luoghi.z");
/// L'anteprima della mappa, in pixel suoi.
const MAPPA: (usize, usize) = (260, 156);

#[derive(Default)]
pub(super) struct Scelta {
    elenco: String,
    /// il campo in cui si scrive (0 partenza, 1 arrivo) e quello che si è trovato
    campo: usize,
    trovati: Vec<(String, Posto)>,
    posti: [Option<Posto>; 2],
    /// il lavoro in corso: si ferma chiudendo il foglio
    stop: Arc<AtomicBool>,
    pronta: Option<(String, Vec<Vec<u8>>)>,
}

/// La strada pronta da mostrare.
struct Pronta {
    parti: Vec<Vec<u8>>,
    a: String,
    testo: String,
    mappa: SharedPixelBuffer<Rgba8Pixel>,
}

pub(super) fn durata(sec: f64) -> String {
    let m = (sec / 60.0).round() as u64;
    match (m / 60, m % 60) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

/// Dal file alla schermata: controllato come se venisse da un altro telefono, compresso e disegnato.
fn pronta(json: &[u8]) -> Result<Pronta, &'static str> {
    const LUNGA: &str = "Strada troppo lunga: scegli due posti più vicini";
    let parti = studyday::pack(json).ok_or(LUNGA)?;
    let via = Via::apri("", json).ok_or("Non sono riuscito a preparare la strada")?;
    let p = Percorso::nuovo(&via, false, super::pixel::sky_now());
    let (w, h) = MAPPA;
    let mut fr = prep_px::canvas::Frame::new(w, h);
    Carta::new(&p.st, w, h).disegna(&p.st, &mut fr, &mut Default::default(), &[], 0.0);
    let mut mappa = SharedPixelBuffer::<Rgba8Pixel>::new(w as u32, h as u32);
    for (d, s) in mappa.make_mut_slice().iter_mut().zip(&fr.px) {
        let [r, g, b, _] = s.to_le_bytes();
        *d = Rgba8Pixel { r, g, b, a: 255 };
    }
    let t = &via.tract;
    let sec = via.road.secs();
    let testo = format!(
        "{} → {} · {}\nArrivi in {}, {} in concentrazione",
        t.da,
        t.a,
        km(f64::from(t.m)),
        durata(sec / 1.5),
        durata(sec / 3.5)
    );
    Ok(Pronta { parti, a: t.a.clone(), testo, mappa })
}

impl Ctrl {
    pub(super) fn sday_apri_scelta(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        if self.sday.scelta.elenco.is_empty() {
            self.sday.scelta.elenco = luoghi::apri(LUOGHI).unwrap_or_default();
        }
        let s = &mut self.sday.scelta;
        (s.posti, s.pronta) = Default::default();
        s.trovati.clear();
        st.set_sday_da("".into());
        st.set_sday_a("".into());
        st.set_sday_da_ok(false);
        st.set_sday_a_ok(false);
        st.set_sday_msg("".into());
        st.set_sday_posti(model(vec![]));
        // tutta la settimana; i giorni passati si vedono spenti
        let oggi = Local::now().date_naive();
        let fra = studyday::scelta_fra(oggi.weekday().num_days_from_monday() as usize, self.sday.nuovi);
        const NOMI: [&str; 7] = ["Lun", "Mar", "Mer", "Gio", "Ven", "Sab", "Dom"];
        let g = studyday::giorni(lunedi(oggi));
        st.set_sday_giorni(model(NOMI.iter().zip(g).map(|(n, d)| ss(format!("{n}\n{}", d.day()))).collect()));
        st.set_sday_primo(fra.0 as i32);
        st.set_sday_ultimo(fra.1 as i32);
        st.set_sday_vecchi(!self.sday.nuovi);
        let (quanti, nomi, meglio) = self.sday_scelta_chi(fra);
        st.set_sday_possono(model(quanti.map(ss).to_vec()));
        st.set_sday_elenco(model(nomi.map(ss).to_vec()));
        st.set_sday_giorno(meglio as i32);
        st.set_sday_step(0);
        st.set_sday_open(true);
    }

    /// Dopo il podio della settimana il foglio esce da solo, una volta.
    pub(super) fn sday_offri(&mut self) {
        let ui = self.ui();
        let week = chiave(lunedi(Local::now().date_naive()));
        let ora = self.sday.tocca && self.sday_acceso() && !ui.global::<AppState>().get_news_visible();
        if ora && self.sday_offerto(&week) {
            self.sday_apri_scelta();
        }
    }

    /// Si scrive nel campo `campo`; −1 = «Cambia posti».
    pub(super) fn sday_scrivi(&mut self, campo: i32, testo: &str) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        if campo < 0 {
            self.sday.scelta.pronta = None;
            st.set_sday_map(Default::default());
            st.set_sday_msg("".into());
            return st.set_sday_step(0);
        }
        let s = &mut self.sday.scelta;
        s.campo = campo.min(1) as usize;
        s.posti[s.campo] = None;
        s.trovati = luoghi::cerca(&s.elenco, testo, 5);
        if s.campo == 0 {
            st.set_sday_da_ok(false)
        } else {
            st.set_sday_a_ok(false)
        }
        st.set_sday_campo(campo);
        st.set_sday_msg("".into());
        st.set_sday_posti(model(s.trovati.iter().map(|p| ss(&p.0)).collect::<Vec<_>>()));
    }

    pub(super) fn sday_prendi(&mut self, i: i32) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let s = &mut self.sday.scelta;
        let Some((nome, p)) = usize::try_from(i).ok().and_then(|i| s.trovati.get(i)).cloned() else { return };
        s.posti[s.campo] = Some(p);
        if s.campo == 0 {
            st.set_sday_da(ss(nome));
            st.set_sday_da_ok(true);
        } else {
            st.set_sday_a(ss(nome));
            st.set_sday_a_ok(true);
        }
        s.trovati.clear();
        st.set_sday_posti(model(vec![]));
    }

    pub(super) fn sday_prepara(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let s = &mut self.sday.scelta;
        let [Some(da), Some(a)] = s.posti.clone() else { return };
        s.stop.store(true, Ordering::Relaxed);
        s.stop = Default::default();
        s.pronta = None;
        st.set_sday_step(1);
        st.set_sday_prog(0.0);
        st.set_sday_msg("Cerco la strada".into());
        // un lavoro vecchio che finisce tardi non deve toccare quello nuovo
        let dillo = {
            let stop = s.stop.clone();
            move |q: f64, t: &str| {
                let (stop, t) = (stop.clone(), t.to_string());
                let _ = slint::invoke_from_event_loop(move || {
                    with_ctrl(|c| {
                        if !stop.load(Ordering::Relaxed) {
                            let ui = c.ui();
                            ui.global::<AppState>().set_sday_prog(q as f32);
                            ui.global::<AppState>().set_sday_msg(ss(t));
                        }
                    })
                });
            }
        };
        let stop = s.stop.clone();
        crate::strade::prepara(da, a, s.stop.clone(), dillo, move |r| {
            let r = match r {
                Ok(j) => pronta(&j),
                Err(Errore::Annullato) => return,
                Err(e) => Err(match e {
                    Errore::Traghetto => "Ci vuole il traghetto: scegli due posti sulla stessa terra",
                    Errore::Corta => "Troppo vicini: scegli due posti più lontani",
                    Errore::NonTrovata => "Fra questi due posti non trovo una strada",
                    _ => "Strade non raggiungibili: controlla la rete e riprova",
                }),
            };
            let _ = slint::invoke_from_event_loop(move || {
                if !stop.load(Ordering::Relaxed) {
                    with_ctrl(|c| c.sday_preparata(r));
                }
            });
        });
    }

    /// Prova: come se la strada del file fosse appena stata preparata.
    #[cfg_attr(any(target_os = "android", target_arch = "wasm32"), allow(dead_code))]
    pub(super) fn sday_prova_pronta(&mut self, json: &[u8]) {
        self.sday_preparata(pronta(json));
    }

    fn sday_preparata(&mut self, r: Result<Pronta, &'static str>) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        match r {
            Ok(p) => {
                self.sday.scelta.pronta = Some((p.a, p.parti));
                st.set_sday_map(slint::Image::from_rgba8(p.mappa));
                st.set_sday_msg(ss(p.testo));
                st.set_sday_step(2);
            }
            Err(e) => {
                st.set_sday_msg(e.into());
                st.set_sday_step(3);
            }
        }
    }

    pub(super) fn sday_conferma(&mut self) {
        let ui = self.ui();
        if ui.global::<AppState>().get_sday_step() == 4 {
            return self.sday_rispondi();
        }
        let g = ui.global::<AppState>().get_sday_giorno().clamp(0, 6);
        let oggi = Local::now().date_naive();
        let d = lunedi(oggi) + chrono::Duration::days(g.into());
        // intanto può essere passata la mezzanotte, o essersi fatta viva un'app di prima
        let fra = studyday::scelta_fra(oggi.weekday().num_days_from_monday() as usize, self.sday.nuovi);
        if !(fra.0..=fra.1).contains(&(g as usize)) {
            let st = ui.global::<AppState>();
            st.set_sday_primo(fra.0 as i32);
            st.set_sday_ultimo(fra.1 as i32);
            st.set_sday_vecchi(!self.sday.nuovi);
            st.set_sday_giorno(fra.0.min(fra.1) as i32);
            return self.toast("Quel giorno non si può più: scegline un altro");
        }
        let Some((posto, parti)) = self.sday.scelta.pronta.take() else { return };
        let Some(h) = self.sday_archivia(&parti) else {
            return self.toast("Non riesco a salvare la strada: forse manca spazio");
        };
        let ok = self.sday_scegli(d, &posto, h);
        self.sday_chiudi();
        self.toast(if ok { "Scelta. Ora lo sa tutta la squadra" } else { "Il tempo per scegliere è finito" });
    }

    pub(super) fn sday_chiudi(&mut self) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        if st.get_sday_open() && st.get_sday_step() == 4 {
            self.sday_rimanda();
        }
        let s = &mut self.sday.scelta;
        s.stop.store(true, Ordering::Relaxed);
        *s = Scelta::default();
        st.set_sday_open(false);
        st.set_sday_map(Default::default());
    }
}
