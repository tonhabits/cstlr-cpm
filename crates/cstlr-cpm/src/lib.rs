pub mod av;

use cstlr_core::kg::{validate_fact_fields, Fact};
use cstlr_core::sha256::sha256_hex;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Grammar {
    pub rules: BTreeMap<String, Vec<Vec<String>>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    Terminal(String),
    NonTerminal { symbol: String, alt: usize, children: Vec<Node> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Derivation {
    pub tree: Node,
    pub text: String,
    pub steps: usize,
    pub leaves: usize,
    pub text_sha256: String,
}

fn is_nonterminal(tok: &str) -> bool {
    let mut chars = tok.chars();
    match chars.next() {
        Some(c) if c.is_ascii_uppercase() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

fn valid_nonterminal(tok: &str) -> bool {
    is_nonterminal(tok) && tok.len() <= 64
}

pub fn parse_cfg(text: &str) -> Result<Grammar, String> {
    let mut rules: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (lhs, rhs) = line
            .split_once("->")
            .ok_or_else(|| format!("baris {}: aturan butuh '->'", line_no))?;
        let lhs = lhs.trim();
        if !valid_nonterminal(lhs) {
            return Err(format!("baris {}: nonterminal tidak valid: {}", line_no, lhs));
        }
        if rules.contains_key(lhs) {
            return Err(format!("baris {}: aturan ganda untuk {}", line_no, lhs));
        }
        let mut alts = Vec::new();
        for part in rhs.split('|') {
            let tokens: Vec<String> = part.split_whitespace().map(|t| t.to_string()).collect();
            if tokens.is_empty() {
                return Err(format!("baris {}: alternatif kosong untuk {}", line_no, lhs));
            }
            for t in &tokens {
                if t == "|" || t == "->" || t.contains('#') {
                    return Err(format!("baris {}: token terlarang: {}", line_no, t));
                }
            }
            alts.push(tokens);
        }
        rules.insert(lhs.to_string(), alts);
    }
    if rules.is_empty() {
        return Err("grammar tanpa aturan".to_string());
    }
    for (lhs, alts) in &rules {
        for alt in alts {
            for tok in alt {
                if is_nonterminal(tok) && !rules.contains_key(tok) {
                    return Err(format!("nonterminal tidak terdefinisi: {} (dipakai di {})", tok, lhs));
                }
            }
        }
    }
    Ok(Grammar { rules })
}

pub fn start_symbol(grammar: &Grammar, start: Option<&str>) -> Result<String, String> {
    match start {
        Some(s) => {
            if !grammar.rules.contains_key(s) {
                return Err(format!("start symbol tidak terdefinisi: {}", s));
            }
            Ok(s.to_string())
        }
        None => grammar
            .rules
            .keys()
            .next()
            .cloned()
            .ok_or_else(|| "grammar tanpa aturan".to_string()),
    }
}

struct Rng {
    state: u64,
}

impl Rng {
    fn new(seed: u64) -> Self {
        Rng { state: seed }
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
}

struct Expander<'a> {
    grammar: &'a Grammar,
    rng: Rng,
    steps: usize,
    leaves: usize,
    max_steps: usize,
    max_depth: usize,
    text: Vec<String>,
}

impl<'a> Expander<'a> {
    fn expand(&mut self, symbol: &str, depth: usize) -> Result<Node, String> {
        if depth > self.max_depth {
            return Err(format!("kedalaman melebihi batas {} pada {}", self.max_depth, symbol));
        }
        self.steps += 1;
        if self.steps > self.max_steps {
            return Err(format!("langkah melebihi batas {} (rekursi tak berujung?)", self.max_steps));
        }
        let alts = self
            .grammar
            .rules
            .get(symbol)
            .ok_or_else(|| format!("nonterminal tidak terdefinisi: {}", symbol))?;
        let alt = (self.rng.next() % alts.len() as u64) as usize;
        let mut children = Vec::new();
        for tok in &alts[alt] {
            if is_nonterminal(tok) {
                children.push(self.expand(tok, depth + 1)?);
            } else {
                self.leaves += 1;
                self.text.push(tok.clone());
                children.push(Node::Terminal(tok.clone()));
            }
        }
        Ok(Node::NonTerminal { symbol: symbol.to_string(), alt, children })
    }
}

pub fn derive(grammar: &Grammar, start: &str, seed: u64, max_depth: usize, max_steps: usize) -> Result<Derivation, String> {
    if !grammar.rules.contains_key(start) {
        return Err(format!("start symbol tidak terdefinisi: {}", start));
    }
    let mut ex = Expander {
        grammar,
        rng: Rng::new(seed),
        steps: 0,
        leaves: 0,
        max_steps,
        max_depth,
        text: Vec::new(),
    };
    let tree = ex.expand(start, 0)?;
    let text = ex.text.join(" ");
    let text_sha256 = sha256_hex(text.as_bytes());
    Ok(Derivation { tree, text, steps: ex.steps, leaves: ex.leaves, text_sha256 })
}

pub fn render_tree(derivation: &Derivation) -> String {
    let mut out = String::new();
    fn walk(node: &Node, depth: usize, out: &mut String) {
        let pad = "  ".repeat(depth);
        match node {
            Node::Terminal(t) => {
                out.push_str(&format!("{}{}\n", pad, t));
            }
            Node::NonTerminal { symbol, alt, children } => {
                out.push_str(&format!("{}{} [alt {}]\n", pad, symbol, alt + 1));
                for c in children {
                    walk(c, depth + 1, out);
                }
            }
        }
    }
    walk(&derivation.tree, 0, &mut out);
    out
}

pub fn nonterminals(grammar: &Grammar) -> BTreeSet<String> {
    grammar.rules.keys().cloned().collect()
}

pub fn kg_terminals(facts: &[Fact]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for fact in facts {
        for field in [&fact.subject, &fact.object] {
            for tok in field.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')) {
                if !tok.is_empty() {
                    out.insert(tok.to_string());
                }
            }
        }
    }
    out
}

pub fn grounded_alternatives(grammar: &Grammar, allowed: &BTreeSet<String>) -> BTreeMap<String, Vec<usize>> {
    let mut grounded: BTreeSet<String> = BTreeSet::new();
    let mut result: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    loop {
        let mut changed = false;
        for (lhs, alts) in &grammar.rules {
            let mut ok_indices = Vec::new();
            for (idx, alt) in alts.iter().enumerate() {
                let ok = alt.iter().all(|tok| {
                    if is_nonterminal(tok) {
                        grounded.contains(tok)
                    } else {
                        allowed.contains(tok)
                    }
                });
                if ok {
                    ok_indices.push(idx);
                }
            }
            if !ok_indices.is_empty() && grounded.insert(lhs.clone()) {
                changed = true;
            }
            result.insert(lhs.clone(), ok_indices);
        }
        if !changed {
            break;
        }
    }
    result
}

pub fn derive_grounded(
    grammar: &Grammar,
    start: &str,
    seed: u64,
    max_depth: usize,
    max_steps: usize,
    allowed: &BTreeSet<String>,
) -> Result<(Derivation, usize), String> {
    if !grammar.rules.contains_key(start) {
        return Err(format!("start symbol tidak terdefinisi: {}", start));
    }
    let allowed_alts = grounded_alternatives(grammar, allowed);
    let total_alts: usize = allowed_alts.values().map(|v| v.len()).sum();
    if allowed_alts.get(start).map(|v| v.is_empty()).unwrap_or(true) {
        return Err(format!("tidak ada turunan ber-grounding untuk {}", start));
    }
    let mut ex = GroundedExpander {
        grammar,
        allowed_alts: &allowed_alts,
        rng: Rng::new(seed),
        steps: 0,
        leaves: 0,
        max_steps,
        max_depth,
        text: Vec::new(),
    };
    let tree = ex.expand(start, 0)?;
    let text = ex.text.join(" ");
    let text_sha256 = sha256_hex(text.as_bytes());
    Ok((Derivation { tree, text, steps: ex.steps, leaves: ex.leaves, text_sha256 }, total_alts))
}

struct GroundedExpander<'a> {
    grammar: &'a Grammar,
    allowed_alts: &'a BTreeMap<String, Vec<usize>>,
    rng: Rng,
    steps: usize,
    leaves: usize,
    max_steps: usize,
    max_depth: usize,
    text: Vec<String>,
}

impl<'a> GroundedExpander<'a> {
    fn expand(&mut self, symbol: &str, depth: usize) -> Result<Node, String> {
        if depth > self.max_depth {
            return Err(format!("kedalaman melebihi batas {} pada {}", self.max_depth, symbol));
        }
        self.steps += 1;
        if self.steps > self.max_steps {
            return Err(format!("langkah melebihi batas {} (rekursi tak berujung?)", self.max_steps));
        }
        let choices = self
            .allowed_alts
            .get(symbol)
            .filter(|v| !v.is_empty())
            .ok_or_else(|| format!("tidak ada turunan ber-grounding untuk {}", symbol))?;
        let pick = choices[(self.rng.next() % choices.len() as u64) as usize];
        let alts = self
            .grammar
            .rules
            .get(symbol)
            .ok_or_else(|| format!("nonterminal tidak terdefinisi: {}", symbol))?;
        let mut children = Vec::new();
        for tok in &alts[pick] {
            if is_nonterminal(tok) {
                children.push(self.expand(tok, depth + 1)?);
            } else {
                self.leaves += 1;
                self.text.push(tok.clone());
                children.push(Node::Terminal(tok.clone()));
            }
        }
        Ok(Node::NonTerminal { symbol: symbol.to_string(), alt: pick, children })
    }
}

pub const PROVENANCE_PREDICATES: [&str; 6] =
    ["cpm_text", "cpm_start", "cpm_seed", "cpm_steps", "cpm_leaves", "cpm_node"];

fn collect_nodes(node: &Node, depth: usize, out: &mut Vec<(String, usize, usize)>) {
    if let Node::NonTerminal { symbol, alt, children } = node {
        out.push((symbol.clone(), *alt, depth));
        for c in children {
            collect_nodes(c, depth + 1, out);
        }
    }
}

pub fn provenance_facts(
    derivation: &Derivation,
    start: &str,
    seed: u64,
    source: &str,
    time: &str,
) -> Result<Vec<Fact>, String> {
    if source.trim().is_empty() {
        return Err("source kosong".to_string());
    }
    if time.trim().is_empty() {
        return Err("time kosong".to_string());
    }
    let subject = derivation.text_sha256.clone();
    let mut pairs: Vec<(&str, String)> = vec![
        ("cpm_text", derivation.text.clone()),
        ("cpm_start", start.to_string()),
        ("cpm_seed", seed.to_string()),
        ("cpm_steps", derivation.steps.to_string()),
        ("cpm_leaves", derivation.leaves.to_string()),
    ];
    let mut nodes = Vec::new();
    collect_nodes(&derivation.tree, 0, &mut nodes);
    for (idx, (symbol, alt, depth)) in nodes.iter().enumerate() {
        pairs.push(("cpm_node", format!("{}:{}:alt{}:d{}", idx + 1, symbol, alt + 1, depth)));
    }
    let mut facts = Vec::with_capacity(pairs.len());
    for (predicate, object) in pairs {
        validate_fact_fields(&subject, predicate, &object, source, time)?;
        facts.push(Fact::new(&subject, predicate, &object, source, time));
    }
    Ok(facts)
}

#[cfg(test)]
mod tests {
    use super::*;

    const GRAMMAR: &str = "\
# grammar kampanye
HEADLINE -> TOPIK MENARIK | TOPIK BARU
TOPIK -> beras | energi | kesehatan
MENARIK -> naik | stabil | melonjak
BARU -> terbaru | terkini
CAPTION -> HEADLINE CTA
CTA -> baca selengkapnya | simak videonya
";

    #[test]
    fn parse_and_derive_deterministic() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        assert_eq!(g.rules.len(), 6);
        let a = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        let b = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        assert_eq!(a, b);
        assert_eq!(a.text.split(' ').count(), 2);
        assert_eq!(a.leaves, 2);
        assert_eq!(a.steps, 3);
        assert_eq!(a.text_sha256, sha256_hex(a.text.as_bytes()));
    }

    #[test]
    fn different_seed_changes_choices() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let mut texts = BTreeSet::new();
        for seed in 0..16u64 {
            let d = derive(&g, "HEADLINE", seed, 32, 1000).expect("derive");
            texts.insert(d.text);
        }
        assert!(texts.len() > 1, "seed berbeda harus menghasilkan variasi: {:?}", texts);
    }

    #[test]
    fn start_symbol_validation() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        assert_eq!(start_symbol(&g, None).unwrap(), "BARU");
        assert_eq!(start_symbol(&g, Some("HEADLINE")).unwrap(), "HEADLINE");
        assert!(start_symbol(&g, Some("TIDAK_ADA")).is_err());
    }

    #[test]
    fn parse_errors() {
        assert!(parse_cfg("A -> B\n").is_err());
        assert!(parse_cfg("headline -> topik\n").is_err());
        assert!(parse_cfg("A -> a | \n").is_err());
        assert!(parse_cfg("A -> a\nA -> b\n").is_err());
        assert!(parse_cfg("A -> a\n").is_ok());
    }

    #[test]
    fn recursion_limit_reported() {
        let g = parse_cfg("A -> A A | A\n").expect("parse");
        let err = derive(&g, "A", 0, 8, 1000).unwrap_err();
        assert!(err.contains("kedalaman") || err.contains("langkah"), "{}", err);
        let g2 = parse_cfg("A -> B\nB -> A\n").expect("parse");
        let err2 = derive(&g2, "A", 0, 8, 1000).unwrap_err();
        assert!(err2.contains("kedalaman") || err2.contains("langkah"), "{}", err2);
    }

    #[test]
    fn kg_terminals_splits_fields() {
        let facts = vec![
            Fact::new("kata", "tersedia", "beras", "s", "t"),
            Fact::new("tlr", "teks", "harga beras naik; stabil: digital", "s", "t"),
        ];
        let t = kg_terminals(&facts);
        for w in ["kata", "beras", "tlr", "harga", "naik", "stabil", "digital"] {
            assert!(t.contains(w), "hilang {}", w);
        }
        assert!(!t.contains("energi"));
    }

    #[test]
    fn grounded_derivation_all_grounded_matches_plain() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let allowed: BTreeSet<String> = ["beras", "energi", "kesehatan", "naik", "stabil", "melonjak", "terbaru", "terkini", "baca", "selengkapnya", "simak", "videonya"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let plain = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        let (grd, alts) = derive_grounded(&g, "HEADLINE", 1, 32, 1000, &allowed).expect("grounded");
        assert_eq!(grd, plain);
        assert_eq!(alts, 13);
    }

    #[test]
    fn grounded_derivation_restricted_vocabulary() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let allowed: BTreeSet<String> = ["beras", "naik"].iter().map(|s| s.to_string()).collect();
        for seed in 0..8u64 {
            let (d, alts) = derive_grounded(&g, "HEADLINE", seed, 32, 1000, &allowed).expect("grounded");
            assert_eq!(d.text, "beras naik");
            assert_eq!(d.steps, 3);
            assert_eq!(d.leaves, 2);
            assert_eq!(alts, 3);
        }
        let err = derive_grounded(&g, "CAPTION", 0, 32, 1000, &allowed).unwrap_err();
        assert!(err.contains("tidak ada turunan ber-grounding"), "{}", err);
        assert!(derive_grounded(&g, "TIDAK_ADA", 0, 32, 1000, &allowed).is_err());
    }

    #[test]
    fn provenance_facts_deterministic_and_complete() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let d = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        let a = provenance_facts(&d, "HEADLINE", 1, "cstlr-test", "2027-01-01T00:00:00Z").expect("facts");
        let b = provenance_facts(&d, "HEADLINE", 1, "cstlr-test", "2027-01-01T00:00:00Z").expect("facts");
        assert_eq!(a, b);
        assert_eq!(a.len(), 5 + d.steps);
        assert!(a.iter().all(|f| f.subject == d.text_sha256));
        assert!(a.iter().any(|f| f.predicate == "cpm_text" && f.object == d.text));
        assert!(a.iter().any(|f| f.predicate == "cpm_node" && f.object.starts_with("1:HEADLINE:alt")));
        assert_eq!(a.iter().filter(|f| f.predicate == "cpm_node").count(), d.steps);
        for f in &a {
            assert_eq!(f.evidence_hash, cstlr_core::fact_evidence_hash(&f.subject, &f.predicate, &f.object, "cstlr-test", "2027-01-01T00:00:00Z"));
        }
    }

    #[test]
    fn provenance_rejects_empty_source_time() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let d = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        assert!(provenance_facts(&d, "HEADLINE", 1, " ", "t").is_err());
        assert!(provenance_facts(&d, "HEADLINE", 1, "s", "").is_err());
    }

    #[test]
    fn provenance_node_objects_follow_dfs() {
        let g = parse_cfg("A -> b C\nC -> d | e\n").expect("parse");
        let d = derive(&g, "A", 0, 32, 1000).expect("derive");
        let facts = provenance_facts(&d, "A", 0, "s", "t").expect("facts");
        let nodes: Vec<String> = facts.iter().filter(|f| f.predicate == "cpm_node").map(|f| f.object.clone()).collect();
        assert_eq!(nodes.len(), 2);
        assert_eq!(nodes[0], "1:A:alt1:d0");
        assert!(nodes[1].starts_with("2:C:alt"));
        assert!(nodes[1].ends_with(":d1"));
    }

    #[test]
    fn tree_render_contains_steps() {
        let g = parse_cfg(GRAMMAR).expect("parse");
        let d = derive(&g, "HEADLINE", 1, 32, 1000).expect("derive");
        let t = render_tree(&d);
        assert!(t.starts_with("HEADLINE [alt "));
        assert!(t.contains("[alt "));
    }
}
