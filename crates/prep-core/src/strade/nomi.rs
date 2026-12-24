//! Che cosa sono le cose della mappa, e i nomi accorciati come sulle targhe.

/// Negozi e servizi: tipo della mappa → insegna.
pub fn negozio(k: &str) -> &'static str {
    match k {
        "supermarket" => "supermercato",
        "convenience" | "greengrocer" | "butcher" | "deli" | "seafood" | "dairy" | "farm" => "alimentari",
        "bakery" => "panetteria",
        "pastry" | "confectionery" | "chocolate" => "pasticceria",
        "ice_cream" => "gelateria",
        "wine" | "alcohol" | "beverages" => "enoteca",
        "books" => "libreria",
        "stationery" => "cartoleria",
        "newsagent" | "kiosk" => "edicola",
        "tobacco" => "tabacchi",
        "clothes" | "boutique" | "fashion" => "abbigliamento",
        "shoes" => "calzature",
        "hairdresser" | "beauty" => "parrucchiere",
        "hardware" | "doityourself" => "ferramenta",
        "florist" => "fiori",
        "optician" => "ottica",
        "electronics" | "computer" | "mobile_phone" => "elettronica",
        "furniture" => "arredamento",
        "car" => "auto",
        "car_repair" | "tyres" => "officina",
        "bicycle" => "bici",
        "jewelry" => "gioielleria",
        "gift" => "regali",
        "toys" => "giocattoli",
        "sports" => "sport",
        "laundry" | "dry_cleaning" => "lavanderia",
        "mall" => "centro_commerciale",
        "cafe" | "bar" => "bar",
        "pub" => "pub",
        "restaurant" => "ristorante",
        "fast_food" => "pizzeria",
        "pharmacy" => "farmacia",
        "bank" => "banca",
        "post_office" => "posta",
        "cinema" => "cinema",
        "theatre" => "teatro",
        "hotel" | "guest_house" | "hostel" | "motel" => "hotel",
        "bus_stop" => "fermata",
        "marketplace" => "mercato",
        _ => "",
    }
}

/// I posti che si vedono anche da lontano.
pub fn grande(k: &str) -> &'static str {
    match k {
        "place_of_worship" => "chiesa",
        "station" | "halt" => "stazione",
        "bus_station" => "autostazione",
        "fuel" => "distributore",
        "school" | "college" => "scuola",
        "university" => "universita",
        "hospital" => "ospedale",
        "library" => "biblioteca",
        "townhall" => "municipio",
        "museum" => "museo",
        "stadium" => "stadio",
        "castle" => "castello",
        "ruins" | "archaeological_site" => "scavi",
        "monument" => "monumento",
        "services" => "area_servizio",
        _ => "",
    }
}

/// Cose della mappa che sulla strada non si vedono.
pub fn da_buttare(k: &str) -> bool {
    const B: [&str; 31] = [
        "parking",
        "bicycle_parking",
        "bollard",
        "gate",
        "lift_gate",
        "cycle_barrier",
        "toilets",
        "waste",
        "recycling",
        "bench",
        "swimming",
        "pitch",
        "playground",
        "atm",
        "shelter",
        "picnic",
        "information",
        "garden",
        "park",
        "drinking",
        "motorcycle_parking",
        "charging",
        "taxi",
        "post_box",
        "telephone",
        "artwork",
        "viewpoint",
        "attraction",
        "camp",
        "memorial",
        "office",
    ];
    k.starts_with("subway_entrance") || B.iter().any(|b| k.starts_with(b))
}

pub fn terra(k: &str) -> &'static str {
    match k {
        "vineyard" => "vigna",
        "orchard" => "frutteto",
        "plant_nursery" => "serre",
        "wood" | "forest" => "bosco",
        "scrub" | "heath" | "shrubbery" => "macchia",
        "farmland" | "farm" | "allotments" => "campo",
        "grass" | "grassland" | "meadow" => "prato",
        "garden" | "park" | "golf_course" | "village_green" | "recreation_ground" | "cemetery" | "pitch"
        | "playground" => "parco",
        "beach" | "sand" | "dune" => "spiaggia",
        "bare_rock" | "scree" | "rock" => "roccia",
        "wetland" | "marsh" => "palude",
        "residential" | "suburb" | "neighbourhood" | "school" | "hospital" | "university" | "stadium" => "case",
        "commercial" | "retail" => "negozi",
        "industrial" => "industria",
        "railway" => "ferrovia",
        "quarry" => "cava",
        _ => "",
    }
}

const PICCOLE: [&str; 27] = [
    "di", "del", "della", "dei", "degli", "delle", "dello", "da", "dal", "dalla", "e", "ed", "a", "al", "alla", "in",
    "per", "con", "su", "la", "il", "lo", "le", "i", "gli", "d'", "&",
];

fn lungo(s: &str) -> usize {
    s.chars().count()
}

/// Taglia a 26 lettere su una parola intera, senza lasciare «di» o virgole in fondo.
fn mozza(s: &str) -> String {
    if lungo(s) <= 26 {
        return s.into();
    }
    let t: String = s.chars().take(27).collect();
    let mut t = match t.rfind(' ') {
        Some(i) if t[..i].chars().count() > 8 => t[..i].to_string(),
        _ => s.chars().take(26).collect(),
    };
    while let Some(i) = t.rfind(' ').filter(|i| PICCOLE.contains(&t[i + 1..].to_lowercase().as_str())) {
        t.truncate(t[..i].trim_end().len());
    }
    t.trim_end_matches([' ', ',', '-', '–', '(', '&']).to_string()
}

/// Cambia la prima `da` (parola intera) in `a`.
fn scambia(s: &str, da: &str, a: &str, inizio: bool) -> String {
    let basso = s.to_lowercase();
    let lettera = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
    let mut p = 0;
    while let Some(i) = basso.get(p..).and_then(|b| b.find(da)).map(|i| i + p) {
        let e = i + da.len();
        if inizio && i > 0 {
            break;
        }
        // (minuscole di lunghezza diversa: si lascia stare)
        if basso.len() == s.len() && !lettera(basso[..i].chars().last()) && !lettera(basso[e..].chars().next()) {
            return format!("{}{a}{}", &s[..i], &s[e..]);
        }
        p = e;
    }
    s.into()
}

/// Un nome lungo si abbrevia come sulle targhe (Via G. B. Grassi, chiesa dei SS. Filippo e
/// Giacomo): tagliato in fondo diventa un altro nome.
pub fn taglia(s: &str) -> String {
    const MAX: usize = 32;
    let mut s = s.trim().to_string();
    if lungo(&s) <= MAX {
        return s;
    }
    for (da, a, inizio) in [
        ("santissimo", "SS.mo", false),
        ("santissima", "SS.ma", false),
        ("santi", "SS.", false),
        ("stazione", "staz.", true),
        ("ristorante pizzeria", "Rist. Pizz.", true),
        ("ristorante", "Rist.", true),
        ("farmacia", "Farm.", true),
    ] {
        s = scambia(&s, da, a, inizio);
        if lungo(&s) <= MAX {
            return s;
        }
    }
    let mut p: Vec<String> = s.split_whitespace().map(String::from).collect();
    let corto = match p[0].as_str() {
        "Via" | "Vicolo" | "Piazzetta" | "Largo" | "Ponte" | "Rampa" | "Rotonda" => "",
        "Viale" => "V.le",
        "Piazza" => "P.za",
        "Piazzale" => "P.le",
        "Corso" => "C.so",
        "Strada" => "Str.",
        "Lungomare" => "Lung.",
        "Galleria" => "Gall.",
        "Viadotto" => "Viad.",
        _ => return mozza(&s),
    };
    if !corto.is_empty() {
        p[0] = corto.into();
    }
    const RESTA: [&str; 13] = [
        "Regione",
        "Lungomare",
        "Lungolago",
        "Repubbliche",
        "Quattro",
        "Professor",
        "Comunale",
        "Vicinale",
        "Santa",
        "Porta",
        "Ponte",
        "Monte",
        "Madonna",
    ];
    for i in 1..p.len() {
        if lungo(&p.join(" ")) <= MAX {
            break;
        }
        // i nomi di battesimo in mezzo diventano iniziali, l'ultima parola mai
        let mut c = p[i].chars();
        let nome = c.next().is_some_and(char::is_uppercase) && c.clone().count() >= 3 && c.all(char::is_lowercase);
        if i + 1 < p.len() && nome && !RESTA.contains(&p[i].as_str()) {
            p[i] = p[i].chars().take(1).chain(['.']).collect();
        }
    }
    let s = p.join(" ");
    if lungo(&s) <= MAX {
        s
    } else {
        mozza(&s)
    }
}

/// «A1», «SS 18», «SP12»: la sigla di una strada, con o senza spazio.
pub fn sigla(x: &str, spazio: bool) -> bool {
    ["NSA", "SS", "SP", "SR", "RA", "SC", "A", "E"].iter().any(|p| {
        x.strip_prefix(p).is_some_and(|r| {
            let r = if spazio { r.strip_prefix(char::is_whitespace).unwrap_or(r) } else { r };
            r.starts_with(|c: char| c.is_ascii_digit())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomi_sulle_targhe() {
        assert_eq!(taglia("Via Roma"), "Via Roma");
        assert_eq!(taglia("Via Giovanni Battista Grassi Professore"), "Via G. B. Grassi Professore");
        assert_eq!(taglia("Viale Alcide De Gasperi e dei Costituenti"), "V.le A. De G. e dei Costituenti");
        assert_eq!(taglia("Chiesa dei Santi Filippo e Giacomo Apostoli"), "Chiesa dei SS. Filippo");
        assert!(taglia(&"è".repeat(80)).chars().count() <= 32);
        assert!(sigla("SS18", false) && sigla("SS 18", true) && !sigla("SS 18", false) && !sigla("Aurelia", true));
    }
}
