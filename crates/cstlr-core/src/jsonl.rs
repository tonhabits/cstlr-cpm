use crate::kg::{fact_evidence_hash, validate_fact_fields, Fact};
use crate::trace::json_escape;
use std::collections::BTreeMap;

pub fn fact_to_jsonl(fact: &Fact) -> String {
    format!(
        "{{\"subject\":{},\"predicate\":{},\"object\":{},\"source\":{},\"time\":{},\"evidence_hash\":{}}}",
        json_escape(&fact.subject),
        json_escape(&fact.predicate),
        json_escape(&fact.object),
        json_escape(&fact.source),
        json_escape(&fact.time),
        json_escape(&fact.evidence_hash)
    )
}

fn parse_json_string(input: &str, pos: &mut usize) -> Result<String, String> {
    let bytes = input.as_bytes();
    if *pos >= bytes.len() || bytes[*pos] != b'"' {
        return Err("string JSON diharapkan".to_string());
    }
    *pos += 1;
    let mut out = String::new();
    while *pos < bytes.len() {
        let b = bytes[*pos];
        if b == b'"' {
            *pos += 1;
            return Ok(out);
        }
        if b == b'\\' {
            *pos += 1;
            if *pos >= bytes.len() {
                return Err("escape terpotong".to_string());
            }
            match bytes[*pos] {
                b'"' => out.push('"'),
                b'\\' => out.push('\\'),
                b'/' => out.push('/'),
                b'n' => out.push('\n'),
                b'r' => out.push('\r'),
                b't' => out.push('\t'),
                b'b' => out.push('\u{0008}'),
                b'f' => out.push('\u{000c}'),
                b'u' => {
                    if *pos + 4 >= bytes.len() {
                        return Err("escape unicode terpotong".to_string());
                    }
                    let hex = &input[*pos + 1..*pos + 5];
                    let code = u32::from_str_radix(hex, 16).map_err(|_| format!("escape unicode tidak valid: \\u{}", hex))?;
                    let ch = char::from_u32(code).ok_or_else(|| format!("escape unicode tidak valid: \\u{}", hex))?;
                    out.push(ch);
                    *pos += 4;
                }
                other => return Err(format!("escape tidak dikenal: \\{}", other as char)),
            }
            *pos += 1;
        } else if b < 0x20 {
            return Err("kontrol karakter mentah di string JSON".to_string());
        } else {
            let ch = input[*pos..].chars().next().ok_or_else(|| "string JSON tidak valid".to_string())?;
            out.push(ch);
            *pos += ch.len_utf8();
        }
    }
    Err("string JSON tidak ditutup".to_string())
}

pub fn parse_json_object(line: &str) -> Result<BTreeMap<String, String>, String> {
    let s = line.trim();
    let mut pos = 0usize;
    let bytes = s.as_bytes();
    if bytes.first() != Some(&b'{') {
        return Err("objek JSON harus dimulai {".to_string());
    }
    pos += 1;
    let mut map = BTreeMap::new();
    loop {
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos < bytes.len() && bytes[pos] == b'}' {
            pos += 1;
            break;
        }
        let key = parse_json_string(s, &mut pos)?;
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos >= bytes.len() || bytes[pos] != b':' {
            return Err("tanda : diharapkan".to_string());
        }
        pos += 1;
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        let value = parse_json_string(s, &mut pos)?;
        if map.insert(key.clone(), value).is_some() {
            return Err(format!("kunci ganda: {}", key));
        }
        while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        if pos < bytes.len() && bytes[pos] == b',' {
            pos += 1;
            continue;
        }
        if pos < bytes.len() && bytes[pos] == b'}' {
            pos += 1;
            break;
        }
        return Err("tanda , atau } diharapkan".to_string());
    }
    if !s[pos..].trim().is_empty() {
        return Err("teks berlebih setelah objek JSON".to_string());
    }
    Ok(map)
}

fn required<'a>(map: &'a BTreeMap<String, String>, key: &str) -> Result<&'a str, String> {
    map.get(key).map(|s| s.as_str()).ok_or_else(|| format!("field wajib hilang: {}", key))
}

pub fn parse_fact_jsonl_line(line: &str) -> Result<Fact, String> {
    let map = parse_json_object(line)?;
    for key in map.keys() {
        match key.as_str() {
            "subject" | "predicate" | "object" | "source" | "time" | "evidence_hash" => {}
            other => return Err(format!("field tidak dikenal: {}", other)),
        }
    }
    let subject = required(&map, "subject")?;
    let predicate = required(&map, "predicate")?;
    let object = required(&map, "object")?;
    let source = required(&map, "source")?;
    let time = required(&map, "time")?;
    validate_fact_fields(subject, predicate, object, source, time)?;
    let expected = fact_evidence_hash(subject, predicate, object, source, time);
    if let Some(given) = map.get("evidence_hash") {
        if given != &expected {
            return Err(format!("evidence_hash tidak cocok (harap {}, dapat {})", expected, given));
        }
    }
    Ok(Fact {
        subject: subject.to_string(),
        predicate: predicate.to_string(),
        object: object.to_string(),
        source: source.to_string(),
        time: time.to_string(),
        evidence_hash: expected,
    })
}

fn check_keys(map: &BTreeMap<String, String>, allowed: &[&str]) -> Result<(), String> {
    for key in map.keys() {
        if !allowed.contains(&key.as_str()) {
            return Err(format!("field tidak dikenal untuk format ini: {}", key));
        }
    }
    Ok(())
}

pub fn rb1_jsonl_to_fact(line: &str, source: &str, time: &str) -> Result<Fact, String> {
    let map = parse_json_object(line)?;
    check_keys(&map, &["instruction", "numbers"])?;
    let instruction = required(&map, "instruction")?;
    let numbers = required(&map, "numbers")?;
    validate_fact_fields(instruction, "rb1_fact", numbers, source, time)?;
    Ok(Fact::new(instruction, "rb1_fact", numbers, source, time))
}

pub fn rb3_jsonl_to_fact(line: &str, source: &str, time: &str) -> Result<Fact, String> {
    let map = parse_json_object(line)?;
    let kind = required(&map, "type")?;
    match kind {
        "fact" => {
            check_keys(&map, &["type", "proposition"])?;
            let prop = required(&map, "proposition")?;
            validate_fact_fields(prop, "rb3_fact", "asserted", source, time)?;
            Ok(Fact::new(prop, "rb3_fact", "asserted", source, time))
        }
        "rule" => {
            check_keys(&map, &["type", "premises", "conclusion"])?;
            let premises = required(&map, "premises")?;
            let conclusion = required(&map, "conclusion")?;
            validate_fact_fields(conclusion, "rb3_rule", premises, source, time)?;
            Ok(Fact::new(conclusion, "rb3_rule", premises, source, time))
        }
        other => Err(format!("type rb3 tidak dikenal: {}", other)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fact_roundtrip_and_escape() {
        let fact = Fact::new("beras", "trend_accepted", "true", "tlr", "2026-12-31");
        let line = fact_to_jsonl(&fact);
        assert!(line.starts_with("{\"subject\":\"beras\",\"predicate\":\"trend_accepted\""));
        let parsed = parse_fact_jsonl_line(&line).unwrap();
        assert_eq!(parsed, fact);
        let quoted = Fact::new("a\"b", "p", "c\\d", "s", "t");
        let line2 = fact_to_jsonl(&quoted);
        assert!(line2.contains("a\\\"b"));
        assert_eq!(parse_fact_jsonl_line(&line2).unwrap(), quoted);
    }

    #[test]
    fn evidence_hash_mismatch_rejected() {
        let fact = Fact::new("a", "b", "c", "s", "t");
        let line = fact_to_jsonl(&fact);
        let bad = line.replace(&fact.evidence_hash, "0000000000000000000000000000000000000000000000000000000000000000");
        let err = parse_fact_jsonl_line(&bad).unwrap_err();
        assert!(err.contains("evidence_hash tidak cocok"), "{}", err);
    }

    #[test]
    fn missing_and_unknown_fields_rejected() {
        let err = parse_fact_jsonl_line("{\"subject\":\"a\",\"predicate\":\"b\"}").unwrap_err();
        assert!(err.contains("field wajib hilang"), "{}", err);
        let fact = Fact::new("a", "b", "c", "s", "t");
        let line = fact_to_jsonl(&fact).replace("\"time\"", "\"extra\":\"x\",\"time\"");
        let err = parse_fact_jsonl_line(&line).unwrap_err();
        assert!(err.contains("tidak dikenal"), "{}", err);
    }

    #[test]
    fn rb1_and_rb3_mapping() {
        let f = rb1_jsonl_to_fact("{\"instruction\":\"jumlahkan\",\"numbers\":\"2 3\"}", "rb1", "t0").unwrap();
        assert_eq!(f.predicate, "rb1_fact");
        assert_eq!(f.subject, "jumlahkan");
        assert_eq!(f.object, "2 3");
        let f = rb3_jsonl_to_fact("{\"type\":\"fact\",\"proposition\":\"biology:bird\"}", "rb3", "t0").unwrap();
        assert_eq!(f.predicate, "rb3_fact");
        assert_eq!(f.object, "asserted");
        let r = rb3_jsonl_to_fact("{\"type\":\"rule\",\"premises\":\"a,b\",\"conclusion\":\"c\"}", "rb3", "t0").unwrap();
        assert_eq!(r.predicate, "rb3_rule");
        assert_eq!(r.subject, "c");
        assert_eq!(r.object, "a,b");
        let err = rb3_jsonl_to_fact("{\"type\":\"lain\",\"x\":\"y\"}", "rb3", "t0").unwrap_err();
        assert!(err.contains("tidak dikenal"), "{}", err);
    }

    #[test]
    fn invalid_json_rejected() {
        assert!(parse_json_object("{").is_err());
        assert!(parse_json_object("[]").is_err());
        assert!(parse_json_object("{\"a\":1}").is_err());
        assert!(parse_json_object("{\"a\":\"x\"} sisa").is_err());
    }
}
