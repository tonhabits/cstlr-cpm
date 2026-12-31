use crate::TrendResult;
use cstlr_core::kg::{validate_fact_fields, Fact};

pub const RULES: [&str; 6] = [
    "trend_accepted",
    "trend_validated",
    "trend_burst",
    "trend_max_z",
    "trend_sources",
    "trend_evidence",
];

pub fn to_kg_facts(result: &TrendResult, source: &str, time: &str) -> Result<Vec<Fact>, String> {
    if source.trim().is_empty() {
        return Err("source kosong".to_string());
    }
    if time.trim().is_empty() {
        return Err("time kosong".to_string());
    }
    let sources = if result.sources.is_empty() {
        "-".to_string()
    } else {
        result.sources.join(",")
    };
    let pairs: [(&str, String); 6] = [
        ("trend_accepted", if result.accepted { "true".to_string() } else { "false".to_string() }),
        ("trend_validated", if result.validated { "true".to_string() } else { "false".to_string() }),
        ("trend_burst", result.burst_string()),
        ("trend_max_z", format!("{:.4}", result.max_z)),
        ("trend_sources", sources),
        ("trend_evidence", result.evidence_hash.clone()),
    ];
    let mut facts = Vec::with_capacity(pairs.len());
    for (predicate, object) in pairs {
        validate_fact_fields(&result.keyword, predicate, &object, source, time)?;
        facts.push(Fact::new(&result.keyword, predicate, &object, source, time));
    }
    Ok(facts)
}

pub fn results_to_kg_facts(results: &[TrendResult], source: &str, time: &str) -> Result<Vec<Fact>, String> {
    let mut facts = Vec::new();
    for result in results {
        facts.extend(to_kg_facts(result, source, time)?);
    }
    Ok(facts)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_result() -> TrendResult {
        TrendResult {
            keyword: "beras".to_string(),
            windows: vec![0, 5],
            burst_levels: vec![0, 1],
            validated: true,
            validated_windows: vec![5],
            max_z: 0.8433,
            sources: vec!["a".to_string(), "b".to_string()],
            entropy_bits: 4.1,
            ttr: 0.8,
            accepted: true,
            reasons: Vec::new(),
            evidence_hash: "abc123".to_string(),
        }
    }

    #[test]
    fn maps_six_deterministic_facts() {
        let facts = to_kg_facts(&sample_result(), "tlr", "2026-12-31").unwrap();
        assert_eq!(facts.len(), 6);
        let lines: Vec<String> = facts.iter().map(|f| f.canonical_line()).collect();
        assert!(lines[0].starts_with("beras | trend_accepted | true | tlr | 2026-12-31 | "));
        assert!(lines[2].starts_with("beras | trend_burst | 01 | tlr | 2026-12-31 | "));
        assert!(lines[3].starts_with("beras | trend_max_z | 0.8433 | tlr | 2026-12-31 | "));
        assert!(lines[4].starts_with("beras | trend_sources | a,b | tlr | 2026-12-31 | "));
        let again = to_kg_facts(&sample_result(), "tlr", "2026-12-31").unwrap();
        assert_eq!(facts, again);
    }

    #[test]
    fn rejected_result_and_empty_sources() {
        let mut r = sample_result();
        r.accepted = false;
        r.validated = false;
        r.sources.clear();
        let facts = to_kg_facts(&r, "tlr", "t0").unwrap();
        assert_eq!(facts[0].object, "false");
        assert_eq!(facts[1].object, "false");
        assert_eq!(facts[4].object, "-");
    }

    #[test]
    fn rejects_forbidden_characters_in_fields() {
        let err = to_kg_facts(&sample_result(), "bad|source", "t0").unwrap_err();
        assert!(err.contains("terlarang"), "{}", err);
        let err = to_kg_facts(&sample_result(), "tlr", " ").unwrap_err();
        assert!(err.contains("time kosong"), "{}", err);
    }
}
