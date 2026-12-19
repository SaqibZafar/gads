//! A small JSON reader for the web services the widgets use. It reads; it does not write.
#[derive(Clone, Debug, PartialEq)]
pub enum J { Null, Bool(bool), Num(f64), Str(String), Arr(Vec<J>), Obj(Vec<(String, J)>) }
static NULL: J = J::Null;
impl J {
    /// Parses a whole document. Returns None when it is not valid JSON.
    pub fn parse(s: &str) -> Option<J> {
        let b = s.as_bytes();
        let mut i = 0;
        let v = value(b, &mut i, 0)?;
        ws(b, &mut i);
        (i == b.len()).then_some(v)
    }
    /// A field of an object; `Null` when missing, so lookups can be chained: `j.get("a").get("b").num()`.
    pub fn get(&self, k: &str) -> &J { match self { J::Obj(o) => o.iter().find(|e| e.0 == k).map_or(&NULL, |e| &e.1), _ => &NULL } }
    /// An item of an array; `Null` when out of range.
    pub fn at(&self, i: usize) -> &J { match self { J::Arr(a) => a.get(i).unwrap_or(&NULL), _ => &NULL } }
    pub fn arr(&self) -> &[J] { match self { J::Arr(a) => a, _ => &[] } }
    pub fn num(&self) -> Option<f64> { match self { J::Num(n) => Some(*n), J::Str(s) => s.trim().parse().ok(), _ => None } }
    pub fn str(&self) -> Option<&str> { match self { J::Str(s) => Some(s), _ => None } }
    pub fn bool(&self) -> Option<bool> { match self { J::Bool(b) => Some(*b), _ => None } }
}
fn ws(b: &[u8], i: &mut usize) { while *i < b.len() && matches!(b[*i], b' ' | b'\n' | b'\r' | b'\t') { *i += 1; } }
fn value(b: &[u8], i: &mut usize, depth: u32) -> Option<J> {
    if depth > 64 { return None; } // a hostile document can't overflow the stack
    ws(b, i);
    match *b.get(*i)? {
        b'{' => {
            *i += 1;
            let mut o = vec![];
            loop {
                ws(b, i);
                if *b.get(*i)? == b'}' { *i += 1; return Some(J::Obj(o)); }
                if !o.is_empty() { if b[*i] != b',' { return None; } *i += 1; ws(b, i); }
                let k = string(b, i)?;
                ws(b, i);
                if *b.get(*i)? != b':' { return None; }
                *i += 1;
                o.push((k, value(b, i, depth + 1)?));
            }
        }
        b'[' => {
            *i += 1;
            let mut a = vec![];
            loop {
                ws(b, i);
                if *b.get(*i)? == b']' { *i += 1; return Some(J::Arr(a)); }
                if !a.is_empty() { if b[*i] != b',' { return None; } *i += 1; }
                a.push(value(b, i, depth + 1)?);
            }
        }
        b'"' => string(b, i).map(J::Str),
        b't' if b[*i..].starts_with(b"true") => { *i += 4; Some(J::Bool(true)) }
        b'f' if b[*i..].starts_with(b"false") => { *i += 5; Some(J::Bool(false)) }
        b'n' if b[*i..].starts_with(b"null") => { *i += 4; Some(J::Null) }
        _ => {
            let s = *i;
            while *i < b.len() && matches!(b[*i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') { *i += 1; }
            std::str::from_utf8(&b[s..*i]).ok()?.parse().ok().map(J::Num)
        }
    }
}
fn string(b: &[u8], i: &mut usize) -> Option<String> {
    if *b.get(*i)? != b'"' { return None; }
    *i += 1;
    let mut out: Vec<u8> = vec![];
    loop {
        match *b.get(*i)? {
            b'"' => { *i += 1; return String::from_utf8(out).ok(); }
            b'\\' => {
                *i += 1;
                let c = *b.get(*i)?;
                *i += 1;
                let ch = match c {
                    b'n' => '\n', b't' => '\t', b'r' => '\r', b'b' => '\u{8}', b'f' => '\u{c}',
                    b'u' => {
                        let hex = |i: &mut usize| -> Option<u32> { let h = std::str::from_utf8(b.get(*i..*i + 4)?).ok()?; *i += 4; u32::from_str_radix(h, 16).ok() };
                        let mut u = hex(i)?;
                        // A pair of \u escapes makes one character outside the basic plane.
                        if (0xD800..0xDC00).contains(&u) {
                            let back = *i;
                            let lo = if b.get(*i..*i + 2) == Some(b"\\u") { *i += 2; hex(i) } else { None };
                            match lo { Some(lo) if (0xDC00..0xE000).contains(&lo) => u = 0x10000 + ((u - 0xD800) << 10) + (lo - 0xDC00), _ => { *i = back; u = 0xFFFD } }
                        }
                        char::from_u32(u).unwrap_or('\u{FFFD}')
                    }
                    o => o as char,
                };
                out.extend(ch.encode_utf8(&mut [0; 4]).as_bytes());
            }
            c => { out.push(c); *i += 1; }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::J;
    #[test]
    fn reads_nested_values() {
        let j = J::parse(r#"{"a": {"b": [1, 2.5, -3e2]}, "s": "x\ny \u00e9 \ud83d\ude00", "t": true, "n": null}"#).unwrap();
        assert_eq!(j.get("a").get("b").at(1).num(), Some(2.5));
        assert_eq!(j.get("a").get("b").at(2).num(), Some(-300.0));
        assert_eq!(j.get("s").str(), Some("x\ny é 😀"));
        assert_eq!(j.get("t").bool(), Some(true));
        assert_eq!(j.get("missing").get("deeper").num(), None);
        assert_eq!(j.get("a").get("b").arr().len(), 3);
    }
    #[test]
    fn rejects_bad_input() {
        for s in ["", "{", "[1,", "{\"a\" 1}", "[1 2]", "tru", "{\"a\":1} x"] { assert!(J::parse(s).is_none(), "{s}"); }
        assert!(J::parse(&"[".repeat(500)).is_none());
        // Half of a pair, or a pair whose second half is not one, becomes the replacement character.
        assert_eq!(J::parse(r#""\ud83d\u0041""#).and_then(|j| j.str().map(str::to_string)).as_deref(), Some("\u{FFFD}A"));
        assert_eq!(J::parse(r#""\ud83d""#).and_then(|j| j.str().map(str::to_string)).as_deref(), Some("\u{FFFD}"));
    }
}
