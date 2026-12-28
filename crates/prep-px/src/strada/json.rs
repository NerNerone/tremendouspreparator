//! Un lettore JSON piccolo (niente dipendenze): quanto basta per il file del tratto. Nell'app il
//! file lo può leggere anche `prep-core`: basta riempire [`super::dati::Tratto`].

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum J {
    Nullo,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(HashMap<String, J>),
}

static NULLO: J = J::Nullo;

impl J {
    /// Il campo `k` (nullo se manca o se questo non è un oggetto).
    pub fn get(&self, k: &str) -> &J {
        match self {
            J::Obj(m) => m.get(k).unwrap_or(&NULLO),
            _ => &NULLO,
        }
    }
    /// Il primo dei campi `ks` che c'è davvero.
    pub fn uno(&self, ks: &[&str]) -> &J {
        ks.iter().map(|k| self.get(k)).find(|v| **v != J::Nullo).unwrap_or(&NULLO)
    }
    pub fn num(&self) -> Option<f64> {
        match self {
            J::Num(v) => Some(*v),
            J::Str(s) => s.trim().parse().ok(),
            _ => None,
        }
    }
    pub fn str(&self) -> &str {
        match self {
            J::Str(s) => s,
            _ => "",
        }
    }
    pub fn vero(&self) -> bool {
        matches!(self, J::Bool(true)) || matches!(self, J::Num(v) if *v != 0.0)
    }
    pub fn arr(&self) -> &[J] {
        match self {
            J::Arr(v) => v,
            _ => &[],
        }
    }
}

struct L<'a> {
    b: &'a [u8],
    i: usize,
}

/// Legge un testo JSON; `None` se non è scritto bene.
pub fn leggi(s: &str) -> Option<J> {
    let mut l = L { b: s.as_bytes(), i: 0 };
    let v = l.val(0)?;
    l.sp();
    (l.i == l.b.len()).then_some(v)
}

impl L<'_> {
    fn sp(&mut self) {
        while self.b.get(self.i).is_some_and(|c| c.is_ascii_whitespace()) {
            self.i += 1;
        }
    }
    fn mangia(&mut self, c: u8) -> Option<()> {
        self.sp();
        (self.b.get(self.i) == Some(&c)).then(|| self.i += 1)
    }
    fn parola(&mut self, p: &str, v: J) -> Option<J> {
        self.b[self.i..].starts_with(p.as_bytes()).then(|| {
            self.i += p.len();
            v
        })
    }
    fn val(&mut self, prof: usize) -> Option<J> {
        if prof > 64 {
            return None;
        }
        self.sp();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut m = HashMap::new();
                if self.mangia(b'}').is_some() {
                    return Some(J::Obj(m));
                }
                loop {
                    self.sp();
                    let k = self.testo()?;
                    self.mangia(b':')?;
                    m.insert(k, self.val(prof + 1)?);
                    if self.mangia(b',').is_none() {
                        self.mangia(b'}')?;
                        return Some(J::Obj(m));
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut a = vec![];
                if self.mangia(b']').is_some() {
                    return Some(J::Arr(a));
                }
                loop {
                    a.push(self.val(prof + 1)?);
                    if self.mangia(b',').is_none() {
                        self.mangia(b']')?;
                        return Some(J::Arr(a));
                    }
                }
            }
            b'"' => self.testo().map(J::Str),
            b't' => self.parola("true", J::Bool(true)),
            b'f' => self.parola("false", J::Bool(false)),
            b'n' => self.parola("null", J::Nullo),
            _ => {
                let i0 = self.i;
                while self.b.get(self.i).is_some_and(|c| matches!(c, b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E')) {
                    self.i += 1;
                }
                let v: f64 = std::str::from_utf8(&self.b[i0..self.i]).ok()?.parse().ok()?;
                v.is_finite().then_some(J::Num(v))
            }
        }
    }
    fn hex(&mut self) -> Option<u32> {
        let h = std::str::from_utf8(self.b.get(self.i..self.i + 4)?).ok()?;
        self.i += 4;
        u32::from_str_radix(h, 16).ok()
    }
    fn testo(&mut self) -> Option<String> {
        self.mangia(b'"')?;
        let mut o: Vec<u8> = vec![];
        loop {
            let c = *self.b.get(self.i)?;
            self.i += 1;
            match c {
                b'"' => return String::from_utf8(o).ok(),
                b'\\' => {
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    let ch = match e {
                        b'n' => '\n',
                        b't' => '\t',
                        b'r' => '\r',
                        b'b' | b'f' => ' ',
                        b'u' => {
                            let mut v = self.hex()?;
                            if (0xd800..0xdc00).contains(&v) && self.b[self.i..].starts_with(b"\\u") {
                                self.i += 2;
                                let w = self.hex()?;
                                v = 0x10000 + ((v - 0xd800) << 10) + (w.wrapping_sub(0xdc00) & 0x3ff);
                            }
                            char::from_u32(v).unwrap_or('?')
                        }
                        c => c as char,
                    };
                    let mut b = [0; 4];
                    o.extend_from_slice(ch.encode_utf8(&mut b).as_bytes());
                }
                c => o.push(c),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legge_e_rifiuta() {
        let j = leggi(r#" {"a":[1,-2.5e1,true,null],"n":"Caff\u00e8 \"Rosa\"","o":{}} "#).unwrap();
        assert_eq!(j.get("a").arr()[1].num(), Some(-25.0));
        assert_eq!(j.get("n").str(), "Caffè \"Rosa\"");
        for s in ["", "{", "[1,]", "{\"a\"}", "[1] x", "\"\\u12\""] {
            assert!(leggi(s).is_none(), "{s}");
        }
    }
}
