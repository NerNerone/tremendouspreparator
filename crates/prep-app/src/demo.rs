//! Modalità dimostrativa per sviluppo desktop: esegue una sequenza di azioni
//! e salva screenshot. Esempio:
//!   PREP_DEMO="shot:home;tab:1;shot:studio" PREP_SHOTS=/tmp/shots cargo run --bin prepapp-desktop
//! Con PREP_DRAGPAN=1 il mouse trascina il contenuto come un dito (su desktop Slint lo
//! permette solo al tocco): «drag:x,y,dx,dy» verifica che lo scroll funzioni davvero.
//! Su Android non fa nulla.

#[allow(unused_imports)]
use crate::{AppState, AppWindow};

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
pub fn maybe_run(ui: &AppWindow) {
    use slint::ComponentHandle;
    use std::time::Duration;
    let Ok(script) = std::env::var("PREP_DEMO") else {
        return;
    };
    let dir = std::env::var("PREP_SHOTS").unwrap_or_else(|_| ".".into());
    // PREP_SIZE=LxA: finestra in pixel logici (es. 400x860 per simulare un telefono)
    if let Some((w, h)) = std::env::var("PREP_SIZE").ok().and_then(|s| {
        let (w, h) = s.split_once('x')?;
        Some((w.parse::<f32>().ok()?, h.parse::<f32>().ok()?))
    }) {
        ui.window().set_size(slint::LogicalSize::new(w, h));
    }
    if std::env::var("PREP_DRAGPAN").is_ok() {
        ui.global::<AppState>().set_drag_pan(true);
    }
    let steps: Vec<String> = script.split(';').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
    // PREP_TIMING=1: per ogni comando, il tempo fino al primo fotogramma disegnato dopo
    // (creazione della pagina, impaginazione e disegno): così si vede cosa si apre lento
    let pending: std::rc::Rc<std::cell::RefCell<Option<(std::time::Instant, String)>>> = Default::default();
    if std::env::var_os("PREP_TIMING").is_some() {
        let p = pending.clone();
        let _ = ui.window().set_rendering_notifier(move |state, _| {
            if matches!(state, slint::RenderingState::AfterRendering) {
                if let Some((t, cmd)) = p.borrow_mut().take() {
                    eprintln!("fotogramma: {:>5.0} ms dopo «{cmd}»", t.elapsed().as_secs_f64() * 1000.0);
                }
            }
        });
    }
    let weak = ui.as_weak();
    let step = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let timer = Box::leak(Box::new(slint::Timer::default()));
    timer.start(slint::TimerMode::Repeated, Duration::from_millis(700), move || {
        let Some(ui) = weak.upgrade() else { return };
        let i = step.get();
        step.set(i + 1);
        let Some(cmd) = steps.get(i) else {
            let _ = slint::quit_event_loop();
            return;
        };
        if !cmd.starts_with("shot") && !cmd.starts_with("wait") {
            *pending.borrow_mut() = Some((std::time::Instant::now(), cmd.clone()));
        }
        for cmd in cmd.split('&') {
            let (op, arg) = cmd.split_once(':').unwrap_or((cmd, ""));
            let st = ui.global::<AppState>();
            match op {
                "tab" => st.invoke_go_tab(arg.parse().unwrap_or(0)),
                // sub:N — pagina di Studia (6 quiz, 8 flashcard)
                "sub" => st.invoke_open_sub(arg.parse().unwrap_or(6)),
                "subject" => st.invoke_select_subject(arg.into()),
                "unit" => st.invoke_open_unit(arg.into()),
                "goals" => st.invoke_goals_confirm(),
                "goalspage" => st.invoke_open_goals(),
                "realign" => st.invoke_goals_realign(),
                // piano: plview:N (0 oggi, 1 settimana, 2 mese), plday:AAAA-MM-GG, pltime
                "plview" => st.invoke_goals_set_view(arg.parse().unwrap_or(1)),
                "plday" => st.invoke_pl_open_day(arg.into()),
                "pltime" => st.invoke_pl_time(),
                "plapply" => st.invoke_pl_apply(),
                "gopen" => {
                    // gopen:N — espande l'N-esimo obiettivo
                    let i: usize = arg.parse().unwrap_or(0);
                    if let Some(g) = slint::Model::row_data(&st.get_goals(), i) {
                        st.set_goals_open(format!("g:{}", g.topic).into());
                    }
                }
                "scroll" => st.set_home_scroll(-(arg.parse::<f32>().unwrap_or(0.0))),
                "settings" => st.invoke_open_settings(),
                "settingssec" => st.set_settings_sec(arg.parse().unwrap_or(-1)),
                // strumenti: tool:id (apre), tlsel:n (casella), tlfilter:n (famiglia), tlq:testo
                // (ricerca), tlin:i=valore (campo del calcolatore), cttools (foglio «Aggiungi»)
                "periodic" => st.invoke_open_tool("tavola-periodica".into()),
                "tool" => st.invoke_open_tool(arg.into()),
                "pt" | "tlsel" => st.invoke_tl_select(arg.parse().unwrap_or(0)),
                "ptfilter" | "tlfilter" => st.set_tl_filter(arg.parse().unwrap_or(-1)),
                "tlq" => st.invoke_tl_search(arg.into()),
                "tlin" => {
                    let (i, v) = arg.split_once('=').unwrap_or(("0", ""));
                    st.invoke_tl_input(i.parse().unwrap_or(0), v.into())
                }
                "cttools" => st.invoke_ct_tools_add_open(),
                "cttool" => st.invoke_ct_tool_menu(arg.into()),
                // cttooladd:n (n-esimo del foglio «Aggiungi»), cttoolcopy:n (n-esimo pacchetto)
                "cttooladd" => {
                    if let Some(r) = slint::Model::row_data(&st.get_ct_tool_src(), arg.parse().unwrap_or(0)) {
                        st.invoke_ct_tool_add(r.pkg, r.id)
                    }
                }
                "cttoolcopy" => {
                    if let Some(r) = slint::Model::row_data(&st.get_ct_dests(), arg.parse().unwrap_or(0)) {
                        st.invoke_ct_tool_copy(r.id)
                    }
                }
                "link" => st.invoke_open_subject_link(arg.parse().unwrap_or(0)),
                "fbpage" => st.invoke_open_feedback(),
                "wait" => {}
                // pagina «Contenuti»: contents (apre), addfile:percorso (come se fosse scelto),
                // contentsexport, contentsrm:percorso nel mirror
                "contents" => st.invoke_open_contents(),
                "qacheck" => st.invoke_contents_check(),
                "guide" => st.invoke_open_guide(),
                "photofile" | "gphotofile" => {
                    if let Ok(b) = std::fs::read(arg) {
                        crate::app::demo_photo(if op == "gphotofile" { "group" } else { "user" }, &b);
                    }
                }
                "cropok" => st.invoke_crop_done(-1.0, -1.0, 1e9),
                "rdgoto" => st.invoke_reader_goto(arg.parse().unwrap_or(0)),
                "rdtoc" => st.set_rd_toc_visible(arg == "1"),
                "contentsexport" => st.invoke_contents_export(),
                // foglio dei file: backup (apre), fstoggle:id, fschip:i, fsconsent, fsgo, fscancel,
                // restorefile:percorso (come se fosse scelto con il selettore)
                "backup" => st.invoke_backup_create(),
                "fstoggle" => st.invoke_fs_toggle(arg.into()),
                "fschip" => st.invoke_fs_set_chip(arg.parse().unwrap_or(0)),
                "fsconsent" => st.invoke_fs_set_consent(true),
                "fsgo" => st.invoke_fs_close(true),
                "fscancel" => st.invoke_fs_close(false),
                "restorefile" => {
                    if let (Ok(bytes), Some(dir)) = (std::fs::read(arg), std::env::var_os("PREP_DATA")) {
                        let dst = std::path::Path::new(&dir).join("import").join("pack-1.json.gz");
                        let _ = std::fs::create_dir_all(dst.parent().unwrap_or(std::path::Path::new(".")));
                        let _ = std::fs::write(dst, bytes);
                    }
                }
                "contentsrm" => st.invoke_contents_remove(arg.into()),
                "addfile" => {
                    if let (Ok(bytes), Some(dir)) = (std::fs::read(arg), std::env::var_os("PREP_DATA")) {
                        let name =
                            std::path::Path::new(arg).file_name().unwrap_or_default().to_string_lossy().to_string();
                        let dst = std::path::Path::new(&dir).join("import").join(format!("file-1--{name}"));
                        let _ = std::fs::create_dir_all(dst.parent().unwrap_or(std::path::Path::new(".")));
                        let _ = std::fs::write(dst, bytes);
                    }
                }
                // prova della segnalazione degli errori
                "panic" => panic!("errore di prova dalla modalità dimostrativa"),
                "qz" => {
                    // qz:tipo,id — come un tocco nella scheda Quiz (subject/unit/source/kind/open/n)
                    let (k, id) = arg.split_once(',').unwrap_or((arg, ""));
                    st.invoke_qz_toggle(k.into(), id.into())
                }
                "qzstart" => st.invoke_qz_start(),
                "exammenu" => st.set_exam_menu(true),
                // con GitHub collegato (solo per gli screenshot: azioni dei rami visibili)
                "fakesync" => st.set_sync_configured(true),
                "nonews" => st.set_news_visible(false),
                "side" => st.set_side_page(arg.parse().unwrap_or(-1)),
                "sidestudy" => st.invoke_side_study_open(),
                "gplay" => {
                    // ▶ del primo obiettivo del piano (o dell'argomento dato)
                    let t = if arg.is_empty() {
                        slint::Model::row_data(&st.get_goals(), 0).map(|g| g.topic.to_string()).unwrap_or_default()
                    } else {
                        arg.to_string()
                    };
                    st.invoke_goals_play(t.into(), false);
                    st.set_gp_open(true);
                    st.set_sheet_open(true);
                }
                // fonti dal foglio dell'argomento: gpsrc (apre), gpsrcp:N (preset), gpsrct:fonte
                "gpsrc" => st.invoke_gp_src_show(),
                "gpsrcp" => st.invoke_gp_src_set_preset(arg.parse().unwrap_or(0)),
                "gpsrct" => st.invoke_qz_toggle("source".into(), arg.into()),
                "offerbranch" => {
                    st.set_offer_branch_name("semestre-aperto".into());
                    st.set_offer_branch(true);
                }
                "now" => st.invoke_study_now(),
                "setting" => st.invoke_open_setting(arg.parse().unwrap_or(0)),
                // sincronizzazione tra dispositivi: user:nome; p2prelay:ws://…; p2p:password; p2pget
                "user" => st.invoke_save_username(arg.into()),
                "p2prelay" => st.set_p2p_relays(arg.into()),
                "p2p" => {
                    st.set_p2p_password(arg.into());
                    st.invoke_p2p_connect()
                }
                "legal" => st.invoke_legal_accept(),
                // studio di gruppo: gcreate:nome (stampa il link), gjoin:link, study, pit, stop
                "gcreate" => {
                    st.invoke_group_create(arg.into());
                    eprintln!("INVITO {}", st.get_group_link());
                }
                "gjoin" => st.invoke_group_join(arg.into()),
                // invito da file (il link contiene «&», che qui separa i comandi)
                "gjoinfile" => st.invoke_group_join(std::fs::read_to_string(arg).unwrap_or_default().trim().into()),
                "gaccept" => {
                    if let Some(r) = slint::Model::row_data(&st.get_grp_requests(), 0) {
                        st.invoke_group_request(r.pk, true);
                    }
                }
                "ginvsheet" => st.set_inv_open(true),
                "ginvite" => {
                    st.invoke_group_invite();
                    let _ = std::fs::write(arg, st.get_group_link().as_str());
                }
                "gcircuit" => st.invoke_group_set_circuit(arg.parse().unwrap_or(-1)),
                "fxdemo" => crate::app::demo_fx(arg.parse().unwrap_or(1)),
                // sday:FILE — la strada del file come study day di oggi
                "sday" => {
                    if let Ok(j) = std::fs::read(arg) {
                        crate::app::demo_sday(&j);
                    }
                }
                // study day: il volo (svolo), il foglio della scelta (sdopen), si scrive (sdw:0,sapri),
                // si prende (sdp:0), si prepara davvero (sdgo) o la strada del file è pronta (sdok:FILE)
                "svolo" => crate::app::demo_volo(),
                "sdopen" => st.invoke_sday_apri_scelta(),
                "sdw" => {
                    let (k, t) = arg.split_once(',').unwrap_or(("0", arg));
                    if k == "0" {
                        st.set_sday_da(t.into());
                    } else {
                        st.set_sday_a(t.into());
                    }
                    st.invoke_sday_scrivi(k.parse().unwrap_or(0), t.into());
                }
                "sdp" => st.invoke_sday_prendi(arg.parse().unwrap_or(0)),
                "sdgo" => st.invoke_sday_prepara(),
                "sdday" => st.set_sday_giorno(arg.parse().unwrap_or(0)),
                "sdsi" => st.invoke_sday_conferma(),
                // «Quando ci sei?»: il foglio (sdq o sdq:2026-12-28), si tocca un giorno (sdt:1), «Conferma»
                // è sdsi, «Più tardi» sdpiu, «Cambia»/«Rispondi» sdcambia; sdfinte = rispondono i compagni
                "sdq" => crate::app::demo_sday_quando(arg.parse().ok()),
                "sdt" => st.invoke_sday_tocca(arg.parse().unwrap_or(0)),
                "sdpiu" => st.invoke_sday_chiudi(),
                "sdcambia" => st.invoke_sday_quando(),
                "sdfinte" => crate::app::demo_sday_risposte(),
                "podnext" => st.invoke_pod_continue(),
                "sdok" => {
                    if let Ok(j) = std::fs::read(arg) {
                        crate::app::demo_sday_pronta(&j);
                    }
                }
                "pxintro" => crate::app::demo_px_intro(),
                // la domanda con tre pulsanti dopo due giorni fermi
                "restartask" => crate::app::demo_restart_ask(),
                // segui un altro in pista (follow:demo-A) e vista Segui/Circuito (overview:0|1)
                "follow" => st.invoke_car_follow(arg.into()),
                "overview" => {
                    if st.get_race_overview() != (arg != "0") {
                        st.invoke_race_view_toggle();
                    }
                }
                "pxfull" => st.set_px_full(arg != "0"),
                "locker" => st.invoke_lk_open(),
                // abiti: lktab:1 (scheda Pilota), lkslot:n (posto), lkwear:n (capo)
                "lktab" => st.set_lk_tab(arg.parse().unwrap_or(0)),
                "lkslot" => st.invoke_lk_slot_set(arg.parse().unwrap_or(0)),
                "lkwear" => st.invoke_lk_wear(arg.parse().unwrap_or(0)),
                // podio all'avvio con membri finti: podium:week, podium:month, podium:day, podium:alone
                // (podium:week2 = due compagni in gara)
                "podium" => crate::app::demo_podium(arg),
                // premiazione ferma a un istante della scena: gpat:5.2 (gpat:fz = foto finish)
                "gpat" => crate::app::demo_gp_at(arg),
                // formulario dell'unità aperta (unit:<id> prima)
                "unitform" => st.invoke_unit_formulario(),
                // finestra a un'altra misura durante lo script: resize:1400x800
                "resize" => {
                    if let Some((w, h)) =
                        arg.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                    {
                        ui.window().set_size(slint::LogicalSize::new(w, h));
                    }
                }
                "pdftools" => st.invoke_open_pdf_tools(),
                "creator" => st.invoke_open_creator(arg == "new"),
                // registro delle simulazioni: simlog (apre), simopen:N (riapre la N-esima)
                "simlog" => st.invoke_open_simlog(),
                "updcheck" => st.invoke_update_check(),
                // schermata dell'aggiornamento obbligatorio: updfake:frazione (0 = da avviare)
                "updfake" => {
                    st.set_update_version("0.3.0".into());
                    st.set_update_required(true);
                    let f: f32 = arg.parse().unwrap_or(0.0);
                    st.set_update_busy(f > 0.0);
                    st.set_update_frac(f);
                    st.set_update_phase("Scarico la nuova versione… 18,4 di 41,2 MB".into());
                }
                "rmexam" => st.invoke_remove_exam(arg.into()),
                // fonti delle simulazioni: simsrc[:materia], simsrcpreset:i, simsrctoggle:gruppo
                "simsrc" => st.invoke_sim_src_show(arg.into()),
                // peso delle unità: simw:materia, simwmode:n, simwstep:unità,±1, simwsub:materia, simwclose:1
                "simsub" => st.invoke_sim_toggle_subject(arg.parse().unwrap_or(0)),
                "simshape" => st.invoke_sh_show(arg.into()),
                "simshapeset" => {
                    let (k, v) = arg.split_once(',').unwrap_or((arg, "0"));
                    st.invoke_sh_set(k.parse().unwrap_or(0), v.parse().unwrap_or(0));
                }
                "simshapepreset" => st.invoke_sh_set_preset(arg.parse().unwrap_or(0)),
                "simshapeclose" => st.invoke_sh_close(arg == "1"),
                "simw" => st.invoke_sim_w_show(arg.into()),
                "simwmode" => st.invoke_sim_w_mode(arg.parse().unwrap_or(0)),
                "simwsub" => st.invoke_sim_w_subject(arg.into()),
                "simwstep" => {
                    let (u, d) = arg.split_once(',').unwrap_or((arg, "1"));
                    st.invoke_sim_w_step(u.into(), d.parse().unwrap_or(1));
                }
                "simwclose" => st.invoke_sim_w_close(arg == "1"),
                // simwsame:0 pesi diversi per i due tipi, simwkind:1 scheda completamenti
                "simwsame" => st.invoke_sim_w_same(arg == "1"),
                "simwkind" => st.invoke_sim_w_kind(arg.parse().unwrap_or(0)),
                // simstart:materia (vuota: tutte), senza tempo
                "simstart" => st.invoke_start_sim(arg.into(), false),
                "simtimed" => st.invoke_start_sim(arg.into(), true),
                "siminstant" => st.invoke_set_sim_instant(arg == "1"),
                "simsrcpreset" => st.invoke_sim_src_set_preset(arg.parse().unwrap_or(0)),
                "simsrctoggle" => st.invoke_sim_src_toggle(arg.into()),
                "simopen" => {
                    if let Some(r) = slint::Model::row_data(&st.get_sim_rows(), arg.parse().unwrap_or(0)) {
                        st.invoke_simlog_open(r.id);
                    }
                }
                "crexam" => st.invoke_cr_create_exam(arg.into()),
                "cropen" => st.invoke_cr_open_file(arg.parse().unwrap_or(0), "".into()),
                "crname" => {
                    st.set_cr_name(arg.into());
                    st.invoke_cr_refresh_prompt();
                }
                "crtext" => st.set_cr_text(std::fs::read_to_string(arg).unwrap_or_default().into()),
                "crsave" => st.invoke_cr_save(),
                "crfig" => {
                    let figs = st.get_cr_figs();
                    if let Some(f) = slint::Model::row_data(&figs, arg.parse().unwrap_or(0)) {
                        st.invoke_cr_open_figure(f.path);
                    }
                }
                "crclose" => st.invoke_cr_close(),
                "crscroll" => {}
                "pdfpages" => st.set_pdf_pages(arg.into()),
                "pdfmb" => st.set_pdf_max_mb(arg.parse().unwrap_or(20.0)),
                "pdfsplit" => crate::app::demo_pdf("split", arg),
                "pdftext" => crate::app::demo_pdf("text", arg),
                "pdfocr" => crate::app::demo_pdf("ocr", arg),
                "profileme" => crate::app::demo_profile_me(),
                // heatshift:N — la propria mappa di calore N mesi indietro (negativo: avanti)
                "heatshift" => st.invoke_heat_shift(0, arg.parse().unwrap_or(1)),
                "gcal" => st.invoke_gcal_select(arg.parse().unwrap_or(0)),
                "gcalmonth" => st.invoke_gcal_mode(arg == "1"),
                "study" => st.invoke_study_start(),
                // «Hai studiato tutto il tempo?» sull'ultima sessione
                "worked" => crate::app::demo_worked(),
                // esami dell'agenda: ag:N apre l'N-esimo, agnew uno nuovo, agname:…, agcall (nuovo
                // appello), agin:N (tra N giorni), agkind:1, agend:1, agsave:1 (parte), agplay:N,
                // agchoose (foglio della materia; :0 lo chiude), agpickone:N, agwhole:N (tutta la
                // sessione)
                "ag" | "agplay" | "agpickone" | "agwhole" => {
                    if let Some(e) = slint::Model::row_data(&st.get_ag_exams(), arg.parse().unwrap_or(0)) {
                        match op {
                            "ag" => st.invoke_ag_edit(e.id),
                            "agplay" => st.invoke_ag_play(e.id),
                            "agwhole" => st.invoke_ag_choose(e.id, true),
                            _ => st.invoke_ag_choose(e.id, false),
                        }
                    }
                }
                "cal" => st.invoke_cal_open(),
                "calpick" => st.invoke_cal_day(arg.into()),
                "calmonth" => st.invoke_cal_month_by(arg.parse().unwrap_or(1)),
                "caladd" => st.invoke_cal_add(),
                "calmove" => st.invoke_cal_move_open(arg.into()),
                "calto" => st.invoke_cal_mv_to(arg.into()),
                "calgo" => st.invoke_cal_mv_end(arg == "1"),
                "calkeep" => st.invoke_cal_keep(),
                "caltime" => st.invoke_cal_time(),
                "calmin" => st.invoke_cal_min(arg.parse().unwrap_or(0), 30),
                "agfield" => st.invoke_ag_field_set(arg.parse().unwrap_or(1)),
                "agtime" => st.set_ag_time(arg.into()),
                "agnew" => st.invoke_ag_edit("".into()),
                "agname" => st.set_ag_name(arg.into()),
                "agcolor" => st.invoke_ag_color_pick(arg.parse().unwrap_or(0)),
                "agcall" => st.invoke_ag_call(arg.into()),
                "agdel" => st.invoke_ag_delete(),
                "agmonth" => st.invoke_ag_month_by(arg.parse().unwrap_or(1)),
                "agin" => {
                    let d = chrono::Local::now().date_naive() + chrono::Duration::days(arg.parse().unwrap_or(0));
                    st.invoke_ag_pick(d.format("%Y-%m-%d").to_string().into());
                }
                "agkind" => st.invoke_ag_kind_set(arg.parse().unwrap_or(1)),
                "agend" => st.invoke_ag_call_end(arg.parse().unwrap_or(1)),
                "agsave" => st.invoke_ag_save(arg == "1"),
                "agshow" => st.invoke_ag_show_set(arg == "1"),
                "aglink" => {
                    if let Some(p) = slint::Model::row_data(&st.get_ag_links(), arg.parse().unwrap_or(0)) {
                        st.invoke_ag_link(p.id);
                    }
                }
                "agchoose" => {
                    st.set_ag_choosing(arg != "0");
                    st.set_sheet_open(arg != "0");
                }
                "pit" => st.invoke_study_pause(),
                "stop" => st.invoke_study_stop(),
                // profilo di un compagno: profile:demo-A, pftap:x,y (tocco sul palco), pfrun:1
                "profile" => st.invoke_open_profile(arg.into()),
                "pftap" | "pfturn" => {
                    let (x, y) = arg.split_once(',').unwrap_or(("0", "0"));
                    let (x, y) = (x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
                    if op == "pftap" {
                        st.invoke_pf_tap(x, y);
                    } else {
                        st.invoke_pf_turn(x, y);
                    }
                }
                "pfrun" => st.invoke_pf_mode(arg != "0"),
                "theme" => st.invoke_theme_color(arg.parse::<u32>().unwrap_or(0) as i32),
                // chiaro/scuro: mode:1, mode:2 (0 = come il sistema)
                "mode" => st.invoke_theme_set_mode(arg.parse().unwrap_or(0)),
                // animazioni ridotte: reduce:1 / reduce:0
                "reduce" => st.invoke_reduce_motion_set(arg == "1"),
                "pickphoto" => st.invoke_pick_photo(arg.into()),
                "member" => st.set_member_sel(arg.into()),
                "gping" => st.invoke_group_ping(arg.into()),
                "gkick" => st.invoke_group_kick(arg.into()),
                // gleave: esce dal gruppo attivo (poi ok per confermare)
                "gleave" => {
                    st.invoke_group_leave(st.get_group_code());
                }
                "grename" => st.invoke_group_rename(arg.into()),
                // gdiag: apre la diagnostica dei gruppi e ne stampa il testo (per le prove e2e)
                "gdiag" => {
                    st.invoke_group_diag_open();
                    eprintln!("--- diagnostica ---\n{}\n--- fine ---", st.get_gd_text());
                }
                // «Ripara il gruppo»: gfix (conferma), gfixgo:1 ripara, gfixgo:0 annulla
                "gfix" => st.invoke_group_repair_ask(),
                "gfixgo" => st.invoke_group_repair(arg == "1"),
                // concentrazione (con PREP_FOCUS_FAKE sul desktop): focus, focusapp:pacchetto, focusmin:n
                "focus" => st.invoke_focus_setup(true),
                "fab" => {
                    if arg == "1" {
                        st.invoke_focus_prepare();
                    }
                    st.set_fab_open(arg == "1");
                }
                "away" => st.set_study_elsewhere(arg == "1"),
                "focuspit" => st.invoke_focus_set_pit_free(arg == "1"),
                "focusapp" => st.invoke_focus_toggle(arg.into()),
                "focusmin" => st.invoke_focus_set_minutes(arg.parse().unwrap_or(50)),
                "focusstart" => st.invoke_focus_start(),
                "focusdnd" => st.invoke_focus_set_dnd(arg == "1"),
                "focussearch" => st.invoke_focus_search(arg.into()),
                "focusbreak" => st.invoke_focus_break(),
                "scrollend" => st.set_home_scroll(-st.get_home_max_scroll()),
                "scrollback" => st.set_home_scroll(st.get_home_scroll() + arg.parse::<f32>().unwrap_or(0.0)),
                "aiopen" => {
                    st.set_ai_open(true);
                    st.set_sheet_open(true);
                }
                "dock" => {
                    st.set_focus_dock_open(true);
                    st.set_sheet_open(true);
                }
                // gdump: chi si vede in classifica (prove a più istanze)
                "gdump" => {
                    let r = st.get_ranking();
                    let v: Vec<String> = (0..slint::Model::row_count(&r))
                        .filter_map(|i| slint::Model::row_data(&r, i))
                        .map(|m| format!("{}{}", m.name, if m.me { "*" } else { "" }))
                        .collect();
                    eprintln!("MEMBRI {}", v.join(","));
                }
                // gkickname:Nome — toglie il membro con quel nome (due tocchi: conferma)
                "gkickname" => {
                    let r = st.get_ranking();
                    if let Some(m) = (0..slint::Model::row_count(&r))
                        .filter_map(|i| slint::Model::row_data(&r, i))
                        .find(|m| !m.me && m.name == arg)
                    {
                        st.invoke_group_kick(m.id.clone());
                        st.invoke_group_kick(m.id);
                    }
                }
                "gkickother" => {
                    // rimuove il primo membro che non sia io (due tocchi: conferma)
                    let r = st.get_ranking();
                    if let Some(m) =
                        (0..slint::Model::row_count(&r)).filter_map(|i| slint::Model::row_data(&r, i)).find(|m| !m.me)
                    {
                        st.invoke_group_kick(m.id.clone());
                        st.invoke_group_kick(m.id);
                    }
                }
                "shareok" => st.set_share_ok(true),
                "sharestart" => {
                    st.invoke_share_start();
                    eprintln!("CODICE {}", st.get_share_code());
                }
                "sharejoin" => {
                    st.set_share_input(arg.into());
                    st.invoke_share_join()
                }
                "shareget" => {
                    let peers = st.get_share_peers();
                    let first = (0..slint::Model::row_count(&peers))
                        .filter_map(|i| slint::Model::row_data(&peers, i))
                        .find_map(|p| slint::Model::row_data(&p.offers, 0));
                    match first {
                        Some(o) => st.invoke_share_download(o.peer, o.exam),
                        None => eprintln!("shareget: niente da scaricare"),
                    }
                }
                // p2pdump: dispositivi visti nella sincronizzazione (anche quelli spenti)
                "p2pdump" => {
                    let peers = st.get_p2p_peers();
                    for p in (0..slint::Model::row_count(&peers)).filter_map(|i| slint::Model::row_data(&peers, i)) {
                        eprintln!("PEER {} | {}", p.name, p.info);
                    }
                    eprintln!("P2PSTATUS {}", st.get_p2p_status().replace('\n', " / "));
                }
                "p2pget" => {
                    let peers = st.get_p2p_peers();
                    let first = (0..slint::Model::row_count(&peers))
                        .filter_map(|i| slint::Model::row_data(&peers, i))
                        .find_map(|p| slint::Model::row_data(&p.offers, 0));
                    match first {
                        Some(o) => st.invoke_p2p_download(o.peer, o.exam),
                        None => eprintln!("p2pget: nessun esame da scaricare"),
                    }
                }
                "useexam" => st.invoke_select_exam(arg.into()),
                "importpack" => st.invoke_import_pack(),
                "rdscroll" => st.set_rd_scroll(-(arg.parse::<f32>().unwrap_or(0.0))),
                "fakeprog" => st.set_overall(arg.parse().unwrap_or(0.42)),
                "gadd" => st.invoke_goals_add(arg.into()),
                "goalsoff" => st.invoke_goals_toggle(arg.parse().unwrap_or(0)),
                "practice" => {
                    let (k, id) = arg.split_once(',').unwrap_or((arg, ""));
                    st.invoke_start_practice(k.into(), id.into())
                }
                "exam" => st.invoke_start_exam(arg.into()),
                "official" => {
                    let (a, b) = arg.split_once(',').unwrap_or((arg, ""));
                    st.invoke_start_official(a.into(), b.into())
                }
                "review" => st.invoke_start_review(arg.into()),
                "cards" => {
                    let (k, id) = arg.split_once(',').unwrap_or((arg, ""));
                    st.invoke_start_cards(k.into(), id.into())
                }
                "opt" => st.invoke_select_option(arg.parse().unwrap_or(0)),
                "fill" => {
                    st.set_q_fill(arg.into());
                    st.invoke_fill_edited(arg.into())
                }
                "right" => crate::app::demo_right(),
                "unsure" => st.invoke_toggle_unsure(),
                "confirm" => st.invoke_confirm(),
                "why" => st.invoke_set_why(arg.parse().unwrap_or(0)),
                "dontknow" => st.invoke_dont_know(),
                "next" => st.invoke_next(),
                "prev" => st.invoke_prev(),
                "skip" => st.invoke_skip(),
                "finish" => st.invoke_finish(),
                "ok" => st.invoke_dialog_ok(),
                "newsclose" => st.set_news_visible(false),
                "flip" => st.invoke_card_flip(),
                // quiz: «Aggiungi ai termini» sulla domanda corrente
                "term" => st.invoke_term_toggle(),
                "grade" => st.invoke_card_grade(arg.parse().unwrap_or(2)),
                "flagres" => st.invoke_result_toggle_flag(arg.parse().unwrap_or(0)),
                "contestq" => st.invoke_contest_quiz(),
                "contestres" => st.invoke_contest_result(arg.parse().unwrap_or(0)),
                "close" => st.invoke_results_close(),
                "drill" => st.invoke_results_drill(),
                "openref" => st.invoke_open_ref_quiz(),
                "pause" => st.invoke_pause_quiz(),
                "resume" => st.invoke_resume_quiz(),
                "note" => st.set_c_note(arg.into()),
                "rate" => st.set_r_rating(arg.parse().unwrap_or(0)),
                "rtext" => st.set_r_feedback(arg.into()),
                "sendfb" => st.invoke_send_session_feedback(),
                "report" => st.invoke_report_result(arg.parse().unwrap_or(0)),
                "fbtext" => st.set_fb_text(arg.into()),
                "sendgen" => st.invoke_send_feedback(),
                "openrefcard" => st.invoke_open_ref_card(),
                "book" => st.invoke_open_book(arg.into()),
                "rnext" => st.invoke_reader_next(),
                "rgoto" => st.invoke_reader_goto(arg.parse().unwrap_or(0)),
                "back" => {
                    st.invoke_back();
                }
                "delayshot" => {
                    // delayshot:ms,nome — screenshot dopo ms (per fotografare le animazioni a metà)
                    let (ms, name) = arg.split_once(',').unwrap_or(("100", arg));
                    let weak = ui.as_weak();
                    let dir = dir.clone();
                    let name = name.to_string();
                    slint::Timer::single_shot(Duration::from_millis(ms.parse().unwrap_or(100)), move || {
                        if let Some(ui) = weak.upgrade() {
                            save_shot(&ui, &format!("{dir}/{name}.png"));
                        }
                    });
                }
                "click" => {
                    // click:x,y — tocco simulato
                    let v: Vec<f32> = arg.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                    if v.len() == 2 {
                        use slint::platform::{PointerEventButton, WindowEvent};
                        let p = slint::LogicalPosition::new(v[0], v[1]);
                        ui.window().dispatch_event(WindowEvent::PointerMoved { position: p });
                        ui.window().dispatch_event(WindowEvent::PointerPressed {
                            position: p,
                            button: PointerEventButton::Left,
                        });
                        ui.window().dispatch_event(WindowEvent::PointerReleased {
                            position: p,
                            button: PointerEventButton::Left,
                        });
                        ui.window().dispatch_event(WindowEvent::PointerExited);
                    }
                }
                "drag" => {
                    // drag:x,y,dx,dy — trascinamento simulato (come un dito): premi, 12 movimenti
                    // a 16 ms l'uno, rilascia; serve a verificare che lo scroll funzioni davvero
                    let v: Vec<f32> = arg.split(',').filter_map(|s| s.trim().parse().ok()).collect();
                    if v.len() == 4 {
                        use slint::platform::{PointerEventButton, WindowEvent};
                        let (x, y, dx, dy) = (v[0], v[1], v[2], v[3]);
                        let pos = move |k: f32| slint::LogicalPosition::new(x + dx * k, y + dy * k);
                        ui.window().dispatch_event(WindowEvent::PointerMoved { position: pos(0.0) });
                        ui.window().dispatch_event(WindowEvent::PointerPressed {
                            position: pos(0.0),
                            button: PointerEventButton::Left,
                        });
                        let weak = ui.as_weak();
                        let step = std::rc::Rc::new(std::cell::Cell::new(0u32));
                        let t = Box::leak(Box::new(slint::Timer::default()));
                        let tp = t as *const slint::Timer;
                        t.start(
                            slint::TimerMode::Repeated,
                            Duration::from_millis(
                                std::env::var("PREP_DRAGMS").ok().and_then(|v| v.parse().ok()).unwrap_or(16),
                            ),
                            move || {
                                let Some(ui) = weak.upgrade() else { return };
                                let i = step.get() + 1;
                                step.set(i);
                                if i <= 12 {
                                    ui.window()
                                        .dispatch_event(WindowEvent::PointerMoved { position: pos(i as f32 / 12.0) });
                                } else {
                                    ui.window().dispatch_event(WindowEvent::PointerReleased {
                                        position: pos(1.0),
                                        button: PointerEventButton::Left,
                                    });
                                    ui.window().dispatch_event(WindowEvent::PointerExited);
                                    // SAFETY: il timer è stato «leaked» e resta valido; lo si ferma soltanto
                                    unsafe { (*tp).stop() };
                                }
                            },
                        );
                    }
                }
                "wheel" => {
                    use slint::platform::WindowEvent;
                    let p = slint::LogicalPosition::new(200.0, 600.0);
                    ui.window().dispatch_event(WindowEvent::PointerMoved { position: p });
                    ui.window().dispatch_event(WindowEvent::PointerScrolled {
                        position: p,
                        delta_x: 0.0,
                        delta_y: -(arg.parse::<f32>().unwrap_or(300.0)),
                    });
                }
                "shot" => {
                    if let Ok(buf) = ui.window().take_snapshot() {
                        let path = format!("{dir}/{arg}.png");
                        if let Ok(f) = std::fs::File::create(&path) {
                            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), buf.width(), buf.height());
                            enc.set_color(png::ColorType::Rgba);
                            enc.set_depth(png::BitDepth::Eight);
                            if let Ok(mut w) = enc.write_header() {
                                let _ = w.write_image_data(buf.as_bytes());
                            }
                            eprintln!("screenshot {path}");
                        }
                    }
                }
                _ => eprintln!("comando demo sconosciuto: {cmd}"),
            }
        }
    });
}

#[cfg(all(not(target_os = "android"), not(target_arch = "wasm32")))]
fn save_shot(ui: &AppWindow, path: &str) {
    use slint::ComponentHandle;
    if let Ok(buf) = ui.window().take_snapshot() {
        if let Ok(f) = std::fs::File::create(path) {
            let mut enc = png::Encoder::new(std::io::BufWriter::new(f), buf.width(), buf.height());
            enc.set_color(png::ColorType::Rgba);
            enc.set_depth(png::BitDepth::Eight);
            if let Ok(mut w) = enc.write_header() {
                let _ = w.write_image_data(buf.as_bytes());
            }
        }
    }
}

#[cfg(any(target_os = "android", target_arch = "wasm32"))]
pub fn maybe_run(_ui: &AppWindow) {}
