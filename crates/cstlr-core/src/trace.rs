use crate::sha256::sha256_hex;

pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    pub seq: u64,
    pub kind: String,
    pub payload: String,
    pub prev_hash: String,
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TraceSummary {
    pub steps: usize,
    pub head: String,
}

pub fn hash_step(seq: u64, kind: &str, payload: &str, prev_hash: &str) -> String {
    let material = format!("{}\n{}\n{}\n{}\n", seq, kind, payload, prev_hash);
    sha256_hex(material.as_bytes())
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

pub fn record_to_line(rec: &Record) -> String {
    format!(
        "{{\"seq\":{},\"kind\":{},\"payload\":{},\"prev_hash\":\"{}\",\"hash\":\"{}\"}}",
        rec.seq,
        json_escape(&rec.kind),
        json_escape(&rec.payload),
        rec.prev_hash,
        rec.hash
    )
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(s: &'a str) -> Self {
        Parser { bytes: s.as_bytes(), pos: 0 }
    }

    fn expect(&mut self, lit: &str) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(lit.as_bytes()) {
            self.pos += lit.len();
            Ok(())
        } else {
            Err(format!("expected {:?} at byte {}", lit, self.pos))
        }
    }

    fn parse_u64(&mut self) -> Result<u64, String> {
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(format!("expected integer at byte {}", start));
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| e.to_string())?;
        s.parse::<u64>().map_err(|e| format!("integer {:?}: {}", s, e))
    }

    fn parse_hex(&mut self, len: usize) -> Result<String, String> {
        if self.pos + len > self.bytes.len() {
            return Err("truncated hex field".to_string());
        }
        let s = std::str::from_utf8(&self.bytes[self.pos..self.pos + len])
            .map_err(|e| e.to_string())?
            .to_string();
        if !s.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()) {
            return Err(format!("invalid lowercase hex {:?}", s));
        }
        self.pos += len;
        Ok(s)
    }

    fn parse_string(&mut self) -> Result<String, String> {
        self.expect("\"")?;
        let mut out = String::new();
        loop {
            if self.pos >= self.bytes.len() {
                return Err("unterminated string".to_string());
            }
            let b = self.bytes[self.pos];
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    if self.pos >= self.bytes.len() {
                        return Err("unterminated escape".to_string());
                    }
                    let e = self.bytes[self.pos];
                    self.pos += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            if self.pos + 4 > self.bytes.len() {
                                return Err("truncated \\u escape".to_string());
                            }
                            let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                                .map_err(|e| e.to_string())?;
                            let code = u32::from_str_radix(hex, 16)
                                .map_err(|_| format!("invalid \\u escape {:?}", hex))?;
                            self.pos += 4;
                            let ch = char::from_u32(code).ok_or("invalid unicode scalar")?;
                            out.push(ch);
                        }
                        other => return Err(format!("unsupported escape \\{}", other as char)),
                    }
                }
                _ => {
                    let start = self.pos - 1;
                    let s = std::str::from_utf8(&self.bytes[start..]).map_err(|e| e.to_string())?;
                    let ch = s.chars().next().ok_or("invalid utf-8")?;
                    self.pos = start + ch.len_utf8();
                    out.push(ch);
                }
            }
        }
    }
}

pub fn parse_line(line: &str) -> Result<Record, String> {
    let mut p = Parser::new(line);
    p.expect("{\"seq\":")?;
    let seq = p.parse_u64()?;
    p.expect(",\"kind\":")?;
    let kind = p.parse_string()?;
    p.expect(",\"payload\":")?;
    let payload = p.parse_string()?;
    p.expect(",\"prev_hash\":\"")?;
    let prev_hash = p.parse_hex(64)?;
    p.expect("\",\"hash\":\"")?;
    let hash = p.parse_hex(64)?;
    p.expect("\"}")?;
    if p.pos != p.bytes.len() {
        return Err(format!("trailing bytes after record at byte {}", p.pos));
    }
    Ok(Record { seq, kind, payload, prev_hash, hash })
}

pub struct Trace {
    records: Vec<Record>,
    head: String,
}

impl Default for Trace {
    fn default() -> Self {
        Self::new()
    }
}

impl Trace {
    pub fn new() -> Self {
        Trace { records: Vec::new(), head: GENESIS_HASH.to_string() }
    }

    pub fn append(&mut self, kind: &str, payload: &str) -> &Record {
        let seq = self.records.len() as u64;
        let prev_hash = self.head.clone();
        let hash = hash_step(seq, kind, payload, &prev_hash);
        self.records.push(Record {
            seq,
            kind: kind.to_string(),
            payload: payload.to_string(),
            prev_hash,
            hash: hash.clone(),
        });
        self.head = hash;
        self.records.last().unwrap()
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }

    pub fn head(&self) -> &str {
        &self.head
    }

    pub fn to_jsonl(&self) -> String {
        let mut out = String::new();
        for rec in &self.records {
            out.push_str(&record_to_line(rec));
            out.push('\n');
        }
        out
    }

    pub fn verify_jsonl(text: &str) -> Result<TraceSummary, String> {
        let mut prev = GENESIS_HASH.to_string();
        let mut steps: usize = 0;
        if !text.is_empty() && !text.ends_with('\n') {
            return Err("berkas trace harus diakhiri newline".to_string());
        }
        for (idx, line) in text.lines().enumerate() {
            let lineno = idx + 1;
            if line.is_empty() {
                return Err(format!("baris {}: baris kosong", lineno));
            }
            let rec = parse_line(line).map_err(|e| format!("baris {}: {}", lineno, e))?;
            if rec.seq != idx as u64 {
                return Err(format!("baris {}: seq {} != {}", lineno, rec.seq, idx));
            }
            if rec.prev_hash != prev {
                return Err(format!(
                    "baris {}: prev_hash {} != {}", lineno, rec.prev_hash, prev
                ));
            }
            let expected = hash_step(rec.seq, &rec.kind, &rec.payload, &rec.prev_hash);
            if rec.hash != expected {
                return Err(format!("baris {}: hash {} != {}", lineno, rec.hash, expected));
            }
            prev = rec.hash;
            steps += 1;
        }
        Ok(TraceSummary { steps, head: prev })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn genesis_and_chain() {
        let mut t = Trace::new();
        assert_eq!(t.head(), GENESIS_HASH);
        let first = t.append("input", "fakta: hujan turun").clone();
        assert_eq!(first.seq, 0);
        assert_eq!(first.prev_hash, GENESIS_HASH);
        let second = t.append("rule", "jika hujan maka permukaan basah").clone();
        assert_eq!(second.prev_hash, first.hash);
        let jsonl = t.to_jsonl();
        let summary = Trace::verify_jsonl(&jsonl).unwrap();
        assert_eq!(summary.steps, 2);
        assert_eq!(summary.head, second.hash);
    }

    #[test]
    fn roundtrip_escapes() {
        let mut t = Trace::new();
        t.append("input", "kutip \"x\" \\ baris\nbaru\ttab \u{0001}");
        let jsonl = t.to_jsonl();
        let summary = Trace::verify_jsonl(&jsonl).unwrap();
        assert_eq!(summary.steps, 1);
        let rec = parse_line(jsonl.lines().next().unwrap()).unwrap();
        assert_eq!(rec.payload, "kutip \"x\" \\ baris\nbaru\ttab \u{0001}");
    }

    #[test]
    fn tamper_detected() {
        let mut t = Trace::new();
        t.append("input", "a");
        t.append("rule", "b");
        let jsonl = t.to_jsonl();
        let tampered = jsonl.replacen("\"payload\":\"b\"", "\"payload\":\"c\"", 1);
        assert!(Trace::verify_jsonl(&tampered).is_err());
        let bad_prev = jsonl.replacen(&GENESIS_HASH, &"1".repeat(64), 1);
        assert!(Trace::verify_jsonl(&bad_prev).is_err());
    }

    #[test]
    fn empty_trace() {
        let summary = Trace::verify_jsonl("").unwrap();
        assert_eq!(summary.steps, 0);
        assert_eq!(summary.head, GENESIS_HASH);
    }
}
