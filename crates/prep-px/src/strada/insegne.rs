//! Le insegne a oggetto: una tazza per il bar, una forchetta per il ristorante, le forbici dal
//! parrucchiere. Si capiscono di corsa, senza leggere. Disegni del genere, mai marchi.

use super::muri::luce;
use crate::canvas::{rgb, Frame};
use crate::sol::{Sky, EM};

/// Quale disegno spetta a un posto.
pub fn quale(k: &str) -> usize {
    match k {
        "bar" => 0,
        "pub" => 1,
        "ristorante" => 2,
        "pizzeria" => 3,
        "gelateria" => 4,
        "panetteria" => 5,
        "pasticceria" => 6,
        "farmacia" | "ospedale" => 7,
        "supermercato" | "centro_commerciale" | "mercato" | "alimentari" => 8,
        "enoteca" => 9,
        "libreria" | "biblioteca" | "scuola" | "universita" => 10,
        "cartoleria" | "edicola" => 11,
        "tabacchi" => 12,
        "abbigliamento" | "calzature" => 13,
        "parrucchiere" => 14,
        "gioielleria" => 15,
        "ottica" => 16,
        "fiori" => 17,
        "ferramenta" | "officina" | "bici" | "auto" => 18,
        "elettronica" => 19,
        "banca" => 20,
        "posta" => 21,
        "hotel" => 22,
        "lavanderia" => 23,
        "cinema" | "teatro" => 24,
        "sport" | "stadio" => 25,
        "arredamento" => 26,
        "chiesa" => 28,
        "stazione" | "autostazione" => 29,
        "museo" | "municipio" | "castello" | "scavi" | "monumento" | "porta" => 30,
        _ => 27,
    }
}

#[rustfmt::skip]
const DISEGNI: [[&str; 9]; 31] = [
    // 0 tazzina
    ["..S...S..","...S.S...","WWWWWWW..","WNNNNNWWW","WWWWWWW.W","WWWWWWWWW",".WWWWW...","..WWW....","LLLLLLL.."],
    // 1 boccale
    [".WWWWW...","WWWWWWW..","WYWYWYWOO","YYYYYYY.O","YOYOYOY.O","YOYOYOY.O","YOYOYOYOO","YYYYYYY..","SSSSSSS.."],
    // 2 forchetta e coltello
    ["S.S.S..SS","S.S.S..SS","S.S.S..SS","SSSSS..SS",".SSS...SS","..S....SN","..N.....N","..N.....N","..N.....N"],
    // 3 fetta di pizza
    ["NNNNNNNNN","OOOOOOOOO","YYRRYYYYY",".YRRYGYY.",".YYYYYRR.","..YGYRR..","..YYYYY..","...YRY...","....Y...."],
    // 4 cono
    ["...PPP...","..PPPPP..",".PPWPPPP.",".PPPPPPP.","OOOOOOOOO",".OLOLOLO.","..OLOLO..","...OLO...","....O...."],
    // 5 pane
    [".........","..NNNNN..",".OOLOOLN.","OOLOOLOON","OLOOLOOON","OOOOOOOON","OOOOOOOON",".NNNNNNN.","........."],
    // 6 torta
    ["....R....","....R....","..WWWWW..",".WWWWWWW.",".PWPWPWP.",".NNNNNNN.",".WWWWWWW.",".NNNNNNN.","SSSSSSSSS"],
    // 7 croce
    ["...GGG...","...GGG...","...GGG...","GGGGGGGGG","GGGGGGGGG","GGGGGGGGG","...GGG...","...GGG...","...GGG..."],
    // 8 cesto della spesa
    ["..G.R.O..",".GGRRROO.",".GGRRROO.","NNNNNNNNN","NLNLNLNLN","NNNNNNNNN",".NLNLNLN.",".NNNNNNN.","..NNNNN.."],
    // 9 bottiglia
    ["...VV....","...VV....","...VV....","..VVVV...",".VVVVVV..",".VLLLLV..",".VLLLLV..",".VVVVVV..",".VVVVVV.."],
    // 10 libro aperto
    [".........","BWWW.WWWB","BWDWWWDWB","BWWWWWWWB","BWDDWDDWB","BWWWWWWWB","BWDWWWDWB","BBWWWWWBB","..BBBBB.."],
    // 11 matita
    ["......RR.",".....RRR.","....YSR..","...YYY...","..YYY....",".YYY.....",".LY......",".DL......","........."],
    // 12 la T dei tabacchi
    ["BBBBBBBBB","BWWWWWWWB","BWWWWWWWB","BBBWWWBBB","BBBWWWBBB","BBBWWWBBB","BBBWWWBBB","BBBWWWBBB","BBBBBBBBB"],
    // 13 maglietta
    [".CC...CC.","CCCC.CCCC","CCCCCCCCC","CCCCCCCCC","CCCCCCCCC","..CCCCC..","..CWCWC..","..CCCCC..","..CCCCC.."],
    // 14 forbici
    ["S.......S","SS.....SS",".SS...SS.","..SS.SS..","...SSS...","...RRR...",".RR...RR.","R..R.R..R",".RR...RR."],
    // 15 anello
    ["...CCC...","..CWCCC..","...CCC...","....C....","..YYYYY..",".YY...YY.",".Y.....Y.",".YY...YY.","..YYYYY.."],
    // 16 occhiali
    [".........","D.......D","D.......D","DDDD.DDDD","DCCDDDCCD","DCCD.DCCD","DDDD.DDDD",".........","........."],
    // 17 fiore
    ["..PP.PP..",".PPPPPPP.",".PPYYYPP.","..PYYYP..",".PPYYYPP.",".PPPGPPP.","..PPGPP..","...GG.G..","....GG..."],
    // 18 chiave inglese
    ["..S...S..",".SS...SS.",".SS...SS.",".SSSSSSS.","..SSSSS..","...SSS...","...SSS...","...SSS...","...SSS..."],
    // 19 schermo
    ["DDDDDDDDD","DCCCCCCCD","DCWCCCCCD","DCCCCCCCD","DCCCCCCCD","DDDDDDDDD","...DDD...","..DDDDD..","........."],
    // 20 monete
    ["...YYYY..","..YOOOOY.","..YYYYYY.",".YYYY....","YOOOOY...","YYYYYYYYY","YOOOOYOOY","YYYYYYYYY","........."],
    // 21 busta
    [".........","WWWWWWWWW","WDWWWWWDW","WWDWWWDWW","WWWDDDWWW","WWWWRWWWW","WWWWWWWWW","WWWWWWWWW","........."],
    // 22 letto
    [".........","N........","N........","NWWBBBBBB","NWWBBBBBB","NLLLLLLLN","NNNNNNNNN","N.......N","N.......N"],
    // 23 oblò
    ["WWWWWWWWW","WDWWWRWGW","WWWWWWWWW","WWWSSSWWW","WWSCCCSWW","WWSCWCSWW","WWSCCCSWW","WWWSSSWWW","WWWWWWWWW"],
    // 24 maschera
    [".........","VVVVVVVVV","VVVVVVVVV","VWDVVVDWV","VVVVVVVVV","VVVVVVVVV",".VRVVVRV.","..VRRRV..","...VVV..."],
    // 25 pallone
    ["..WWWWW..",".WWDDDWW.","WWWDDDWWW","WDWWDWWDW","DDWWWWWDD","WDWWWWWDW","WWWDWDWWW",".WWDWDWW.","..WWWWW.."],
    // 26 poltrona
    ["..OOOOO..",".OOOOOOO.",".OOOOOOO.","NNOOOOONN","NNOOOOONN","NNLLLLLNN","NNNNNNNNN","NNNNNNNNN",".D.....D."],
    // 27 borsa
    ["...NNN...","..N...N..","..N...N..",".OOOOOOO.",".OOOOOOO.",".OOLLLOO.",".OOOOOOO.",".OOOOOOO.",".OOOOOOO."],
    // 28 campanile
    ["....Y....","...YYY...","....Y....","...RRR...","..RRRRR..","..LLLLL..","..LDDDL..","..LDDDL..","..LLLLL.."],
    // 29 treno
    [".RRRRRRR.","RRRRRRRRR","RCCCRCCCR","RCCCRCCCR","RRRRRRRRR","RYRRRRRYR","RRRRRRRRR",".DDDDDDD.","..D...D.."],
    // 30 tempio
    ["....L....","..LLLLL..","LLLLLLLLL",".LLLLLLL.",".L.L.L.L.",".L.L.L.L.",".L.L.L.L.","LLLLLLLLL","LLLLLLLLL"],
];

fn tinta(c: u8) -> Option<u32> {
    Some(match c {
        b'W' => 0xfbf8ee,
        b'S' => 0xc6cfda,
        b'D' => 0x3a4250,
        b'N' => 0x8a4f2a,
        b'L' => 0xecd2a0,
        b'R' => 0xe0433a,
        b'O' => 0xee9a3c,
        b'Y' => 0xffd24a,
        b'G' => 0x2fae5e,
        b'B' => 0x2f62b8,
        b'C' => 0x5cc4e4,
        b'P' => 0xf28ab0,
        b'V' => 0x7a3a78,
        _ => return None,
    })
}

/// Il disegno `i` centrato in (x, y), `sc` pixel per punto, col suo bordo scuro: 9 punti di lato.
pub fn oggetto(fr: &mut Frame, i: usize, x: i64, y: i64, sc: i64, sky: Sky) {
    let d = &DISEGNI[i.min(DISEGNI.len() - 1)];
    let (x0, y0) = (x - 9 * sc / 2, y - 9 * sc / 2);
    for giro in 0..2 {
        for (j, r) in d.iter().enumerate() {
            for (k, c) in r.bytes().enumerate() {
                let Some(c) = tinta(c) else { continue };
                let (a, b) = (x0 + k as i64 * sc, y0 + j as i64 * sc);
                if giro == 0 {
                    fr.rect(a - 1, b, sc + 2, sc, rgb(0x15171c));
                    fr.rect(a, b - 1, sc, sc + 2, rgb(0x15171c));
                } else {
                    fr.rect(a, b, sc, sc, luce(EM | c, sky));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn i_disegni_sono_interi() {
        for d in DISEGNI {
            assert!(d.iter().all(|r| r.len() == 9 && r.bytes().all(|c| c == b'.' || tinta(c).is_some())), "{d:?}");
        }
        assert!(quale("bar") == 0 && quale("chiesa") < DISEGNI.len() && quale("boh") == 27);
    }
}
