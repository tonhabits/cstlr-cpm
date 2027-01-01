use crate::{TrendInput, WindowSample};
use cstlr_core::kg::{validate_fact_fields, Fact};
use std::collections::BTreeMap;

pub const INPUT_PREDICATES: [&str; 2] = ["tlr_sample", "tlr_text"];

pub fn inputs_to_kg_facts(inputs: &[TrendInput], source: &str, time: &str) -> Result<Vec<Fact>, String> {
    if source.trim().is_empty() {
        return Err("source kosong".to_string());
    }
    if time.trim().is_empty() {
        return Err("time kosong".to_string());
    }
    let mut facts = Vec::new();
    for input in inputs {
        for s in &input.samples {
            if s.source.is_empty() || s.source.contains(';') || s.source.contains(' ') {
                return Err(format!("source sampel tidak valid: {:?}", s.source));
            }
            if !s.count.is_finite() || !s.total.is_finite() || s.count < 0.0 || s.total <= 0.0 || s.count > s.total {
                return Err(format!("count/total di luar rentang untuk {}", input.keyword));
            }
            let object = format!("{};{};{};{}", s.window, s.source, s.count, s.total);
            validate_fact_fields(&input.keyword, "tlr_sample", &object, source, time)?;
            facts.push(Fact::new(&input.keyword, "tlr_sample", &object, source, time));
        }
        if !input.tokens.is_empty() {
            let object = input.tokens.join(" ");
            validate_fact_fields(&input.keyword, "tlr_text", &object, source, time)?;
            facts.push(Fact::new(&input.keyword, "tlr_text", &object, source, time));
        }
    }
    Ok(facts)
}

pub fn kg_facts_to_inputs(facts: &[Fact]) -> Result<Vec<TrendInput>, String> {
    let mut map: BTreeMap<String, TrendInput> = BTreeMap::new();
    for fact in facts {
        match fact.predicate.as_str() {
            "tlr_sample" => {
                let parts: Vec<&str> = fact.object.split(';').collect();
                if parts.len() != 4 {
                    return Err(format!(
                        "fakta tlr_sample butuh 4 bagian (window;source;count;total) untuk {}: {:?}",
                        fact.subject, fact.object
                    ));
                }
                let window: u32 = parts[0]
                    .parse()
                    .map_err(|_| format!("window tidak valid untuk {}: {:?}", fact.subject, parts[0]))?;
                let sample_source = parts[1].to_string();
                if sample_source.is_empty() {
                    return Err(format!("source sampel kosong untuk {}", fact.subject));
                }
                let count: f64 = parts[2]
                    .parse()
                    .map_err(|_| format!("count tidak valid untuk {}: {:?}", fact.subject, parts[2]))?;
                let total: f64 = parts[3]
                    .parse()
                    .map_err(|_| format!("total tidak valid untuk {}: {:?}", fact.subject, parts[3]))?;
                if !count.is_finite() || !total.is_finite() || count < 0.0 || total <= 0.0 || count > total {
                    return Err(format!("count/total di luar rentang untuk {}", fact.subject));
                }
                map.entry(fact.subject.clone())
                    .or_insert_with(|| TrendInput { keyword: fact.subject.clone(), samples: Vec::new(), tokens: Vec::new() })
                    .samples
                    .push(WindowSample { window, source: sample_source, count, total });
            }
            "tlr_text" => {
                let entry = map
                    .entry(fact.subject.clone())
                    .or_insert_with(|| TrendInput { keyword: fact.subject.clone(), samples: Vec::new(), tokens: Vec::new() });
                for t in fact.object.split_whitespace() {
                    entry.tokens.push(t.to_string());
                }
            }
            _ => {}
        }
    }
    let mut out: Vec<TrendInput> = map.into_values().collect();
    for input in &mut out {
        input.samples.sort_by(|a, b| (a.window, &a.source).cmp(&(b.window, &b.source)));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{analyze, parse_tsv, AnalyzeParams};

    const SAMPLE: &str = "\
W | 0 | beras | a | 1 | 10
W | 0 | beras | b | 1 | 10
W | 0 | beras | c | 1 | 10
W | 1 | beras | a | 9 | 10
W | 1 | beras | b | 8 | 10
W | 1 | beras | c | 1 | 10
T | beras | harga beras naik di pasar tradisional jakarta selama minggu kedua desember menurut data bmkg
W | 0 | sepi | a | 2 | 10
W | 0 | sepi | b | 2 | 10
T | sepi | laporan mingguan menunjukkan kondisi pasar stabil
";

    #[test]
    fn round_trip_matches_tsv_analysis() {
        let inputs = parse_tsv(SAMPLE).unwrap();
        let facts = inputs_to_kg_facts(&inputs, "cstlr-test", "2027-01-01T00:00:00Z").unwrap();
        assert_eq!(facts.len(), 10);
        let back = kg_facts_to_inputs(&facts).unwrap();
        assert_eq!(back.len(), 2);
        for (orig, rt) in inputs.iter().zip(back.iter()) {
            assert_eq!(orig.keyword, rt.keyword);
            assert_eq!(orig.samples, rt.samples);
            assert_eq!(orig.tokens, rt.tokens);
            let params = AnalyzeParams::default();
            assert_eq!(analyze(orig, &params).unwrap().canonical_json(), analyze(rt, &params).unwrap().canonical_json());
        }
    }

    #[test]
    fn rejects_malformed_sample_facts() {
        let bad = Fact::new("beras", "tlr_sample", "0;a;1", "s", "t");
        assert!(kg_facts_to_inputs(&[bad]).is_err());
        let bad2 = Fact::new("beras", "tlr_sample", "0;a;x;10", "s", "t");
        assert!(kg_facts_to_inputs(&[bad2]).is_err());
        let bad3 = Fact::new("beras", "tlr_sample", "0;a;11;10", "s", "t");
        assert!(kg_facts_to_inputs(&[bad3]).is_err());
        let bad4 = Fact::new("beras", "tlr_sample", "0;a;1;0", "s", "t");
        assert!(kg_facts_to_inputs(&[bad4]).is_err());
    }

    #[test]
    fn rejects_bad_sources_and_empty_fields() {
        let inputs = parse_tsv(SAMPLE).unwrap();
        assert!(inputs_to_kg_facts(&inputs, " ", "t").is_err());
        assert!(inputs_to_kg_facts(&inputs, "s", "").is_err());
        let mut bad = inputs.clone();
        bad[0].samples[0].source = "a;b".to_string();
        assert!(inputs_to_kg_facts(&bad, "s", "t").is_err());
        let mut bad2 = inputs.clone();
        bad2[0].samples[0].source = "a b".to_string();
        assert!(inputs_to_kg_facts(&bad2, "s", "t").is_err());
    }
}
