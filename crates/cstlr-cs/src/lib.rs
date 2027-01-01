use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BinOp {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinOp {
    Le,
    Ge,
    Eq,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Objective {
    Max(Vec<(String, i64)>),
    Min(Vec<(String, i64)>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConstraintKind {
    Binary { op: BinOp, a: String, b: String },
    Forbid { var: String, value: i64 },
    Linear { terms: Vec<(String, i64)>, op: LinOp, rhs: i64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Constraint {
    pub id: String,
    pub kind: ConstraintKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Csp {
    pub vars: Vec<(String, Vec<i64>)>,
    pub constraints: Vec<Constraint>,
    pub objective: Option<Objective>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Sat { assignment: BTreeMap<String, i64>, objective: Option<i64> },
    Unsat { core: Vec<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SolveResult {
    pub status: Status,
    pub nodes: u64,
    pub backtracks: u64,
}

fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn parse_terms(tokens: &[String], line_no: usize) -> Result<Vec<(String, i64)>, String> {
    let mut coeffs: BTreeMap<String, i64> = BTreeMap::new();
    let mut i = 0;
    let mut expect_term = true;
    let mut pending_sign = 1i64;
    while i < tokens.len() {
        let tok = &tokens[i];
        if tok == "+" || tok == "-" {
            if !expect_term {
                return Err(format!("baris {}: tanda ganda dalam suku", line_no));
            }
            pending_sign = if tok == "-" { -1 } else { 1 };
            i += 1;
            continue;
        }
        if !expect_term {
            return Err(format!("baris {}: suku tidak valid: {}", line_no, tok));
        }
        let (name, coeff) = if let Ok(n) = tok.parse::<i64>() {
            if i + 2 >= tokens.len() || tokens[i + 1] != "*" {
                return Err(format!("baris {}: koefisien harus diikuti '* nama'", line_no));
            }
            (tokens[i + 2].clone(), n)
        } else {
            (tok.clone(), 1)
        };
        if !valid_name(&name) {
            return Err(format!("baris {}: nama variabel tidak valid: {}", line_no, name));
        }
        *coeffs.entry(name).or_insert(0) += pending_sign * coeff;
        pending_sign = 1;
        expect_term = false;
        i = if tokens[i].parse::<i64>().is_ok() { i + 3 } else { i + 1 };
        if i < tokens.len() && (tokens[i] == "+" || tokens[i] == "-") {
            expect_term = true;
        }
    }
    let terms: Vec<(String, i64)> = coeffs.into_iter().filter(|(_, c)| *c != 0).collect();
    if terms.is_empty() {
        return Err(format!("baris {}: ekspresi linier kosong", line_no));
    }
    Ok(terms)
}

fn parse_op_token(tok: &str) -> Option<LinOp> {
    match tok {
        "<=" => Some(LinOp::Le),
        ">=" => Some(LinOp::Ge),
        "==" => Some(LinOp::Eq),
        _ => None,
    }
}

pub fn parse_csp(text: &str) -> Result<Csp, String> {
    let mut vars: Vec<(String, Vec<i64>)> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut constraints: Vec<Constraint> = Vec::new();
    let mut objective: Option<Objective> = None;
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line = raw.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("var ") {
            let (name, dom) = rest
                .split_once('=')
                .ok_or_else(|| format!("baris {}: var butuh '='", line_no))?;
            let name = name.trim();
            if !valid_name(name) {
                return Err(format!("baris {}: nama variabel tidak valid: {}", line_no, name));
            }
            if !seen.insert(name.to_string()) {
                return Err(format!("baris {}: variabel ganda: {}", line_no, name));
            }
            let dom = dom.trim();
            let values: Vec<i64> = if let Some((a, b)) = dom.split_once("..") {
                let a: i64 = a.trim().parse().map_err(|_| format!("baris {}: batas domain tidak valid", line_no))?;
                let b: i64 = b.trim().parse().map_err(|_| format!("baris {}: batas domain tidak valid", line_no))?;
                if a > b || (b - a) > 10_000 {
                    return Err(format!("baris {}: rentang domain tidak valid", line_no));
                }
                (a..=b).collect()
            } else {
                let mut vals = Vec::new();
                for part in dom.split(',') {
                    let v: i64 = part.trim().parse().map_err(|_| format!("baris {}: nilai domain tidak valid", line_no))?;
                    vals.push(v);
                }
                vals.sort_unstable();
                vals.dedup();
                vals
            };
            if values.is_empty() {
                return Err(format!("baris {}: domain kosong", line_no));
            }
            vars.push((name.to_string(), values));
        } else if let Some(rest) = line.strip_prefix("constraint ") {
            let tokens: Vec<String> = rest.split_whitespace().map(|s| s.to_string()).collect();
            let id = format!("c{}", constraints.len() + 1);
            let kind = match tokens.first().map(|s| s.as_str()) {
                Some("eq") | Some("neq") | Some("lt") | Some("le") | Some("gt") | Some("ge") => {
                    if tokens.len() != 3 {
                        return Err(format!("baris {}: constraint biner butuh 2 variabel", line_no));
                    }
                    let op = match tokens[0].as_str() {
                        "eq" => BinOp::Eq,
                        "neq" => BinOp::Ne,
                        "lt" => BinOp::Lt,
                        "le" => BinOp::Le,
                        "gt" => BinOp::Gt,
                        _ => BinOp::Ge,
                    };
                    ConstraintKind::Binary { op, a: tokens[1].clone(), b: tokens[2].clone() }
                }
                Some("forbid") => {
                    if tokens.len() != 3 {
                        return Err(format!("baris {}: forbid butuh variabel dan nilai", line_no));
                    }
                    let value: i64 = tokens[2].parse().map_err(|_| format!("baris {}: nilai forbid tidak valid", line_no))?;
                    ConstraintKind::Forbid { var: tokens[1].clone(), value }
                }
                Some("lin") => {
                    let op_idx = tokens
                        .iter()
                        .position(|t| parse_op_token(t).is_some())
                        .ok_or_else(|| format!("baris {}: lin butuh operator <=, >=, atau ==", line_no))?;
                    if op_idx < 2 || op_idx + 2 != tokens.len() {
                        return Err(format!("baris {}: bentuk lin tidak valid", line_no));
                    }
                    let op = parse_op_token(&tokens[op_idx]).unwrap();
                    let rhs: i64 = tokens[op_idx + 1].parse().map_err(|_| format!("baris {}: rhs lin tidak valid", line_no))?;
                    let terms = parse_terms(&tokens[1..op_idx], line_no)?;
                    ConstraintKind::Linear { terms, op, rhs }
                }
                _ => return Err(format!("baris {}: jenis constraint tidak dikenal", line_no)),
            };
            constraints.push(Constraint { id, kind });
        } else if let Some(rest) = line.strip_prefix("objective ") {
            if objective.is_some() {
                return Err(format!("baris {}: objective ganda", line_no));
            }
            let tokens: Vec<String> = rest.split_whitespace().map(|s| s.to_string()).collect();
            let dir = tokens.first().map(|s| s.as_str()).unwrap_or("");
            let terms = parse_terms(&tokens[1.min(tokens.len())..], line_no)?;
            objective = Some(match dir {
                "max" => Objective::Max(terms),
                "min" => Objective::Min(terms),
                _ => return Err(format!("baris {}: objective butuh max atau min", line_no)),
            });
        } else {
            return Err(format!("baris {}: perintah tidak dikenal: {}", line_no, line));
        }
    }
    if vars.is_empty() {
        return Err("program CSP tanpa variabel".to_string());
    }
    let known: BTreeSet<&str> = vars.iter().map(|(n, _)| n.as_str()).collect();
    let check = |name: &str| -> Result<(), String> {
        if !known.contains(name) {
            return Err(format!("variabel tidak terdefinisi: {}", name));
        }
        Ok(())
    };
    for c in &constraints {
        match &c.kind {
            ConstraintKind::Binary { a, b, .. } => {
                check(a)?;
                check(b)?;
            }
            ConstraintKind::Forbid { var, .. } => check(var)?,
            ConstraintKind::Linear { terms, .. } => {
                for (n, _) in terms {
                    check(n)?;
                }
            }
        }
    }
    if let Some(obj) = &objective {
        let terms = match obj {
            Objective::Max(t) | Objective::Min(t) => t,
        };
        for (n, _) in terms {
            check(n)?;
        }
    }
    Ok(Csp { vars, constraints, objective })
}

fn bin_ok(op: &BinOp, a: i64, b: i64) -> bool {
    match op {
        BinOp::Eq => a == b,
        BinOp::Ne => a != b,
        BinOp::Lt => a < b,
        BinOp::Le => a <= b,
        BinOp::Gt => a > b,
        BinOp::Ge => a >= b,
    }
}

struct Solver<'a> {
    csp: &'a Csp,
    active: Vec<usize>,
    domains: Vec<BTreeSet<i64>>,
    nodes: u64,
    backtracks: u64,
}

impl<'a> Solver<'a> {
    fn new(csp: &'a Csp, active: Vec<usize>) -> Self {
        let domains = csp.vars.iter().map(|(_, d)| d.iter().copied().collect()).collect();
        Solver { csp, active, domains, nodes: 0, backtracks: 0 }
    }

    fn var_index(&self, name: &str) -> usize {
        self.csp.vars.iter().position(|(n, _)| n == name).expect("var validated")
    }

    fn propagate(&mut self) -> bool {
        loop {
            let mut changed = false;
            for ci in self.active.clone() {
                match &self.csp.constraints[ci].kind {
                    ConstraintKind::Forbid { var, value } => {
                        let vi = self.var_index(var);
                        if self.domains[vi].len() == 1 && self.domains[vi].contains(value) {
                            return false;
                        }
                        if self.domains[vi].remove(value) {
                            changed = true;
                            if self.domains[vi].is_empty() {
                                return false;
                            }
                        }
                    }
                    ConstraintKind::Binary { op, a, b } => {
                        let ai = self.var_index(a);
                        let bi = self.var_index(b);
                        let ad: Vec<i64> = self.domains[ai].iter().copied().collect();
                        let bd: Vec<i64> = self.domains[bi].iter().copied().collect();
                        let mut keep_a = BTreeSet::new();
                        let mut keep_b = BTreeSet::new();
                        for &x in &ad {
                            for &y in &bd {
                                if bin_ok(op, x, y) {
                                    keep_a.insert(x);
                                    keep_b.insert(y);
                                }
                            }
                        }
                        if keep_a.is_empty() || keep_b.is_empty() {
                            return false;
                        }
                        if keep_a.len() != self.domains[ai].len() {
                            self.domains[ai] = keep_a;
                            changed = true;
                        }
                        if keep_b.len() != self.domains[bi].len() {
                            self.domains[bi] = keep_b;
                            changed = true;
                        }
                    }
                    ConstraintKind::Linear { terms, op, rhs } => {
                        let idxs: Vec<(usize, i64)> = terms.iter().map(|(n, c)| (self.var_index(n), *c)).collect();
                        let range = |dom: &BTreeSet<i64>, c: i64| -> (i64, i64) {
                            let lo = *dom.iter().next().unwrap();
                            let hi = *dom.iter().next_back().unwrap();
                            if c >= 0 { (c * lo, c * hi) } else { (c * hi, c * lo) }
                        };
                        let mut total_min: i128 = 0;
                        let mut total_max: i128 = 0;
                        for &(vi, c) in &idxs {
                            let (lo, hi) = range(&self.domains[vi], c);
                            total_min += lo as i128;
                            total_max += hi as i128;
                        }
                        let r = *rhs as i128;
                        let feasible = match op {
                            LinOp::Le => total_min <= r,
                            LinOp::Ge => total_max >= r,
                            LinOp::Eq => total_min <= r && r <= total_max,
                        };
                        if !feasible {
                            return false;
                        }
                        for &(vi, c) in &idxs {
                            let (lo, hi) = range(&self.domains[vi], c);
                            let min_other = total_min - lo as i128;
                            let max_other = total_max - hi as i128;
                            let vals: Vec<i64> = self.domains[vi].iter().copied().collect();
                            let mut keep = BTreeSet::new();
                            for v in vals {
                                let contrib = c as i128 * v as i128;
                                let ok = match op {
                                    LinOp::Le => contrib + min_other <= r,
                                    LinOp::Ge => contrib + max_other >= r,
                                    LinOp::Eq => contrib + min_other <= r && r <= contrib + max_other,
                                };
                                if ok {
                                    keep.insert(v);
                                }
                            }
                            if keep.is_empty() {
                                return false;
                            }
                            if keep.len() != self.domains[vi].len() {
                                self.domains[vi] = keep;
                                changed = true;
                            }
                        }
                    }
                }
            }
            if !changed {
                return true;
            }
        }
    }

    fn objective_bound(&self) -> i64 {
        let Some(obj) = &self.csp.objective else { return 0 };
        let (terms, max) = match obj {
            Objective::Max(t) => (t, true),
            Objective::Min(t) => (t, false),
        };
        let mut total: i64 = 0;
        for (n, c) in terms {
            let vi = self.var_index(n);
            let lo = *self.domains[vi].iter().next().unwrap();
            let hi = *self.domains[vi].iter().next_back().unwrap();
            let best = if max {
                if *c >= 0 { c * hi } else { c * lo }
            } else if *c >= 0 {
                c * lo
            } else {
                c * hi
            };
            total = total.saturating_add(best);
        }
        total
    }

    fn objective_value(&self) -> i64 {
        let Some(obj) = &self.csp.objective else { return 0 };
        let terms = match obj {
            Objective::Max(t) | Objective::Min(t) => t,
        };
        let mut total: i64 = 0;
        for (n, c) in terms {
            let vi = self.var_index(n);
            let v = *self.domains[vi].iter().next().unwrap();
            total = total.saturating_add(c * v);
        }
        total
    }

    fn better(&self, candidate: i64, best: i64) -> bool {
        match &self.csp.objective {
            Some(Objective::Max(_)) => candidate > best,
            Some(Objective::Min(_)) => candidate < best,
            None => false,
        }
    }

    fn can_prune(&self, best: i64) -> bool {
        match &self.csp.objective {
            Some(Objective::Max(_)) => self.objective_bound() <= best,
            Some(Objective::Min(_)) => self.objective_bound() >= best,
            None => false,
        }
    }

    fn search(&mut self, best: &mut Option<(i64, BTreeMap<String, i64>)>) -> bool {
        self.nodes += 1;
        if !self.propagate() {
            return false;
        }
        if let Some((best_val, _)) = best {
            if self.can_prune(*best_val) {
                return false;
            }
        }
        let next = self.domains.iter().position(|d| d.len() > 1);
        match next {
            None => {
                let assignment: BTreeMap<String, i64> = self
                    .csp
                    .vars
                    .iter()
                    .enumerate()
                    .map(|(i, (n, _))| (n.clone(), *self.domains[i].iter().next().unwrap()))
                    .collect();
                if self.csp.objective.is_none() {
                    *best = Some((0, assignment));
                    return true;
                }
                let val = self.objective_value();
                let replace = match best {
                    None => true,
                    Some((b, _)) => self.better(val, *b),
                };
                if replace {
                    *best = Some((val, assignment));
                }
                false
            }
            Some(vi) => {
                let values: Vec<i64> = self.domains[vi].iter().copied().collect();
                for v in values {
                    let saved = self.domains.clone();
                    self.domains[vi] = BTreeSet::from([v]);
                    if self.search(best) {
                        return true;
                    }
                    self.domains = saved;
                    self.backtracks += 1;
                }
                false
            }
        }
    }
}

fn solve_subset(csp: &Csp, active: &[usize]) -> (Option<(i64, BTreeMap<String, i64>)>, u64, u64) {
    let mut solver = Solver::new(csp, active.to_vec());
    let mut best: Option<(i64, BTreeMap<String, i64>)> = None;
    solver.search(&mut best);
    (best, solver.nodes, solver.backtracks)
}

pub fn solve(csp: &Csp) -> SolveResult {
    let all: Vec<usize> = (0..csp.constraints.len()).collect();
    let (best, nodes, backtracks) = solve_subset(csp, &all);
    match best {
        Some((obj, assignment)) => {
            let objective = csp.objective.as_ref().map(|_| obj);
            SolveResult { status: Status::Sat { assignment, objective }, nodes, backtracks }
        }
        None => {
            let mut active: Vec<usize> = (0..csp.constraints.len()).collect();
            let mut i = 0;
            while i < active.len() {
                let mut trial = active.clone();
                trial.remove(i);
                let (res, _, _) = solve_subset(csp, &trial);
                if res.is_none() {
                    active = trial;
                } else {
                    i += 1;
                }
            }
            let core = active.iter().map(|&idx| csp.constraints[idx].id.clone()).collect();
            SolveResult { status: Status::Unsat { core }, nodes, backtracks }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAMPAIGN: &str = "\
var topik = 1, 2, 3, 4
var format = 1, 2, 3
var kanal = 1, 2, 3
var jadwal = 1..5
var anggaran = 1..5
constraint forbid format 3
constraint neq topik format
constraint le topik kanal
constraint lin topik + 2 * anggaran <= 10
constraint lin jadwal + anggaran >= 5
objective max 3 * topik + 2 * kanal + jadwal
";

    #[test]
    fn parse_campaign_and_solve_optimal() {
        let csp = parse_csp(CAMPAIGN).expect("parse");
        assert_eq!(csp.vars.len(), 5);
        assert_eq!(csp.constraints.len(), 5);
        let res = solve(&csp);
        match res.status {
            Status::Sat { assignment, objective } => {
                let obj = objective.expect("objective");
                assert_eq!(obj, 3 * assignment["topik"] + 2 * assignment["kanal"] + assignment["jadwal"]);
                assert_ne!(assignment["format"], 3);
                assert_ne!(assignment["topik"], assignment["format"]);
                assert!(assignment["topik"] <= assignment["kanal"]);
                assert!(assignment["topik"] + 2 * assignment["anggaran"] <= 10);
                assert!(assignment["jadwal"] + assignment["anggaran"] >= 5);
                assert_eq!(obj, 20);
                assert_eq!(assignment["topik"], 3);
                assert_eq!(assignment["format"], 1);
                assert_eq!(assignment["kanal"], 3);
                assert_eq!(assignment["jadwal"], 5);
                assert_eq!(assignment["anggaran"], 1);
            }
            other => panic!("expected sat, got {:?}", other),
        }
    }

    #[test]
    fn unsat_core_minimal() {
        let text = "\
var a = 1, 2, 3
var b = 1, 2, 3
constraint lt a b
constraint lt b a
constraint forbid a 1
";
        let csp = parse_csp(text).expect("parse");
        let res = solve(&csp);
        match res.status {
            Status::Unsat { core } => assert_eq!(core, vec!["c1".to_string(), "c2".to_string()]),
            other => panic!("expected unsat, got {:?}", other),
        }
    }

    #[test]
    fn deterministic_repeat() {
        let csp = parse_csp(CAMPAIGN).expect("parse");
        let a = solve(&csp);
        let b = solve(&csp);
        assert_eq!(a, b);
    }

    #[test]
    fn min_objective_and_sat_without_objective() {
        let csp = parse_csp("var x = 1..4\nvar y = 1..4\nconstraint lt x y\nobjective min x + y\n").expect("parse");
        match solve(&csp).status {
            Status::Sat { assignment, objective } => {
                assert_eq!(objective, Some(3));
                assert_eq!(assignment["x"], 1);
                assert_eq!(assignment["y"], 2);
            }
            other => panic!("expected sat, got {:?}", other),
        }
        let csp2 = parse_csp("var x = 2, 4\nvar y = 1..3\nconstraint lin x + y == 5\n").expect("parse");
        match solve(&csp2).status {
            Status::Sat { assignment, objective } => {
                assert_eq!(objective, None);
                assert_eq!(assignment["x"], 2);
                assert_eq!(assignment["y"], 3);
            }
            other => panic!("expected sat, got {:?}", other),
        }
    }

    #[test]
    fn parse_errors() {
        assert!(parse_csp("var x = 1..3\nconstraint neq x y\n").is_err());
        assert!(parse_csp("var x = 3..1\n").is_err());
        assert!(parse_csp("var x = 1\nvar x = 2\n").is_err());
        assert!(parse_csp("objective max x\n").is_err());
        assert!(parse_csp("var x = 1\nconstraint lin x <=\n").is_err());
    }
}
