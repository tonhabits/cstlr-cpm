use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Term {
    Var(String),
    Wild,
    Const(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Atom {
    pub pred: String,
    pub args: Vec<Term>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Literal {
    pub neg: bool,
    pub atom: Atom,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    pub head: Atom,
    pub body: Vec<Literal>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub pred: String,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Program {
    pub facts: Vec<Fact>,
    pub rules: Vec<Rule>,
}

#[derive(Clone, Debug)]
pub struct Evaluated {
    pub relations: BTreeMap<String, BTreeSet<Vec<String>>>,
    pub idb: BTreeSet<String>,
    pub edb_facts: BTreeSet<(String, Vec<String>)>,
    pub strata: BTreeMap<String, usize>,
    pub derived_count: usize,
    pub max_stratum: usize,
}

impl Evaluated {
    pub fn total_facts(&self) -> usize {
        self.relations.values().map(|s| s.len()).sum()
    }

    pub fn strata_count(&self) -> usize {
        if self.relations.is_empty() {
            0
        } else {
            self.max_stratum + 1
        }
    }

    pub fn to_text(&self, derived_only: bool) -> String {
        let mut lines = Vec::new();
        for (pred, tuples) in &self.relations {
            for tuple in tuples {
                if derived_only && self.edb_facts.contains(&(pred.clone(), tuple.clone())) {
                    continue;
                }
                lines.push(format!("{}({}).", pred, tuple.join(", ")));
            }
        }
        if lines.is_empty() {
            String::new()
        } else {
            format!("{}\n", lines.join("\n"))
        }
    }

    pub fn summary_line(&self) -> String {
        format!(
            "DATALOG_OK facts={} derived={} strata={}",
            self.total_facts(),
            self.derived_count,
            self.strata_count()
        )
    }
}

fn valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn valid_pred(s: &str) -> bool {
    match s.chars().next() {
        Some(c) if c.is_ascii_lowercase() || c == '_' => {}
        _ => return false,
    }
    valid_ident(s)
}

fn valid_const(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    if let Some(rest) = s.strip_prefix('-') {
        return !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit());
    }
    if s.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    match s.chars().next() {
        Some(c) if c.is_ascii_lowercase() || c == '_' => {}
        _ => return false,
    }
    valid_ident(s)
}

fn strip_comments(src: &str) -> String {
    let mut out = String::new();
    for line in src.lines() {
        let mut cleaned = String::new();
        for ch in line.chars() {
            if ch == '%' || ch == '#' {
                break;
            }
            cleaned.push(ch);
        }
        out.push_str(&cleaned);
        out.push('\n');
    }
    out
}

fn split_statements(src: &str) -> Result<Vec<String>, String> {
    let text = strip_comments(src);
    let mut stmts = Vec::new();
    let mut cur = String::new();
    let mut depth = 0usize;
    for ch in text.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                if depth == 0 {
                    return Err("tanda ) berlebih".to_string());
                }
                depth -= 1;
                cur.push(ch);
            }
            '.' if depth == 0 => {
                let trimmed = cur.trim();
                if !trimmed.is_empty() {
                    stmts.push(trimmed.to_string());
                }
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    if depth != 0 {
        return Err("tanda kurung tidak seimbang".to_string());
    }
    if !cur.trim().is_empty() {
        return Err("pernyataan tanpa titik akhir".to_string());
    }
    Ok(stmts)
}

fn split_top_level(s: &str, sep: char) -> Result<Vec<String>, String> {
    let mut parts = Vec::new();
    let mut cur = String::new();
    let mut depth = 0usize;
    for ch in s.chars() {
        match ch {
            '(' => {
                depth += 1;
                cur.push(ch);
            }
            ')' => {
                if depth == 0 {
                    return Err("tanda ) berlebih".to_string());
                }
                depth -= 1;
                cur.push(ch);
            }
            c if c == sep && depth == 0 => {
                parts.push(cur.trim().to_string());
                cur.clear();
            }
            _ => cur.push(ch),
        }
    }
    if depth != 0 {
        return Err("tanda kurung tidak seimbang".to_string());
    }
    parts.push(cur.trim().to_string());
    Ok(parts)
}

fn parse_term(raw: &str) -> Result<Term, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("suku kosong".to_string());
    }
    if s == "_" {
        return Ok(Term::Wild);
    }
    if s.chars().next().map(|c| c.is_ascii_uppercase()).unwrap_or(false) {
        if !valid_ident(s) {
            return Err(format!("variabel tidak valid: {:?}", s));
        }
        return Ok(Term::Var(s.to_string()));
    }
    if !valid_const(s) {
        return Err(format!("konstanta tidak valid: {:?}", s));
    }
    Ok(Term::Const(s.to_string()))
}

pub fn parse_atom(raw: &str) -> Result<Atom, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("atom kosong".to_string());
    }
    if let Some(open) = s.find('(') {
        if !s.ends_with(')') {
            return Err(format!("atom tidak ditutup ): {:?}", s));
        }
        let pred = s[..open].trim();
        if !valid_pred(pred) {
            return Err(format!("nama predikat tidak valid: {:?}", pred));
        }
        let inner = &s[open + 1..s.len() - 1];
        if inner.contains('(') || inner.contains(')') {
            return Err(format!("tanda kurung bersarang pada atom: {:?}", s));
        }
        if inner.trim().is_empty() {
            return Ok(Atom { pred: pred.to_string(), args: Vec::new() });
        }
        let mut args = Vec::new();
        for part in split_top_level(inner, ',')? {
            args.push(parse_term(&part)?);
        }
        Ok(Atom { pred: pred.to_string(), args })
    } else {
        if !valid_pred(s) {
            return Err(format!("nama predikat tidak valid: {:?}", s));
        }
        Ok(Atom { pred: s.to_string(), args: Vec::new() })
    }
}

fn parse_fact_atom(atom: Atom) -> Result<Fact, String> {
    let mut args = Vec::new();
    for term in atom.args {
        match term {
            Term::Const(c) => args.push(c),
            Term::Var(v) => return Err(format!("fakta memuat variabel: {}", v)),
            Term::Wild => return Err("fakta memuat variabel anonim _".to_string()),
        }
    }
    Ok(Fact { pred: atom.pred, args })
}

fn parse_literal(raw: &str) -> Result<Literal, String> {
    let s = raw.trim();
    if s.is_empty() {
        return Err("literal kosong".to_string());
    }
    if let Some(rest) = s.strip_prefix("not ") {
        let atom = parse_atom(rest.trim())?;
        return Ok(Literal { neg: true, atom });
    }
    let atom = parse_atom(s)?;
    Ok(Literal { neg: false, atom })
}

pub fn parse_program(src: &str) -> Result<Program, String> {
    let stmts = split_statements(src)?;
    let mut facts = Vec::new();
    let mut rules = Vec::new();
    for (idx, stmt) in stmts.iter().enumerate() {
        if let Some(pos) = stmt.find(":-") {
            let head_str = stmt[..pos].trim();
            let body_str = stmt[pos + 2..].trim();
            if head_str.is_empty() || body_str.is_empty() {
                return Err(format!("pernyataan {}: aturan butuh head dan body", idx + 1));
            }
            let head = parse_atom(head_str)?;
            let mut body = Vec::new();
            for part in split_top_level(body_str, ',')? {
                body.push(parse_literal(&part)?);
            }
            rules.push(Rule { head, body });
        } else {
            let atom = parse_atom(stmt)?;
            facts.push(parse_fact_atom(atom)?);
        }
    }
    Ok(Program { facts, rules })
}

fn check_arity(arity: &mut BTreeMap<String, usize>, atom: &Atom) -> Result<(), String> {
    let n = atom.args.len();
    if let Some(prev) = arity.get(&atom.pred) {
        if *prev != n {
            return Err(format!(
                "arity predikat {} tidak konsisten: {} vs {}",
                atom.pred, prev, n
            ));
        }
    } else {
        arity.insert(atom.pred.clone(), n);
    }
    Ok(())
}

fn validate(program: &Program) -> Result<(BTreeMap<String, usize>, BTreeMap<String, usize>), String> {
    let mut arity: BTreeMap<String, usize> = BTreeMap::new();
    for fact in &program.facts {
        if !valid_pred(&fact.pred) {
            return Err(format!("nama predikat tidak valid: {:?}", fact.pred));
        }
        check_arity(
            &mut arity,
            &Atom {
                pred: fact.pred.clone(),
                args: fact.args.iter().map(|c| Term::Const(c.clone())).collect(),
            },
        )?;
    }
    for rule in &program.rules {
        if !valid_pred(&rule.head.pred) {
            return Err(format!("nama predikat tidak valid: {:?}", rule.head.pred));
        }
        check_arity(&mut arity, &rule.head)?;
        for lit in &rule.body {
            check_arity(&mut arity, &lit.atom)?;
        }
        let mut bound: BTreeSet<String> = BTreeSet::new();
        for lit in &rule.body {
            if !lit.neg {
                for term in &lit.atom.args {
                    if let Term::Var(v) = term {
                        bound.insert(v.clone());
                    }
                }
            }
        }
        for term in &rule.head.args {
            match term {
                Term::Var(v) => {
                    if !bound.contains(v) {
                        return Err(format!("variabel head tidak terikat: {}", v));
                    }
                }
                Term::Wild => return Err("variabel anonim _ tidak boleh di head".to_string()),
                Term::Const(_) => {}
            }
        }
        for lit in &rule.body {
            if lit.neg {
                for term in &lit.atom.args {
                    if let Term::Var(v) = term {
                        if !bound.contains(v) {
                            return Err(format!("variabel negasi tidak terikat: {}", v));
                        }
                    }
                }
            }
        }
    }

    let preds: Vec<String> = arity.keys().cloned().collect();
    let mut strata: BTreeMap<String, usize> = preds.iter().map(|p| (p.clone(), 0)).collect();
    let mut converged = preds.is_empty();
    if !preds.is_empty() {
        for _ in 0..=preds.len() {
            let mut changed = false;
            for rule in &program.rules {
                let mut need = strata.get(&rule.head.pred).copied().unwrap_or(0);
                for lit in &rule.body {
                    let base = strata.get(&lit.atom.pred).copied().unwrap_or(0);
                    let candidate = base + if lit.neg { 1 } else { 0 };
                    if candidate > need {
                        need = candidate;
                    }
                }
                let cur = strata.get(&rule.head.pred).copied().unwrap_or(0);
                if need > cur {
                    strata.insert(rule.head.pred.clone(), need);
                    changed = true;
                }
            }
            if !changed {
                converged = true;
                break;
            }
        }
    }
    if !converged {
        let cyc: Vec<String> = strata
            .iter()
            .filter(|(_, s)| **s > 0)
            .map(|(p, _)| p.clone())
            .collect();
        return Err(format!(
            "program tidak terstratifikasi: siklus negasi pada predikat {}",
            cyc.join(", ")
        ));
    }
    Ok((arity, strata))
}

fn match_args(
    args: &[Term],
    tuple: &[String],
    bindings: &BTreeMap<String, String>,
) -> Option<BTreeMap<String, String>> {
    let mut out = bindings.clone();
    for (term, value) in args.iter().zip(tuple.iter()) {
        match term {
            Term::Const(c) => {
                if c != value {
                    return None;
                }
            }
            Term::Wild => {}
            Term::Var(v) => {
                if let Some(existing) = out.get(v) {
                    if existing != value {
                        return None;
                    }
                } else {
                    out.insert(v.clone(), value.clone());
                }
            }
        }
    }
    Some(out)
}

#[allow(clippy::too_many_arguments)]
fn eval_rule(
    rule: &Rule,
    relations: &BTreeMap<String, BTreeSet<Vec<String>>>,
    override_pos: Option<usize>,
    override_set: Option<&BTreeSet<Vec<String>>>,
    out: &mut BTreeSet<Vec<String>>,
) {
    let positives: Vec<(usize, &Atom)> = rule
        .body
        .iter()
        .enumerate()
        .filter(|(_, lit)| !lit.neg)
        .map(|(idx, lit)| (idx, &lit.atom))
        .collect();
    let negatives: Vec<&Atom> = rule
        .body
        .iter()
        .filter(|lit| lit.neg)
        .map(|lit| &lit.atom)
        .collect();
    let mut bindings = BTreeMap::new();
    join_positives(
        0,
        &positives,
        relations,
        override_pos,
        override_set,
        &negatives,
        &rule.head,
        &mut bindings,
        out,
    );
}

#[allow(clippy::too_many_arguments)]
fn join_positives(
    pos_idx: usize,
    positives: &[(usize, &Atom)],
    relations: &BTreeMap<String, BTreeSet<Vec<String>>>,
    override_pos: Option<usize>,
    override_set: Option<&BTreeSet<Vec<String>>>,
    negatives: &[&Atom],
    head: &Atom,
    bindings: &mut BTreeMap<String, String>,
    out: &mut BTreeSet<Vec<String>>,
) {
    if pos_idx == positives.len() {
        for neg in negatives {
            if let Some(rel) = relations.get(&neg.pred) {
                let mut blocked = false;
                for tuple in rel {
                    if match_args(&neg.args, tuple, bindings).is_some() {
                        blocked = true;
                        break;
                    }
                }
                if blocked {
                    return;
                }
            }
        }
        let mut tuple = Vec::with_capacity(head.args.len());
        for term in &head.args {
            match term {
                Term::Const(c) => tuple.push(c.clone()),
                Term::Var(v) => match bindings.get(v) {
                    Some(val) => tuple.push(val.clone()),
                    None => return,
                },
                Term::Wild => return,
            }
        }
        out.insert(tuple);
        return;
    }
    let (body_index, atom) = positives[pos_idx];
    let empty: BTreeSet<Vec<String>> = BTreeSet::new();
    let rel = if Some(body_index) == override_pos {
        override_set.unwrap_or(&empty)
    } else {
        relations.get(&atom.pred).unwrap_or(&empty)
    };
    for tuple in rel {
        if tuple.len() != atom.args.len() {
            continue;
        }
        if let Some(next_bindings) = match_args(&atom.args, tuple, bindings) {
            let mut next = next_bindings;
            join_positives(
                pos_idx + 1,
                positives,
                relations,
                override_pos,
                override_set,
                negatives,
                head,
                &mut next,
                out,
            );
        }
    }
}

pub fn evaluate(program: &Program) -> Result<Evaluated, String> {
    let (_, strata) = validate(program)?;
    let mut relations: BTreeMap<String, BTreeSet<Vec<String>>> = BTreeMap::new();
    let mut edb_facts: BTreeSet<(String, Vec<String>)> = BTreeSet::new();
    for fact in &program.facts {
        relations
            .entry(fact.pred.clone())
            .or_default()
            .insert(fact.args.clone());
        edb_facts.insert((fact.pred.clone(), fact.args.clone()));
    }
    let idb: BTreeSet<String> = program.rules.iter().map(|r| r.head.pred.clone()).collect();
    let max_stratum = strata.values().copied().max().unwrap_or(0);
    let mut rules_by_stratum: BTreeMap<usize, Vec<&Rule>> = BTreeMap::new();
    for rule in &program.rules {
        let s = strata.get(&rule.head.pred).copied().unwrap_or(0);
        rules_by_stratum.entry(s).or_default().push(rule);
    }

    for s in 0..=max_stratum {
        let rules = match rules_by_stratum.get(&s) {
            Some(r) => r,
            None => continue,
        };
        let mut delta: BTreeMap<String, BTreeSet<Vec<String>>> = BTreeMap::new();
        for rule in rules {
            let mut out = BTreeSet::new();
            eval_rule(rule, &relations, None, None, &mut out);
            for tuple in out {
                if relations.entry(rule.head.pred.clone()).or_default().insert(tuple.clone()) {
                    delta.entry(rule.head.pred.clone()).or_default().insert(tuple);
                }
            }
        }
        while !delta.is_empty() {
            let mut next_delta: BTreeMap<String, BTreeSet<Vec<String>>> = BTreeMap::new();
            for rule in rules {
                for (body_index, lit) in rule.body.iter().enumerate() {
                    if lit.neg {
                        continue;
                    }
                    let pred_stratum = strata.get(&lit.atom.pred).copied().unwrap_or(0);
                    if pred_stratum != s {
                        continue;
                    }
                    let delta_set = match delta.get(&lit.atom.pred) {
                        Some(d) if !d.is_empty() => d,
                        _ => continue,
                    };
                    let mut out = BTreeSet::new();
                    eval_rule(rule, &relations, Some(body_index), Some(delta_set), &mut out);
                    for tuple in out {
                        if relations.entry(rule.head.pred.clone()).or_default().insert(tuple.clone()) {
                            next_delta.entry(rule.head.pred.clone()).or_default().insert(tuple);
                        }
                    }
                }
            }
            delta = next_delta;
        }
    }

    let mut derived_count = 0usize;
    for (pred, tuples) in &relations {
        for tuple in tuples {
            if !edb_facts.contains(&(pred.clone(), tuple.clone())) {
                derived_count += 1;
            }
        }
    }
    Ok(Evaluated {
        relations,
        idb,
        edb_facts,
        strata,
        derived_count,
        max_stratum,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(src: &str) -> Evaluated {
        let program = parse_program(src).expect("parse");
        evaluate(&program).expect("evaluate")
    }

    #[test]
    fn transitive_closure_semi_naive() {
        let ev = run(
            "edge(a, b). edge(b, c). edge(c, d).\n\
             reachable(X, Y) :- edge(X, Y).\n\
             reachable(X, Z) :- reachable(X, Y), edge(Y, Z).\n",
        );
        let r = ev.relations.get("reachable").unwrap();
        assert_eq!(r.len(), 6);
        assert!(r.contains(&vec!["a".into(), "d".into()]));
        assert!(r.contains(&vec!["c".into(), "d".into()]));
        assert!(!r.contains(&vec!["d".into(), "a".into()]));
        assert_eq!(ev.derived_count, 6);
    }

    #[test]
    fn stratified_negation() {
        let ev = run(
            "node(a). node(b). node(c).\n\
             edge(a, b). edge(b, c).\n\
             reachable(X, Y) :- edge(X, Y).\n\
             reachable(X, Z) :- reachable(X, Y), edge(Y, Z).\n\
             unreachable(X, Y) :- node(X), node(Y), not reachable(X, Y).\n",
        );
        let u = ev.relations.get("unreachable").unwrap();
        assert_eq!(u.len(), 6);
        assert!(u.contains(&vec!["c".into(), "a".into()]));
        assert!(!u.contains(&vec!["a".into(), "c".into()]));
        assert_eq!(ev.strata.get("unreachable"), Some(&1));
        assert_eq!(ev.strata.get("reachable"), Some(&0));
    }

    #[test]
    fn unstratified_negation_rejected() {
        let program = parse_program(
            "p(a).\nq(X) :- p(X), not r(X).\nr(X) :- p(X), not q(X).\n",
        )
        .unwrap();
        let err = evaluate(&program).unwrap_err();
        assert!(err.contains("tidak terstratifikasi"), "{}", err);
    }

    #[test]
    fn unsafe_head_variable_rejected() {
        let program = parse_program("p(a).\nq(X, Y) :- p(X).\n").unwrap();
        let err = evaluate(&program).unwrap_err();
        assert!(err.contains("tidak terikat"), "{}", err);
    }

    #[test]
    fn unsafe_negation_variable_rejected() {
        let program = parse_program("p(a).\nq(X) :- p(X), not r(Y).\n").unwrap();
        let err = evaluate(&program).unwrap_err();
        assert!(err.contains("negasi tidak terikat"), "{}", err);
    }

    #[test]
    fn arity_mismatch_rejected() {
        let program = parse_program("p(a).\np(a, b).\n").unwrap();
        let err = evaluate(&program).unwrap_err();
        assert!(err.contains("arity"), "{}", err);
    }

    #[test]
    fn facts_with_variables_rejected() {
        let err = parse_program("p(X).").unwrap_err();
        assert!(err.contains("variabel"), "{}", err);
    }

    #[test]
    fn constants_variables_and_wildcards() {
        let ev = run(
            "rel(a, b). rel(a, c). rel(b, c).\n\
             has_a(X) :- rel(X, _).\n\
             no_self(X) :- rel(X, _), not rel(X, X).\n",
        );
        let h = ev.relations.get("has_a").unwrap();
        assert_eq!(h.len(), 2);
        assert!(h.contains(&vec!["a".into()]));
        assert!(h.contains(&vec!["b".into()]));
        let n = ev.relations.get("no_self").unwrap();
        assert_eq!(n.len(), 2);
    }

    #[test]
    fn duplicate_facts_deduplicated_and_output_sorted() {
        let ev = run("p(b). p(a). p(a).\nq(X) :- p(X).\n");
        assert_eq!(ev.to_text(false), "p(a).\np(b).\nq(a).\nq(b).\n");
        assert_eq!(ev.to_text(true), "q(a).\nq(b).\n");
        assert_eq!(ev.summary_line(), "DATALOG_OK facts=4 derived=2 strata=1");
    }

    #[test]
    fn mutual_recursion_positive() {
        let ev = run(
            "seed(a).\n\
             even(X) :- seed(X).\n\
             odd(Y) :- even(X), edge(X, Y).\n\
             even(Y) :- odd(X), edge(X, Y).\n\
             edge(a, b). edge(b, c). edge(c, d).\n",
        );
        assert!(ev.relations.get("even").unwrap().contains(&vec!["c".into()]));
        assert!(ev.relations.get("odd").unwrap().contains(&vec!["d".into()]));
        assert_eq!(ev.strata.get("even"), Some(&0));
        assert_eq!(ev.strata.get("odd"), Some(&0));
    }

    #[test]
    fn comments_and_zero_arity() {
        let ev = run("% komentar\nflag. # komentar dua\nok :- flag.\n");
        assert!(ev.relations.get("ok").unwrap().contains(&vec![]));
        assert_eq!(ev.to_text(false), "flag().\nok().\n");
    }

    #[test]
    fn empty_program() {
        let ev = run("");
        assert_eq!(ev.total_facts(), 0);
        assert_eq!(ev.summary_line(), "DATALOG_OK facts=0 derived=0 strata=0");
    }
}
