//! Study day: la scena di Squadra sulla strada vera. Le posizioni sono quelle della gara (i punti
//! di oggi), portate sulla strada da [`prep_core::studyday::Road`]: qui si disegna e basta.

use super::locker::abiti_v;
use super::pixel::{box_passo, sky_now, Misura, Posa};
use super::*;
use chrono::Datelike;
use prep_core::score::LAP_PTS;
use prep_core::studyday::{Road, Tract};
use prep_px::fx;
use prep_px::griglia::Segui;
use prep_px::intro;
use prep_px::sol::Sky;
use prep_px::strada::carta::Carta;
use prep_px::strada::colori::Stagione;
use prep_px::strada::cruscotto::Cruscotto;
use prep_px::strada::dati::Tratto;
use prep_px::strada::{Mezzo, Modo, Strada};

/// Il tratto della settimana, aperto e pronto.
pub(super) struct Via {
    pub hash: String,
    pub tract: Tract,
    pub road: Road,
    pub tratto: Tratto,
}

impl Via {
    /// Dal file aperto (può venire da un altro telefono: si controlla).
    pub(super) fn apri(hash: &str, json: &[u8]) -> Option<Via> {
        let tract = Tract::open(json)?;
        let tratto = Tratto::da_json(std::str::from_utf8(json).ok()?)?;
        let road = Road::new(&tract.pezzi);
        (road.secs() > 1.0).then(|| Via { hash: hash.into(), tract, road, tratto })
    }

    /// Metri fatti in tutto con `pts` punti, avanti e indietro.
    pub(super) fn fatti(&self, pts: f64) -> f64 {
        let (q, l) = (self.road.spot(pts), f64::from(self.tract.m));
        f64::from(q.trips) * l + if q.back { l - q.s } else { q.s }
    }
}

/// La strada già costruita, nel verso in cui si va.
pub(super) struct Percorso {
    hash: String,
    back: bool,
    pub(super) st: Strada,
    carta: Option<(usize, usize, Sky, Carta)>,
    cr: Cruscotto,
}

pub(super) fn stagione(d: NaiveDate) -> Stagione {
    match d.month() {
        3..=5 => Stagione::Primavera,
        6..=8 => Stagione::Estate,
        9..=11 => Stagione::Autunno,
        _ => Stagione::Inverno,
    }
}

impl Percorso {
    pub(super) fn nuovo(via: &Via, back: bool, sky: Sky) -> Percorso {
        let t = if back { via.tratto.ritorno() } else { via.tratto.clone() };
        let mut st = Strada::new(t, sky, stagione(Local::now().date_naive()));
        st.negozi = 1;
        Percorso { hash: via.hash.clone(), back, st, carta: None, cr: Cruscotto::default() }
    }
}

impl Ctrl {
    pub(super) fn strada_tick(&mut self, via: Rc<Via>, t_start: Instant, fresh: bool, reduce: bool) {
        let ui = self.ui();
        let st = ui.global::<AppState>();
        let sf = ui.window().scale_factor().max(0.5) as f64;
        let cars_m = st.get_cars();
        let dall_alto = st.get_race_overview();
        let targhetta = !st.get_px_full()
            && !dall_alto
            && (!st.get_cam_follow_name().is_empty() || !st.get_race_ghost().is_empty());
        let go = self.px_go.is_some_and(|g| g.elapsed() < Duration::from_secs(3));
        let req = std::mem::take(&mut self.px_intro_req);
        let (cam_other, cars_at, size) = (self.cam_other.clone(), self.cars_at, self.px_size);
        // chi recupera da solo rivede gli amici com'erano quel giorno, dopo altrettanto studio
        let fantasmi: Vec<(String, prep_core::group::Status, f64)> = if self.sday_da_solo() {
            let secs = self.sday_secondi();
            let v = self.sday.fantasmi.iter();
            v.map(|(id, s, t)| (id.clone(), s.clone(), prep_core::studyday::ghost(t, secs))).collect()
        } else {
            vec![]
        };
        let Some(p) = self.px.as_mut() else { return };
        let mi = p.misura(sf, size);
        let Misura { k, aw, ah, foot, .. } = mi;
        p.frame.resize(aw, ah);
        let now = Instant::now();
        let t = if reduce { 1.2 } else { now.duration_since(p.start).as_secs_f64() };
        let dt = p.last.map_or(0.0, |l| now.duration_since(l).as_secs_f64()).min(0.5);
        p.last = Some(now);
        let secs = now.duration_since(p.start).as_secs_f64();
        let dato = cars_at.map_or(secs, |a| {
            a.checked_duration_since(p.start)
                .map_or_else(|| -p.start.duration_since(a).as_secs_f64(), |d| d.as_secs_f64())
        });
        // dove sono: punti di oggi → posto sulla strada
        struct Dato {
            c: crate::CarVM,
            pts: f64,
            molt: f64,
        }
        let mut dati: Vec<Dato> = vec![];
        for c in cars_m.iter() {
            let id = c.id.to_string();
            // dall'alto si vede fin dove è arrivato anche chi adesso è fermo
            if if dall_alto { c.f <= 0.0 && !c.racing } else { c.parked || c.offline } {
                continue;
            }
            let visto = p.cars.contains_key(&id);
            let slot = p.cars.entry(id.clone()).or_insert_with(|| Segui::new(c.f as f64, c.v as f64, dato, secs));
            let f = slot.passo(c.f as f64, c.v as f64, dato, secs);
            box_passo(&mut p.soste, &id, c.pit, visto, now, reduce);
            dati.push(Dato { pts: f * LAP_PTS, molt: c.v as f64 * LAP_PTS, c });
        }
        let vivi: std::collections::HashSet<String> = dati.iter().map(|d| d.c.id.to_string()).collect();
        p.cars.retain(|k, _| vivi.contains(k));
        p.soste_retain(&vivi);
        // chi si segue: chi si è scelto, se no la propria, se no il primo in pista
        let primo = dati
            .iter()
            .position(|d| cam_other.as_deref() == Some(d.c.id.as_str()))
            .or_else(|| dati.iter().position(|d| d.c.me))
            .or(if dati.is_empty() { None } else { Some(0) });
        let q = primo.map(|i| via.road.spot(dati[i].pts)).unwrap_or_else(|| via.road.spot(0.0));
        let back = q.back && !dall_alto;
        let l = f64::from(via.tract.m);
        let sky = sky_now();
        if p.strada.as_ref().is_none_or(|s| s.hash != via.hash || s.back != back) {
            p.strada = Some(Percorso::nuovo(&via, back, sky));
        }
        let Some(s) = p.strada.as_mut() else { return };
        if s.st.sky != sky {
            s.st.cielo(sky);
        }
        p.cache.begin_frame();
        let rgb = |c: slint::Color| (c.red() as u32) << 16 | (c.green() as u32) << 8 | c.blue() as u32;
        let mezzo = |d: &Dato, m: f64, tag: u32, sosta: Option<(f64, Option<f64>)>| {
            let c = &d.c;
            let chute = c.chute && !c.parked;
            Mezzo {
                skin: prep_px::draw::skin_id(&c.skin),
                c: rgb(c.color),
                v: abiti_v(&c.abiti),
                m,
                me: false,
                tag,
                fx: fx::gate(c.fx.max(0) as u32, c.racing, c.parked, chute, c.zap),
                zap: c.zap,
                chute,
                level: c.level as f64,
                plan: c.plan as f64,
                sosta,
                ..Default::default()
            }
        };
        let fantasma = |s: &prep_core::group::Status, m: f64, tag: u32| Mezzo {
            skin: prep_px::draw::skin_id(&s.skin),
            c: s.color & 0xff_ffff,
            v: abiti_v(&s.abiti),
            m,
            tag,
            ..Default::default()
        };
        if dall_alto {
            // «Mappa»: tutta la strada, ognuno coi chilometri fatti, avanti e indietro
            p.was_racing = dati.iter().find(|d| d.c.me).map(|d| d.c.racing);
            if s.carta.as_ref().is_none_or(|(w, h, y, _)| (*w, *h, *y) != (aw, ah, sky)) {
                s.carta = Some((aw, ah, sky, Carta::new(&s.st, aw, ah)));
            }
            let mut g: Vec<Mezzo> = dati
                .iter()
                .enumerate()
                .map(|(i, d)| Mezzo { me: d.c.me, ..mezzo(d, via.fatti(d.pts), i as u32 + 1, None) })
                .collect();
            for (_, s, pts) in &fantasmi {
                g.push(fantasma(s, via.fatti(*pts), g.len() as u32 + 1));
            }
            if let Some((.., c)) = &s.carta {
                let dove = c.giorno(&s.st, &mut p.frame, &mut p.cache, &g, t);
                let nome = |i: usize| {
                    let (n, pts) = match dati.get(i) {
                        Some(d) if d.c.me => ("Tu".to_string(), d.pts),
                        Some(d) => (d.c.name.to_string(), d.pts),
                        None => {
                            let f = &fantasmi[i - dati.len()];
                            (f.1.name.clone(), f.2)
                        }
                    };
                    match via.road.spot(pts).trips {
                        0 | 1 => n,
                        k => format!("{n} · {k} viaggi"),
                    }
                };
                c.nomina(&mut p.frame, &dove, nome);
            }
            let conta = true;
            let (drawn, ids) = (vec![], vec![]);
            let q = Posa { mi, drawn, ids, primo: None, targhetta, dt, fresh, reduce, conta, t_start };
            return self.px_posa(q);
        }
        // al ritorno le rotonde si fanno dall'altra parte: la strada è lunga un po' diversa
        let m = if back { s.st.t.sul_tratto(l - q.s) } else { q.s };
        let mio = primo.map(|i| dati[i].c.me).unwrap_or(false);
        let mut g: Vec<Mezzo> = vec![];
        let mut ids = vec![];
        for (i, d) in dati.iter().enumerate() {
            let w = via.road.spot(d.pts);
            // chi va nell'altro verso è sull'altra carreggiata: si vede sulla mappa
            if w.back != back {
                continue;
            }
            let tag = ids.len() as u32 + 1;
            let sosta = p.ai_box(&d.c.id, now);
            g.push(Mezzo { me: Some(i) == primo, ..mezzo(d, w.s, tag, sosta) });
            ids.push((
                d.c.id.to_string(),
                d.c.name.to_string(),
                rgb(d.c.color),
                d.c.me,
                d.c.has_photo.then(|| d.c.photo.clone()),
                d.c.initial.to_string(),
            ));
        }
        for (id, s, pts) in &fantasmi {
            let w = via.road.spot(*pts);
            if w.back != back {
                continue;
            }
            let tag = ids.len() as u32 + 1;
            g.push(fantasma(s, w.s, tag));
            let iniziale = s.name.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default();
            ids.push((id.clone(), s.name.clone(), s.color & 0xff_ffff, false, None, iniziale));
        }
        if let (true, Some(s)) = (back, &p.strada) {
            g.iter_mut().for_each(|q| q.m = s.st.t.sul_tratto(l - q.m));
        }
        // «Scendi in pista»: gli stessi tre secondi dal posto di guida, ma sulla strada
        let io = dati.iter().find(|d| d.c.me);
        let racing = io.is_some_and(|d| d.c.racing && !d.c.pit && !d.c.parked);
        let dai_box = io.is_some_and(|d| p.ai_box(&d.c.id, now).is_some());
        if !reduce && mio && (req || (racing && !dai_box && (go || p.was_racing == Some(false)))) {
            p.intro = Some(now);
            p.intro_end = None;
        }
        p.was_racing = Some(racing);
        if racing || !go {
            self.px_go = None;
        }
        let mut iu = p.intro.map(|i| now.duration_since(i).as_secs_f64());
        if iu.is_some_and(|u| u >= intro::DUR) || reduce {
            if p.intro.take().is_some() {
                p.intro_end = Some(now);
            }
            iu = None;
        }
        let lift = foot * sf / k / 2.0;
        let (skin, col, abiti) = g.iter().find(|m| m.me).map_or(("mono", 0, 0), |m| (m.skin, m.c, m.v));
        let Some(s) = p.strada.as_mut() else { return };
        s.cr.calmo = reduce;
        s.st.passo(m, dt);
        s.st.corri(&g, dt);
        let modo = if iu.is_some() { Modo::Prima } else { Modo::Segui };
        let cam = s.st.cinepresa(modo, skin, 1, aw, ah, lift);
        if iu.is_some() {
            // il proprio mezzo visto da dentro lo disegna il semaforo
            let altri: Vec<Mezzo> = g.iter().filter(|m| !m.me).cloned().collect();
            s.st.quadro(&mut p.frame, &mut p.cache, &cam, modo, &altri, t, vec![]);
        }
        let drawn = match iu {
            Some(u) => {
                intro::overlay(&mut p.frame, &mut p.cockpit, skin, col, abiti, u, t, &cam, sky);
                if u < intro::FADE {
                    intro::dither(&mut p.frame, 1.0 - u / intro::FADE);
                } else if u > intro::DUR - intro::FADE {
                    intro::dither(&mut p.frame, (u - (intro::DUR - intro::FADE)) / intro::FADE);
                }
                vec![]
            }
            None => {
                let d = s.st.quadro(&mut p.frame, &mut p.cache, &cam, modo, &g, t, vec![]);
                if let (Some(i), Some(me)) = (primo, g.iter().find(|m| m.me)) {
                    let molt = if me.sosta.is_some_and(|s| s.1.is_none()) { 0.0 } else { dati[i].molt };
                    s.cr.passo(&mut s.st, &mut p.cache, me, molt, t);
                    let giu = ah as i64 - ((7.0 + foot * sf / k) as i64) - 41;
                    s.cr.disegna(&mut p.frame, &s.st, me.m, molt, 5, giu);
                    s.cr.insegna(&mut p.frame, 5, giu - 14);
                    s.cr.ricordo(&mut p.frame, t, (54.0 * sf / k) as i64);
                }
                if let Some(e) = p.intro_end {
                    let v = now.duration_since(e).as_secs_f64();
                    if v < intro::FADE {
                        intro::dither(&mut p.frame, 1.0 - v / intro::FADE);
                    } else {
                        p.intro_end = None;
                    }
                }
                d
            }
        };
        let primo = primo.map(|i| dati[i].c.id.to_string());
        let conta = iu.is_none();
        self.px_posa(Posa { mi, drawn, ids, primo, targhetta, dt, fresh, reduce, conta, t_start });
    }
}
