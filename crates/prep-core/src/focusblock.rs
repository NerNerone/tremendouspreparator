//! Regole di un blocco di concentrazione già partito.

/// App permesse e «app libere al pit stop» del blocco in corso, dallo stato del sistema (JSON).
/// Quello che lo stato non dice (versioni precedenti) viene dalle impostazioni; una lista vuota
/// invece è una scelta: nessuna app.
pub fn rules(state: &str, set_allowed: &[String], set_pit_free: bool) -> (Vec<String>, bool) {
    let j: serde_json::Value = serde_json::from_str(state).unwrap_or_default();
    let allowed = match j["allowed"].as_array() {
        // spento e senza app: lo stato si è perso (computer riavviato, file sparito)
        Some(a) if a.is_empty() && j["armed"] == false => return (set_allowed.to_vec(), set_pit_free),
        Some(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        None => set_allowed.to_vec(),
    };
    (allowed, j["pit_free"].as_bool().unwrap_or(set_pit_free))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_running_block_keeps_its_own_rules() {
        let set = vec!["instagram".to_string()];
        // spuntare un'app o liberare il pit stop a blocco acceso non lo tocca
        let s = r#"{"active":true,"allowed":["wikipedia"],"pit_free":false}"#;
        assert_eq!(rules(s, &set, true), (vec!["wikipedia".to_string()], false));
        assert_eq!(rules(r#"{"allowed":[],"pit_free":true}"#, &set, false), (vec![], true));
        assert_eq!(rules(r#"{"armed":false,"allowed":[],"pit_free":false}"#, &set, true), (set.clone(), true));
        // stato senza questi campi, o illeggibile: le impostazioni
        assert_eq!(rules("{}", &set, false), (set.clone(), false));
        assert_eq!(rules("", &set, true), (set.clone(), true));
    }
}
