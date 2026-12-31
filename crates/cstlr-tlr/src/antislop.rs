use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AntiSlopParams {
    pub min_tokens: usize,
    pub min_ttr: f64,
    pub min_entropy: f64,
}

impl Default for AntiSlopParams {
    fn default() -> Self {
        AntiSlopParams { min_tokens: 8, min_ttr: 0.35, min_entropy: 2.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AntiSlopResult {
    pub accepted: bool,
    pub total: usize,
    pub unique: usize,
    pub ttr: f64,
    pub entropy_bits: f64,
    pub reasons: Vec<String>,
}

pub fn shannon_entropy(counts: &[usize]) -> f64 {
    let total: usize = counts.iter().sum();
    if total == 0 {
        return 0.0;
    }
    let mut h = 0.0;
    for &c in counts {
        if c > 0 {
            let p = c as f64 / total as f64;
            h -= p * p.log2();
        }
    }
    if h < 0.0 {
        0.0
    } else {
        h
    }
}

pub fn check_tokens(tokens: &[String], p: &AntiSlopParams) -> AntiSlopResult {
    let clean: Vec<&String> = tokens.iter().filter(|t| !t.trim().is_empty()).collect();
    let total = clean.len();
    let mut freq: BTreeMap<&str, usize> = BTreeMap::new();
    for t in &clean {
        *freq.entry(t.as_str()).or_insert(0) += 1;
    }
    let unique = freq.len();
    let counts: Vec<usize> = freq.values().copied().collect();
    let ttr = if total > 0 { unique as f64 / total as f64 } else { 0.0 };
    let entropy_bits = shannon_entropy(&counts);
    let mut reasons = Vec::new();
    if total < p.min_tokens {
        reasons.push(format!("terlalu pendek: {} < {}", total, p.min_tokens));
    }
    if ttr < p.min_ttr {
        reasons.push(format!("ttr rendah: {:.3} < {:.3}", ttr, p.min_ttr));
    }
    if entropy_bits < p.min_entropy {
        reasons.push(format!("entropi rendah: {:.3} < {:.3}", entropy_bits, p.min_entropy));
    }
    AntiSlopResult {
        accepted: reasons.is_empty(),
        total,
        unique,
        ttr,
        entropy_bits,
        reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn toks(s: &str) -> Vec<String> {
        s.split_whitespace().map(|t| t.to_string()).collect()
    }

    #[test]
    fn rejects_repetitive_slop() {
        let r = check_tokens(&toks("a a a a a a a a"), &AntiSlopParams::default());
        assert!(!r.accepted);
        assert_eq!(r.total, 8);
        assert_eq!(r.unique, 1);
        assert!((r.ttr - 0.125).abs() < 1e-12);
        assert!(r.entropy_bits.abs() < 1e-12);
        assert!(r.reasons.iter().any(|x| x.contains("ttr rendah")));
        assert!(r.reasons.iter().any(|x| x.contains("entropi rendah")));
    }

    #[test]
    fn rejects_short_text() {
        let r = check_tokens(&toks("satu dua tiga"), &AntiSlopParams::default());
        assert!(!r.accepted);
        assert!(r.reasons.iter().any(|x| x.contains("terlalu pendek")));
    }

    #[test]
    fn accepts_rich_text() {
        let r = check_tokens(
            &toks("harga beras naik di pasar tradisional jakarta selama minggu kedua desember menurut data bmkg"),
            &AntiSlopParams::default(),
        );
        assert!(r.accepted, "reasons={:?}", r.reasons);
        assert!(r.ttr > 0.9);
        assert!(r.entropy_bits > 3.0);
    }

    #[test]
    fn entropy_two_symbols() {
        assert!((shannon_entropy(&[1, 1]) - 1.0).abs() < 1e-12);
        assert!((shannon_entropy(&[2, 1, 1]) - 1.5).abs() < 1e-12);
        assert_eq!(shannon_entropy(&[]), 0.0);
    }
}
