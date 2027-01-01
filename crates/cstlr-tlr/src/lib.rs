pub mod antislop;
pub mod kg_io;
pub mod kleinberg;
pub mod to_kg;
pub mod zscore;

use antislop::{check_tokens, AntiSlopParams};
use cstlr_core::sha256::sha256_hex;
use kleinberg::{kleinberg_burst, KleinbergParams};
use std::collections::{BTreeMap, BTreeSet};
use zscore::{zscore_sources, SourceCount};
pub use kg_io::{inputs_to_kg_facts, kg_facts_to_inputs, INPUT_PREDICATES as TLR_KG_INPUT_PREDICATES};
pub use to_kg::{results_to_kg_facts, to_kg_facts, RULES as TLR_KG_RULES};

#[derive(Clone, Debug, PartialEq)]
pub struct WindowSample {
    pub window: u32,
    pub source: String,
    pub count: f64,
    pub total: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrendInput {
    pub keyword: String,
    pub samples: Vec<WindowSample>,
    pub tokens: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnalyzeParams {
    pub z_min: f64,
    pub k: usize,
    pub kleinberg: KleinbergParams,
    pub antislop: AntiSlopParams,
}

impl Default for AnalyzeParams {
    fn default() -> Self {
        AnalyzeParams {
            z_min: 0.5,
            k: 2,
            kleinberg: KleinbergParams::default(),
            antislop: AntiSlopParams::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrendResult {
    pub keyword: String,
    pub windows: Vec<u32>,
    pub burst_levels: Vec<u8>,
    pub validated: bool,
    pub validated_windows: Vec<u32>,
    pub max_z: f64,
    pub sources: Vec<String>,
    pub entropy_bits: f64,
    pub ttr: f64,
    pub accepted: bool,
    pub reasons: Vec<String>,
    pub evidence_hash: String,
}

impl TrendResult {
    pub fn burst_string(&self) -> String {
        self.burst_levels.iter().map(|l| if *l == 1 { '1' } else { '0' }).collect()
    }

    pub fn canonical_json(&self) -> String {
        let windows = self
            .windows
            .iter()
            .map(|w| w.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let vw = self
            .validated_windows
            .iter()
            .map(|w| w.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let sources = self
            .sources
            .iter()
            .map(|s| cstlr_core::trace::json_escape(s))
            .collect::<Vec<_>>()
            .join(",");
        let reasons = self
            .reasons
            .iter()
            .map(|s| cstlr_core::trace::json_escape(s))
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "{{\"keyword\":{},\"windows\":[{}],\"burst_levels\":\"{}\",\"validated\":{},\"validated_windows\":[{}],\"max_z\":{:.4},\"sources\":[{}],\"entropy_bits\":{:.4},\"ttr\":{:.4},\"accepted\":{},\"reasons\":[{}],\"evidence_hash\":\"{}\"}}",
            cstlr_core::trace::json_escape(&self.keyword),
            windows,
            self.burst_string(),
            self.validated,
            vw,
            self.max_z,
            sources,
            self.entropy_bits,
            self.ttr,
            self.accepted,
            reasons,
            self.evidence_hash
        )
    }
}

pub fn evidence_hash(input: &TrendInput) -> String {
    let mut samples = input.samples.clone();
    samples.sort_by(|a, b| (a.window, &a.source).cmp(&(b.window, &b.source)));
    let mut buf = String::new();
    buf.push_str("keyword=");
    buf.push_str(&input.keyword);
    buf.push('\n');
    for s in &samples {
        buf.push_str(&format!(
            "w={}|s={}|c={:016x}|t={:016x}\n",
            s.window,
            s.source,
            s.count.to_bits(),
            s.total.to_bits()
        ));
    }
    buf.push_str("tokens=");
    buf.push_str(&input.tokens.join(" "));
    buf.push('\n');
    sha256_hex(buf.as_bytes())
}

pub fn analyze(input: &TrendInput, params: &AnalyzeParams) -> Result<TrendResult, String> {
    let mut by_window: BTreeMap<u32, Vec<SourceCount>> = BTreeMap::new();
    for s in &input.samples {
        by_window.entry(s.window).or_default().push(SourceCount {
            source: s.source.clone(),
            count: s.count,
            total: s.total,
        });
    }
    let mut windows = Vec::new();
    let mut validated_windows = Vec::new();
    let mut sources: BTreeSet<String> = BTreeSet::new();
    let mut max_z = 0.0f64;
    let mut counts: Vec<u64> = Vec::new();
    for (window, samples) in &by_window {
        windows.push(*window);
        let zr = zscore_sources(samples, params.z_min)?;
        if zr.max_z > max_z {
            max_z = zr.max_z;
        }
        if zr.above.len() >= params.k {
            validated_windows.push(*window);
            for s in &zr.above {
                sources.insert(s.clone());
            }
        }
        let agg: f64 = samples.iter().map(|s| s.count).sum();
        counts.push(agg.round().max(0.0) as u64);
    }
    let burst_levels = kleinberg_burst(&counts, &params.kleinberg);
    let slop = check_tokens(&input.tokens, &params.antislop);
    let validated = !validated_windows.is_empty();
    Ok(TrendResult {
        keyword: input.keyword.clone(),
        windows,
        burst_levels,
        validated,
        validated_windows,
        max_z,
        sources: sources.into_iter().collect(),
        entropy_bits: slop.entropy_bits,
        ttr: slop.ttr,
        accepted: validated && slop.accepted,
        reasons: slop.reasons,
        evidence_hash: evidence_hash(input),
    })
}

pub fn parse_tsv(text: &str) -> Result<Vec<TrendInput>, String> {
    let mut map: BTreeMap<String, TrendInput> = BTreeMap::new();
    for (idx, raw) in text.lines().enumerate() {
        let lineno = idx + 1;
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split('|').map(|f| f.trim()).collect();
        if fields.is_empty() {
            continue;
        }
        match fields[0] {
            "W" => {
                if fields.len() != 6 {
                    return Err(format!("baris {}: baris W butuh 6 field (W | window | keyword | source | count | total)", lineno));
                }
                let window: u32 = fields[1]
                    .parse()
                    .map_err(|_| format!("baris {}: window tidak valid {:?}", lineno, fields[1]))?;
                let keyword = fields[2].to_string();
                let source = fields[3].to_string();
                if keyword.is_empty() || source.is_empty() {
                    return Err(format!("baris {}: keyword/source kosong", lineno));
                }
                let count: f64 = fields[4]
                    .parse()
                    .map_err(|_| format!("baris {}: count tidak valid {:?}", lineno, fields[4]))?;
                let total: f64 = fields[5]
                    .parse()
                    .map_err(|_| format!("baris {}: total tidak valid {:?}", lineno, fields[5]))?;
                if !count.is_finite() || !total.is_finite() || count < 0.0 || total <= 0.0 || count > total {
                    return Err(format!("baris {}: count/total di luar rentang", lineno));
                }
                let entry = map.entry(keyword.clone()).or_insert_with(|| TrendInput {
                    keyword,
                    samples: Vec::new(),
                    tokens: Vec::new(),
                });
                entry.samples.push(WindowSample { window, source, count, total });
            }
            "T" => {
                if fields.len() < 3 {
                    return Err(format!("baris {}: baris T butuh minimal 3 field (T | keyword | tokens)", lineno));
                }
                let keyword = fields[1].to_string();
                if keyword.is_empty() {
                    return Err(format!("baris {}: keyword kosong", lineno));
                }
                let rest = fields[2..].join(" ");
                let entry = map.entry(keyword.clone()).or_insert_with(|| TrendInput {
                    keyword,
                    samples: Vec::new(),
                    tokens: Vec::new(),
                });
                for t in rest.split_whitespace() {
                    entry.tokens.push(t.to_string());
                }
            }
            other => {
                return Err(format!("baris {}: tag tidak dikenal {:?} (pakai W atau T)", lineno, other));
            }
        }
    }
    Ok(map.into_values().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
# komentar
W | 0 | beras | a | 1 | 10
W | 0 | beras | b | 1 | 10
W | 0 | beras | c | 1 | 10
W | 1 | beras | a | 9 | 10
W | 1 | beras | b | 8 | 10
W | 1 | beras | c | 1 | 10
T | beras | harga beras naik di pasar tradisional jakarta selama minggu kedua desember menurut data bmkg
";

    #[test]
    fn parse_and_analyze() {
        let inputs = parse_tsv(SAMPLE).unwrap();
        assert_eq!(inputs.len(), 1);
        assert_eq!(inputs[0].keyword, "beras");
        assert_eq!(inputs[0].samples.len(), 6);
        assert_eq!(inputs[0].tokens.len(), 14);
        let res = analyze(&inputs[0], &AnalyzeParams::default()).unwrap();
        assert_eq!(res.windows, vec![0, 1]);
        assert_eq!(res.validated_windows, vec![1]);
        assert!(res.validated);
        assert!(res.accepted, "reasons={:?}", res.reasons);
        assert_eq!(res.sources, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(res.burst_string().len(), 2);
        assert!(res.evidence_hash.len() == 64);
    }

    #[test]
    fn order_invariant_evidence_hash() {
        let mut a = TrendInput {
            keyword: "x".to_string(),
            samples: vec![
                WindowSample { window: 1, source: "b".to_string(), count: 2.0, total: 4.0 },
                WindowSample { window: 0, source: "a".to_string(), count: 1.0, total: 4.0 },
            ],
            tokens: vec!["satu".to_string(), "dua".to_string()],
        };
        let h1 = evidence_hash(&a);
        a.samples.reverse();
        assert_eq!(h1, evidence_hash(&a));
    }

    #[test]
    fn slop_rejected_even_if_validated() {
        let mut input = parse_tsv(SAMPLE).unwrap().remove(0);
        input.tokens = vec!["a".to_string(); 10];
        let res = analyze(&input, &AnalyzeParams::default()).unwrap();
        assert!(res.validated);
        assert!(!res.accepted);
        assert!(!res.reasons.is_empty());
    }

    #[test]
    fn invalid_tsv_errors() {
        assert!(parse_tsv("W | x | k | s | 1 | 10").is_err());
        assert!(parse_tsv("W | 0 | k | s | 11 | 10").is_err());
        assert!(parse_tsv("Z | 0 | k").is_err());
        assert!(parse_tsv("T | k").is_err());
    }
}
