use cstlr_core::jsonl::{fact_to_jsonl, parse_fact_jsonl_line, rb1_jsonl_to_fact, rb3_jsonl_to_fact};
use cstlr_core::kg::{parse_fact_line, verify_fact_hashes, Fact, Kg};
use cstlr_core::sha256::{sha256_file, sha256_hex};
use cstlr_core::trace::Trace;
use cstlr_cpm::av::{render_frame, synthesize, DEFAULT_RATE, DEFAULT_TOKEN_MS};
use cstlr_cpm::{derive, derive_grounded, kg_terminals, parse_cfg, provenance_facts, render_tree, start_symbol};
use cstlr_cs::{parse_csp, solve, Status};
use cstlr_datalog::{evaluate, parse_program};
use cstlr_tlr::{analyze, inputs_to_kg_facts, kg_facts_to_inputs, parse_tsv, results_to_kg_facts, AnalyzeParams};
mod serve;

use std::process::ExitCode;

const VERSION: &str = env!("CARGO_PKG_VERSION");

fn usage() -> String {
    format!(
        "cstlr {} — CSTLR-CPM deterministic zero-LLM engine\n\
\n\
Pemakaian:\n\
  cstlr version | --version\n\
  cstlr hash <teks>\n\
  cstlr hash-file <berkas>\n\
  cstlr trace-demo [--out <berkas.jsonl>]\n\
  cstlr verify-trace <berkas.jsonl> [--head <hash>]\n\
  cstlr kg init <db.sqlite>\n\
  cstlr kg add <db.sqlite> <subjek> <predikat> <objek> --source <s> --time <t>\n\
  cstlr kg import <db.sqlite> <fakta.txt>\n\
  cstlr kg query <db.sqlite> [--subject <s>] [--predicate <p>]\n\
  cstlr kg count <db.sqlite>\n\
  cstlr kg verify <db.sqlite>\n\
  cstlr kg digest <db.sqlite> [--expect <sha256>]\n\
  cstlr tlr analyze <berkas.tsv> [--z-min <f>] [--k <n>] [--lambda0 <f>] [--lambda1 <f>] [--gamma <f>] [--sigma <f>] [--min-tokens <n>] [--min-ttr <f>] [--min-entropy <f>]\n\
  cstlr datalog <program.dl> [--derived]\n\
  cstlr tlr to-kg <berkas.tsv> <db.sqlite> --source <s> --time <t> [opsi ambang]\n\
  cstlr tlr kg-load <berkas.tsv> <db.sqlite> --source <s> --time <t>\n\
  cstlr tlr analyze-kg <db.sqlite> [opsi ambang]\n\
  cstlr serve <db.sqlite> [--bind <addr:port>] [--max-requests <n>]\n\
  cstlr jsonl export <db.sqlite> [--out <berkas.jsonl>] [--subject <s>] [--predicate <p>]\n\
  cstlr jsonl import <db.sqlite> <berkas.jsonl> [--format cstlr|rb1|rb3] [--source <s>] [--time <t>]\n\
  cstlr cs solve <berkas.csp>\n\
  cstlr cfg derive <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]\n\
  cstlr cfg derive-kg <db.sqlite> <berkas.cfg> --source <s> --time <t> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]\n\
  cstlr cfg derive-grounded <db.sqlite> <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]\n\
  cstlr av synth <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.wav>] [--sample-rate <n>] [--token-ms <n>] [--max-depth <n>] [--max-steps <n>]\n\
  cstlr av frame <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.pgm>] [--width <n>] [--height <n>] [--cell <n>] [--max-depth <n>] [--max-steps <n>]\n\
\n\
Keluaran deterministik; tanpa dependensi crate eksternal; KG memakai libsqlite3 sistem via FFI.",
        VERSION
    )
}

fn fail(msg: &str, code: u8) -> ExitCode {
    eprintln!("CSTLR ERROR: {}", msg);
    ExitCode::from(code)
}

fn need_arg(args: &[String], idx: &mut usize, name: &str) -> Result<String, String> {
    *idx += 1;
    args.get(*idx).cloned().ok_or_else(|| format!("opsi {} butuh nilai", name))
}

fn parse_f64_arg(value: &str, name: &str) -> Result<f64, String> {
    let v: f64 = value.parse().map_err(|_| format!("nilai {} tidak valid: {:?}", name, value))?;
    if !v.is_finite() {
        return Err(format!("nilai {} harus berhingga", name));
    }
    Ok(v)
}

fn parse_usize_arg(value: &str, name: &str) -> Result<usize, String> {
    value.parse().map_err(|_| format!("nilai {} tidak valid: {:?}", name, value))
}

fn demo_trace() -> Trace {
    let mut trace = Trace::new();
    trace.append("input", "fakta: harga beras naik 12% di pasar tradisional jakarta");
    trace.append("rule", "kleinberg: burst terdeteksi pada jendela 5..8");
    trace.append("evidence", "sumber: bmkg, bulog, kemenkeu (3 sumber independen)");
    trace.append("zscore", "z=0.8433 lintas 3 sumber; ambang 0.5; k=2");
    trace.append(
        "synthesis",
        "harga beras naik di pasar tradisional jakarta selama minggu kedua desember",
    );
    let head = trace.head().to_string();
    trace.append("verdict", &format!("accepted=true; evidence_hash={}", head));
    trace
}

fn cmd_trace_demo(args: &[String]) -> ExitCode {
    let mut out: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--out" => match need_arg(args, &mut i, "--out") {
                Ok(v) => out = Some(v),
                Err(e) => return fail(&e, 2),
            },
            other => return fail(&format!("argumen tidak dikenal untuk trace-demo: {}", other), 2),
        }
        i += 1;
    }
    let trace = demo_trace();
    match out {
        Some(path) => match std::fs::write(&path, trace.to_jsonl()) {
            Ok(()) => {
                println!(
                    "TRACE_WRITTEN steps={} head={} path={}",
                    trace.records().len(),
                    trace.head(),
                    path
                );
                ExitCode::SUCCESS
            }
            Err(e) => fail(&format!("gagal menulis {}: {}", path, e), 1),
        },
        None => {
            print!("{}", trace.to_jsonl());
            ExitCode::SUCCESS
        }
    }
}

fn cmd_verify_trace(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut expected_head: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--head" => match need_arg(args, &mut i, "--head") {
                Ok(v) => expected_head = Some(v),
                Err(e) => return fail(&e, 2),
            },
            other => {
                if other.starts_with("--") {
                    return fail(&format!("opsi tidak dikenal untuk verify-trace: {}", other), 2);
                }
                if file.is_some() {
                    return fail("verify-trace butuh tepat satu berkas", 2);
                }
                file = Some(other.to_string());
            }
        }
        i += 1;
    }
    let file = match file {
        Some(f) => f,
        None => return fail("verify-trace butuh satu berkas", 2),
    };
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) => return fail(&format!("gagal membaca {}: {}", file, e), 1),
    };
    match Trace::verify_jsonl(&text) {
        Ok(summary) => {
            if let Some(head) = expected_head {
                if summary.head != head {
                    eprintln!("TRACE_INVALID: head {} != {}", summary.head, head);
                    return ExitCode::from(1);
                }
            }
            println!("TRACE_OK steps={} head={}", summary.steps, summary.head);
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("TRACE_INVALID: {}", e);
            ExitCode::from(1)
        }
    }
}

fn cmd_kg(args: &[String]) -> ExitCode {
    if args.is_empty() {
        return fail("kg butuh subperintah: init|add|import|query|count|verify", 2);
    }
    match args[0].as_str() {
        "init" => {
            if args.len() != 2 {
                return fail("kg init butuh <db.sqlite>", 2);
            }
            match Kg::open(&args[1]) {
                Ok(kg) => match kg.count() {
                    Ok(n) => {
                        println!("KG_OK db={} schema=1 facts={}", args[1], n);
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(&e, 1),
                },
                Err(e) => fail(&e, 1),
            }
        }
        "add" => {
            if args.len() < 5 {
                return fail("kg add butuh <db> <subjek> <predikat> <objek> --source <s> --time <t>", 2);
            }
            let db = &args[1];
            let (subject, predicate, object) = (&args[2], &args[3], &args[4]);
            let mut source: Option<String> = None;
            let mut time: Option<String> = None;
            let mut i = 5;
            while i < args.len() {
                match args[i].as_str() {
                    "--source" => match need_arg(args, &mut i, "--source") {
                        Ok(v) => source = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--time" => match need_arg(args, &mut i, "--time") {
                        Ok(v) => time = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    other => return fail(&format!("argumen tidak dikenal untuk kg add: {}", other), 2),
                }
                i += 1;
            }
            let (source, time) = match (source, time) {
                (Some(s), Some(t)) => (s, t),
                _ => return fail("kg add wajib --source dan --time", 2),
            };
            let fact = Fact::new(subject, predicate, object, &source, &time);
            if let Err(e) = cstlr_core::kg::validate_fact_fields(subject, predicate, object, &source, &time) {
                return fail(&e, 2);
            }
            let kg = match Kg::open(db) {
                Ok(k) => k,
                Err(e) => return fail(&e, 1),
            };
            match kg.add_fact(&fact) {
                Ok(true) => {
                    println!("FACT_ADDED {}", fact.canonical_line());
                    ExitCode::SUCCESS
                }
                Ok(false) => {
                    println!("FACT_EXISTS {}", fact.canonical_line());
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e, 1),
            }
        }
        "import" => {
            if args.len() != 3 {
                return fail("kg import butuh <db> <fakta.txt>", 2);
            }
            let text = match std::fs::read_to_string(&args[2]) {
                Ok(t) => t,
                Err(e) => return fail(&format!("gagal membaca {}: {}", args[2], e), 1),
            };
            let mut facts = Vec::new();
            for (idx, raw) in text.lines().enumerate() {
                let line = raw.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                match parse_fact_line(line) {
                    Ok(f) => facts.push(f),
                    Err(e) => return fail(&format!("baris {}: {}", idx + 1, e), 1),
                }
            }
            let kg = match Kg::open(&args[1]) {
                Ok(k) => k,
                Err(e) => return fail(&e, 1),
            };
            match kg.import_facts(&facts) {
                Ok((added, existed)) => {
                    println!("KG_IMPORT added={} existed={}", added, existed);
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e, 1),
            }
        }
        "query" => {
            if args.len() < 2 {
                return fail("kg query butuh <db> [--subject <s>] [--predicate <p>]", 2);
            }
            let db = &args[1];
            let mut subject: Option<String> = None;
            let mut predicate: Option<String> = None;
            let mut i = 2;
            while i < args.len() {
                match args[i].as_str() {
                    "--subject" => match need_arg(args, &mut i, "--subject") {
                        Ok(v) => subject = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--predicate" => match need_arg(args, &mut i, "--predicate") {
                        Ok(v) => predicate = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    other => return fail(&format!("argumen tidak dikenal untuk kg query: {}", other), 2),
                }
                i += 1;
            }
            let kg = match Kg::open(db) {
                Ok(k) => k,
                Err(e) => return fail(&e, 1),
            };
            match kg.query(subject.as_deref(), predicate.as_deref()) {
                Ok(rows) => {
                    for f in &rows {
                        println!("{}", f.canonical_line());
                    }
                    println!("KG_QUERY rows={}", rows.len());
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e, 1),
            }
        }
        "count" => {
            if args.len() != 2 {
                return fail("kg count butuh <db>", 2);
            }
            let kg = match Kg::open(&args[1]) {
                Ok(k) => k,
                Err(e) => return fail(&e, 1),
            };
            match kg.count() {
                Ok(n) => {
                    println!("KG_COUNT n={}", n);
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e, 1),
            }
        }
        "verify" => cmd_kg_verify(&args[1..]),
        "digest" => cmd_kg_digest(&args[1..]),
        other => fail(&format!("subperintah kg tidak dikenal: {}", other), 2),
    }
}

fn cmd_tlr_kg(sub: &str, args: &[String]) -> ExitCode {
    let load = sub == "kg-load";
    let mut positional: Vec<String> = Vec::new();
    let mut source: Option<String> = None;
    let mut time: Option<String> = None;
    let mut params = AnalyzeParams::default();
    let mut i = 0;
    while i < args.len() {
        let name = args[i].as_str();
        match name {
            "--source" if load => match need_arg(args, &mut i, name) {
                Ok(v) => source = Some(v),
                Err(e) => return fail(&e, 2),
            },
            "--time" if load => match need_arg(args, &mut i, name) {
                Ok(v) => time = Some(v),
                Err(e) => return fail(&e, 2),
            },
            "--z-min" | "--k" | "--lambda0" | "--lambda1" | "--gamma" | "--sigma" | "--min-tokens" | "--min-ttr" | "--min-entropy"
                if !load =>
            {
                let value = match need_arg(args, &mut i, name) {
                    Ok(v) => v,
                    Err(e) => return fail(&e, 2),
                };
                let res: Result<(), String> = match name {
                    "--z-min" => parse_f64_arg(&value, name).map(|v| params.z_min = v),
                    "--k" => parse_usize_arg(&value, name).map(|v| params.k = v),
                    "--lambda0" => parse_f64_arg(&value, name).map(|v| params.kleinberg.lambda0 = v),
                    "--lambda1" => parse_f64_arg(&value, name).map(|v| params.kleinberg.lambda1 = v),
                    "--gamma" => parse_f64_arg(&value, name).map(|v| params.kleinberg.gamma = v),
                    "--sigma" => parse_f64_arg(&value, name).map(|v| params.kleinberg.sigma = v),
                    "--min-tokens" => parse_usize_arg(&value, name).map(|v| params.antislop.min_tokens = v),
                    "--min-ttr" => parse_f64_arg(&value, name).map(|v| params.antislop.min_ttr = v),
                    _ => parse_f64_arg(&value, name).map(|v| params.antislop.min_entropy = v),
                };
                if let Err(e) = res {
                    return fail(&e, 2);
                }
            }
            other => {
                if other.starts_with("--") {
                    return fail(&format!("opsi tidak dikenal untuk tlr {}: {}", sub, other), 2);
                }
                positional.push(other.to_string());
            }
        }
        i += 1;
    }
    if load {
        if positional.len() != 2 {
            return fail("tlr kg-load butuh <berkas.tsv> <db.sqlite>", 2);
        }
        let source = match source {
            Some(s) => s,
            None => return fail("tlr kg-load wajib --source <s>", 2),
        };
        let time = match time {
            Some(t) => t,
            None => return fail("tlr kg-load wajib --time <t>", 2),
        };
        let text = match std::fs::read_to_string(&positional[0]) {
            Ok(t) => t,
            Err(e) => return fail(&format!("gagal membaca {}: {}", positional[0], e), 1),
        };
        let inputs = match parse_tsv(&text) {
            Ok(v) => v,
            Err(e) => return fail(&e, 1),
        };
        let facts = match inputs_to_kg_facts(&inputs, &source, &time) {
            Ok(f) => f,
            Err(e) => return fail(&e, 2),
        };
        let kg = match Kg::open(&positional[1]) {
            Ok(k) => k,
            Err(e) => return fail(&e, 1),
        };
        return match kg.import_facts(&facts) {
            Ok((added, existed)) => {
                println!("TLR_KG_LOAD facts={} added={} existed={}", facts.len(), added, existed);
                ExitCode::SUCCESS
            }
            Err(e) => fail(&e, 1),
        };
    }
    if positional.len() != 1 {
        return fail("tlr analyze-kg butuh <db.sqlite>", 2);
    }
    if params.k == 0 {
        return fail("--k minimal 1", 2);
    }
    if params.kleinberg.lambda0 <= 0.0 || params.kleinberg.lambda1 <= 0.0 || params.kleinberg.lambda1 < params.kleinberg.lambda0 {
        return fail("lambda0/lambda1 harus > 0 dan lambda1 >= lambda0", 2);
    }
    if params.kleinberg.gamma < 0.0 || params.kleinberg.sigma <= 0.0 {
        return fail("gamma harus >= 0 dan sigma > 0", 2);
    }
    let kg = match Kg::open(&positional[0]) {
        Ok(k) => k,
        Err(e) => return fail(&e, 1),
    };
    let mut facts = Vec::new();
    for predicate in cstlr_tlr::TLR_KG_INPUT_PREDICATES {
        match kg.query(None, Some(predicate)) {
            Ok(mut rows) => facts.append(&mut rows),
            Err(e) => return fail(&e, 1),
        }
    }
    let inputs = match kg_facts_to_inputs(&facts) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("TLR_KG_INVALID: {}", e);
            return ExitCode::from(2);
        }
    };
    if inputs.is_empty() {
        eprintln!("TLR_KG_INVALID: tidak ada fakta tlr_sample/tlr_text di KG");
        return ExitCode::from(2);
    }
    let mut outputs = Vec::new();
    for input in &inputs {
        match analyze(input, &params) {
            Ok(r) => outputs.push(r),
            Err(e) => return fail(&format!("{}: {}", input.keyword, e), 1),
        }
    }
    for r in &outputs {
        println!("{}", r.canonical_json());
    }
    ExitCode::SUCCESS
}

fn cmd_tlr(args: &[String]) -> ExitCode {
    if args.is_empty() {
        return fail("tlr butuh subperintah: analyze|to-kg|kg-load|analyze-kg", 2);
    }
    let sub = args[0].as_str();
    if sub == "kg-load" || sub == "analyze-kg" {
        return cmd_tlr_kg(sub, &args[1..]);
    }
    let to_kg = match sub {
        "analyze" => false,
        "to-kg" => true,
        other => return fail(&format!("subperintah tlr tidak dikenal: {}", other), 2),
    };
    if args.len() < 2 {
        return fail(&format!("tlr {} butuh <berkas.tsv>", sub), 2);
    }
    let path = &args[1];
    let mut db: Option<String> = None;
    let mut source: Option<String> = None;
    let mut time: Option<String> = None;
    let mut i = 2;
    if to_kg {
        if args.len() < 3 {
            return fail("tlr to-kg butuh <berkas.tsv> <db.sqlite> --source <s> --time <t>", 2);
        }
        db = Some(args[2].clone());
        i = 3;
    }
    let mut params = AnalyzeParams::default();
    while i < args.len() {
        let name = args[i].as_str();
        let value = match need_arg(args, &mut i, name) {
            Ok(v) => v,
            Err(e) => return fail(&e, 2),
        };
        let res: Result<(), String> = match name {
            "--source" if to_kg => {
                source = Some(value);
                Ok(())
            }
            "--time" if to_kg => {
                time = Some(value);
                Ok(())
            }
            "--z-min" => parse_f64_arg(&value, name).map(|v| params.z_min = v),
            "--k" => parse_usize_arg(&value, name).map(|v| params.k = v),
            "--lambda0" => parse_f64_arg(&value, name).map(|v| params.kleinberg.lambda0 = v),
            "--lambda1" => parse_f64_arg(&value, name).map(|v| params.kleinberg.lambda1 = v),
            "--gamma" => parse_f64_arg(&value, name).map(|v| params.kleinberg.gamma = v),
            "--sigma" => parse_f64_arg(&value, name).map(|v| params.kleinberg.sigma = v),
            "--min-tokens" => parse_usize_arg(&value, name).map(|v| params.antislop.min_tokens = v),
            "--min-ttr" => parse_f64_arg(&value, name).map(|v| params.antislop.min_ttr = v),
            "--min-entropy" => parse_f64_arg(&value, name).map(|v| params.antislop.min_entropy = v),
            other => Err(format!("opsi tidak dikenal untuk tlr {}: {}", sub, other)),
        };
        if let Err(e) = res {
            return fail(&e, 2);
        }
        i += 1;
    }
    if params.k == 0 {
        return fail("--k minimal 1", 2);
    }
    if params.kleinberg.lambda0 <= 0.0 || params.kleinberg.lambda1 <= 0.0 || params.kleinberg.lambda1 < params.kleinberg.lambda0 {
        return fail("lambda0/lambda1 harus > 0 dan lambda1 >= lambda0", 2);
    }
    if params.kleinberg.gamma < 0.0 || params.kleinberg.sigma <= 0.0 {
        return fail("gamma harus >= 0 dan sigma > 0", 2);
    }
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) => return fail(&format!("gagal membaca {}: {}", path, e), 1),
    };
    let inputs = match parse_tsv(&text) {
        Ok(v) => v,
        Err(e) => return fail(&e, 1),
    };
    let mut outputs = Vec::new();
    for input in &inputs {
        match analyze(input, &params) {
            Ok(r) => outputs.push(r),
            Err(e) => return fail(&format!("{}: {}", input.keyword, e), 1),
        }
    }
    if !to_kg {
        for r in &outputs {
            println!("{}", r.canonical_json());
        }
        return ExitCode::SUCCESS;
    }
    let db = db.unwrap_or_default();
    let source = match source {
        Some(s) => s,
        None => return fail("tlr to-kg wajib --source <s>", 2),
    };
    let time = match time {
        Some(t) => t,
        None => return fail("tlr to-kg wajib --time <t>", 2),
    };
    let facts = match results_to_kg_facts(&outputs, &source, &time) {
        Ok(f) => f,
        Err(e) => return fail(&e, 1),
    };
    let kg = match Kg::open(&db) {
        Ok(k) => k,
        Err(e) => return fail(&e, 1),
    };
    match kg.import_facts(&facts) {
        Ok((added, existed)) => {
            println!("TLR_KG facts={} added={} existed={}", facts.len(), added, existed);
            ExitCode::SUCCESS
        }
        Err(e) => fail(&e, 1),
    }
}

fn cmd_kg_verify(args: &[String]) -> ExitCode {
    if args.len() != 1 {
        return fail("kg verify butuh <db.sqlite>", 2);
    }
    let kg = match Kg::open(&args[0]) {
        Ok(k) => k,
        Err(e) => return fail(&e, 1),
    };
    let facts = match kg.query(None, None) {
        Ok(f) => f,
        Err(e) => return fail(&e, 1),
    };
    let bad = verify_fact_hashes(&facts);
    if bad.is_empty() {
        println!("KG_VERIFY_OK facts={}", facts.len());
        ExitCode::SUCCESS
    } else {
        for (fact, expected) in &bad {
            println!(
                "KG_TAMPERED subject={} predicate={} object={} stored={} expected={}",
                fact.subject, fact.predicate, fact.object, fact.evidence_hash, expected
            );
        }
        println!("KG_VERIFY_FAIL facts={} tampered={}", facts.len(), bad.len());
        ExitCode::from(1)
    }
}

fn cmd_kg_digest(args: &[String]) -> ExitCode {
    let mut db: Option<String> = None;
    let mut expect: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--expect" => match need_arg(args, &mut i, "--expect") {
                Ok(v) => expect = Some(v),
                Err(e) => return fail(&e, 2),
            },
            other if other.starts_with("--") => {
                return fail(&format!("opsi tidak dikenal untuk kg digest: {}", other), 2)
            }
            other => {
                if db.is_none() {
                    db = Some(other.to_string());
                } else {
                    return fail("kg digest butuh tepat satu <db.sqlite>", 2);
                }
            }
        }
        i += 1;
    }
    let db = match db {
        Some(d) => d,
        None => return fail("kg digest butuh <db.sqlite>", 2),
    };
    let kg = match Kg::open(&db) {
        Ok(k) => k,
        Err(e) => return fail(&e, 1),
    };
    match kg.digest() {
        Ok((digest, n)) => {
            println!("KG_DIGEST sha256={} facts={}", digest, n);
            match expect {
                Some(exp) => {
                    if exp == digest {
                        println!("KG_DIGEST_COCOK");
                        ExitCode::SUCCESS
                    } else {
                        println!("KG_DIGEST_BEDA expected={}", exp);
                        ExitCode::from(1)
                    }
                }
                None => ExitCode::SUCCESS,
            }
        }
        Err(e) => fail(&e, 1),
    }
}

fn cmd_datalog(args: &[String]) -> ExitCode {
    let mut file: Option<String> = None;
    let mut derived_only = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--derived" => derived_only = true,
            other => {
                if other.starts_with("--") {
                    return fail(&format!("opsi tidak dikenal untuk datalog: {}", other), 2);
                }
                if file.is_some() {
                    return fail("datalog butuh tepat satu berkas", 2);
                }
                file = Some(other.to_string());
            }
        }
        i += 1;
    }
    let file = match file {
        Some(f) => f,
        None => return fail("datalog butuh satu berkas program", 2),
    };
    let text = match std::fs::read_to_string(&file) {
        Ok(t) => t,
        Err(e) => return fail(&format!("gagal membaca {}: {}", file, e), 1),
    };
    let program = match parse_program(&text) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("DATALOG_INVALID: {}", e);
            return ExitCode::from(2);
        }
    };
    let evaluated = match evaluate(&program) {
        Ok(ev) => ev,
        Err(e) => {
            eprintln!("DATALOG_INVALID: {}", e);
            return ExitCode::from(2);
        }
    };
    let text_out = evaluated.to_text(derived_only);
    if !text_out.is_empty() {
        print!("{}", text_out);
    }
    println!("{}", evaluated.summary_line());
    ExitCode::SUCCESS
}

fn cmd_jsonl(args: &[String]) -> ExitCode {
    if args.is_empty() {
        return fail("jsonl butuh subperintah: export|import", 2);
    }
    let sub = args[0].as_str();
    match sub {
        "export" => {
            let mut db: Option<String> = None;
            let mut out: Option<String> = None;
            let mut subject: Option<String> = None;
            let mut predicate: Option<String> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--out" => match need_arg(args, &mut i, "--out") {
                        Ok(v) => out = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--subject" => match need_arg(args, &mut i, "--subject") {
                        Ok(v) => subject = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--predicate" => match need_arg(args, &mut i, "--predicate") {
                        Ok(v) => predicate = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    other => {
                        if other.starts_with("--") {
                            return fail(&format!("opsi tidak dikenal untuk jsonl export: {}", other), 2);
                        }
                        if db.is_some() {
                            return fail("jsonl export butuh tepat satu db", 2);
                        }
                        db = Some(other.to_string());
                    }
                }
                i += 1;
            }
            let db = match db {
                Some(d) => d,
                None => return fail("jsonl export butuh <db.sqlite>", 2),
            };
            let kg = match Kg::open(&db) {
                Ok(k) => k,
                Err(e) => return fail(&e, 1),
            };
            let facts = match kg.query(subject.as_deref(), predicate.as_deref()) {
                Ok(f) => f,
                Err(e) => return fail(&e, 1),
            };
            let mut text = String::new();
            for fact in &facts {
                text.push_str(&fact_to_jsonl(fact));
                text.push('\n');
            }
            match out {
                Some(path) => match std::fs::write(&path, &text) {
                    Ok(()) => {
                        println!("JSONL_EXPORT facts={} path={}", facts.len(), path);
                        ExitCode::SUCCESS
                    }
                    Err(e) => fail(&format!("gagal menulis {}: {}", path, e), 1),
                },
                None => {
                    print!("{}", text);
                    eprintln!("JSONL_EXPORT facts={}", facts.len());
                    ExitCode::SUCCESS
                }
            }
        }
        "import" => {
            let mut db: Option<String> = None;
            let mut file: Option<String> = None;
            let mut format = "cstlr".to_string();
            let mut source: Option<String> = None;
            let mut time: Option<String> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--format" => match need_arg(args, &mut i, "--format") {
                        Ok(v) => format = v,
                        Err(e) => return fail(&e, 2),
                    },
                    "--source" => match need_arg(args, &mut i, "--source") {
                        Ok(v) => source = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--time" => match need_arg(args, &mut i, "--time") {
                        Ok(v) => time = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    other => {
                        if other.starts_with("--") {
                            return fail(&format!("opsi tidak dikenal untuk jsonl import: {}", other), 2);
                        }
                        if db.is_none() {
                            db = Some(other.to_string());
                        } else if file.is_none() {
                            file = Some(other.to_string());
                        } else {
                            return fail("jsonl import butuh <db.sqlite> dan <berkas.jsonl>", 2);
                        }
                    }
                }
                i += 1;
            }
            let (db, file) = match (db, file) {
                (Some(d), Some(f)) => (d, f),
                _ => return fail("jsonl import butuh <db.sqlite> <berkas.jsonl>", 2),
            };
            if format != "cstlr" && format != "rb1" && format != "rb3" {
                return fail(&format!("format jsonl tidak dikenal: {} (pakai cstlr|rb1|rb3)", format), 2);
            }
            if format != "cstlr" {
                if source.is_none() || time.is_none() {
                    return fail("jsonl import format rb1/rb3 wajib --source dan --time", 2);
                }
            }
            let src = source.clone().unwrap_or_default();
            let tm = time.clone().unwrap_or_default();
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return fail(&format!("gagal membaca {}: {}", file, e), 1),
            };
            let mut facts = Vec::new();
            for (idx, raw) in text.lines().enumerate() {
                let line = raw.trim();
                if line.is_empty() {
                    continue;
                }
                let parsed = match format.as_str() {
                    "cstlr" => parse_fact_jsonl_line(line),
                    "rb1" => rb1_jsonl_to_fact(line, &src, &tm),
                    _ => rb3_jsonl_to_fact(line, &src, &tm),
                };
                match parsed {
                    Ok(f) => facts.push(f),
                    Err(e) => {
                        eprintln!("JSONL_INVALID: baris {}: {}", idx + 1, e);
                        return ExitCode::from(2);
                    }
                }
            }
            let kg = match Kg::open(&db) {
                Ok(k) => k,
                Err(e) => return fail(&e, 1),
            };
            match kg.import_facts(&facts) {
                Ok((added, existed)) => {
                    println!("JSONL_IMPORT facts={} added={} existed={}", facts.len(), added, existed);
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&e, 1),
            }
        }
        other => fail(&format!("subperintah jsonl tidak dikenal: {}", other), 2),
    }
}

fn cmd_cs(args: &[String]) -> ExitCode {
    if args.is_empty() {
        return fail("cs butuh subperintah: solve <berkas.csp>", 2);
    }
    match args[0].as_str() {
        "solve" => {
            if args.len() != 2 {
                return fail("cs solve butuh <berkas.csp>", 2);
            }
            let text = match std::fs::read_to_string(&args[1]) {
                Ok(t) => t,
                Err(e) => return fail(&format!("gagal membaca {}: {}", args[1], e), 1),
            };
            let csp = match parse_csp(&text) {
                Ok(c) => c,
                Err(e) => {
                    eprintln!("CS_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let res = solve(&csp);
            match res.status {
                Status::Sat { assignment, objective } => {
                    for (name, val) in &assignment {
                        println!("{} = {}", name, val);
                    }
                    match objective {
                        Some(obj) => println!(
                            "CS_OPTIMAL objective={} nodes={} backtracks={}",
                            obj, res.nodes, res.backtracks
                        ),
                        None => println!("CS_SAT nodes={} backtracks={}", res.nodes, res.backtracks),
                    }
                }
                Status::Unsat { core } => println!(
                    "CS_UNSAT core={} nodes={} backtracks={}",
                    core.join(","),
                    res.nodes,
                    res.backtracks
                ),
            }
            ExitCode::SUCCESS
        }
        other => fail(&format!("subperintah cs tidak dikenal: {}", other), 2),
    }
}

fn cmd_cfg(args: &[String]) -> ExitCode {
    if args.is_empty() {
        return fail("cfg butuh subperintah: derive <berkas.cfg>", 2);
    }
    match args[0].as_str() {
        "derive" => {
            let mut file: Option<String> = None;
            let mut start: Option<String> = None;
            let mut seed: u64 = 0;
            let mut max_depth: usize = 32;
            let mut max_steps: usize = 1000;
            let mut tree = false;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--start" => match need_arg(args, &mut i, "--start") {
                        Ok(v) => start = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--seed" => match need_arg(args, &mut i, "--seed") {
                        Ok(v) => match v.parse::<u64>() {
                            Ok(n) => seed = n,
                            Err(_) => return fail(&format!("seed tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-depth" => match need_arg(args, &mut i, "--max-depth") {
                        Ok(v) => match parse_usize_arg(&v, "--max-depth") {
                            Ok(n) if n > 0 => max_depth = n,
                            _ => return fail(&format!("max-depth tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-steps" => match need_arg(args, &mut i, "--max-steps") {
                        Ok(v) => match parse_usize_arg(&v, "--max-steps") {
                            Ok(n) if n > 0 => max_steps = n,
                            _ => return fail(&format!("max-steps tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--tree" => tree = true,
                    other => {
                        if other.starts_with("--") {
                            return fail(&format!("opsi tidak dikenal untuk cfg derive: {}", other), 2);
                        }
                        if file.is_none() {
                            file = Some(other.to_string());
                        } else {
                            return fail("cfg derive butuh satu <berkas.cfg>", 2);
                        }
                    }
                }
                i += 1;
            }
            let file = match file {
                Some(f) => f,
                None => return fail("cfg derive butuh <berkas.cfg>", 2),
            };
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return fail(&format!("gagal membaca {}: {}", file, e), 1),
            };
            let grammar = match parse_cfg(&text) {
                Ok(g) => g,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let start_sym = match start_symbol(&grammar, start.as_deref()) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let d = match derive(&grammar, &start_sym, seed, max_depth, max_steps) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            if tree {
                print!("{}", render_tree(&d));
            }
            println!("CFG_TEXT {}", d.text);
            println!(
                "CFG_DERIVED steps={} leaves={} seed={} start={} text_sha256={}",
                d.steps, d.leaves, seed, start_sym, d.text_sha256
            );
            ExitCode::SUCCESS
        }
        "derive-kg" => {
            let mut db: Option<String> = None;
            let mut file: Option<String> = None;
            let mut start: Option<String> = None;
            let mut seed: u64 = 0;
            let mut max_depth: usize = 32;
            let mut max_steps: usize = 1000;
            let mut tree = false;
            let mut source: Option<String> = None;
            let mut time: Option<String> = None;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--start" => match need_arg(args, &mut i, "--start") {
                        Ok(v) => start = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--seed" => match need_arg(args, &mut i, "--seed") {
                        Ok(v) => match v.parse::<u64>() {
                            Ok(n) => seed = n,
                            Err(_) => return fail(&format!("seed tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-depth" => match need_arg(args, &mut i, "--max-depth") {
                        Ok(v) => match parse_usize_arg(&v, "--max-depth") {
                            Ok(n) if n > 0 => max_depth = n,
                            _ => return fail(&format!("max-depth tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-steps" => match need_arg(args, &mut i, "--max-steps") {
                        Ok(v) => match parse_usize_arg(&v, "--max-steps") {
                            Ok(n) if n > 0 => max_steps = n,
                            _ => return fail(&format!("max-steps tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--source" => match need_arg(args, &mut i, "--source") {
                        Ok(v) => source = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--time" => match need_arg(args, &mut i, "--time") {
                        Ok(v) => time = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--tree" => tree = true,
                    other => {
                        if other.starts_with("--") {
                            return fail(&format!("opsi tidak dikenal untuk cfg derive-kg: {}", other), 2);
                        }
                        if db.is_none() {
                            db = Some(other.to_string());
                        } else if file.is_none() {
                            file = Some(other.to_string());
                        } else {
                            return fail("cfg derive-kg butuh <db.sqlite> dan <berkas.cfg>", 2);
                        }
                    }
                }
                i += 1;
            }
            let db = match db {
                Some(d) => d,
                None => return fail("cfg derive-kg butuh <db.sqlite>", 2),
            };
            let file = match file {
                Some(f) => f,
                None => return fail("cfg derive-kg butuh <berkas.cfg>", 2),
            };
            let source = match source {
                Some(s) => s,
                None => return fail("cfg derive-kg wajib --source <s>", 2),
            };
            let time = match time {
                Some(t) => t,
                None => return fail("cfg derive-kg wajib --time <t>", 2),
            };
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return fail(&format!("gagal membaca {}: {}", file, e), 1),
            };
            let grammar = match parse_cfg(&text) {
                Ok(g) => g,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let start_sym = match start_symbol(&grammar, start.as_deref()) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let d = match derive(&grammar, &start_sym, seed, max_depth, max_steps) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let facts = match provenance_facts(&d, &start_sym, seed, &source, &time) {
                Ok(f) => f,
                Err(e) => return fail(&e, 2),
            };
            let kg = match Kg::open(&db) {
                Ok(k) => k,
                Err(e) => return fail(&e, 1),
            };
            let (added, existed) = match kg.import_facts(&facts) {
                Ok(v) => v,
                Err(e) => return fail(&e, 1),
            };
            if tree {
                print!("{}", render_tree(&d));
            }
            println!("CFG_TEXT {}", d.text);
            println!(
                "CFG_DERIVED steps={} leaves={} seed={} start={} text_sha256={}",
                d.steps, d.leaves, seed, start_sym, d.text_sha256
            );
            println!("CFG_KG facts={} added={} existed={}", facts.len(), added, existed);
            ExitCode::SUCCESS
        }
        "derive-grounded" => {
            let mut db: Option<String> = None;
            let mut file: Option<String> = None;
            let mut start: Option<String> = None;
            let mut seed: u64 = 0;
            let mut max_depth: usize = 32;
            let mut max_steps: usize = 1000;
            let mut tree = false;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--start" => match need_arg(args, &mut i, "--start") {
                        Ok(v) => start = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--seed" => match need_arg(args, &mut i, "--seed") {
                        Ok(v) => match v.parse::<u64>() {
                            Ok(n) => seed = n,
                            Err(_) => return fail(&format!("seed tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-depth" => match need_arg(args, &mut i, "--max-depth") {
                        Ok(v) => match parse_usize_arg(&v, "--max-depth") {
                            Ok(n) if n > 0 => max_depth = n,
                            _ => return fail(&format!("max-depth tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-steps" => match need_arg(args, &mut i, "--max-steps") {
                        Ok(v) => match parse_usize_arg(&v, "--max-steps") {
                            Ok(n) if n > 0 => max_steps = n,
                            _ => return fail(&format!("max-steps tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--tree" => tree = true,
                    other => {
                        if other.starts_with("--") {
                            return fail(&format!("opsi tidak dikenal untuk cfg derive-grounded: {}", other), 2);
                        }
                        if db.is_none() {
                            db = Some(other.to_string());
                        } else if file.is_none() {
                            file = Some(other.to_string());
                        } else {
                            return fail("cfg derive-grounded butuh <db.sqlite> dan <berkas.cfg>", 2);
                        }
                    }
                }
                i += 1;
            }
            let db = match db {
                Some(d) => d,
                None => return fail("cfg derive-grounded butuh <db.sqlite>", 2),
            };
            let file = match file {
                Some(f) => f,
                None => return fail("cfg derive-grounded butuh <berkas.cfg>", 2),
            };
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return fail(&format!("gagal membaca {}: {}", file, e), 1),
            };
            let grammar = match parse_cfg(&text) {
                Ok(g) => g,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let start_sym = match start_symbol(&grammar, start.as_deref()) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let kg = match Kg::open(&db) {
                Ok(k) => k,
                Err(e) => return fail(&e, 1),
            };
            let facts = match kg.query(None, None) {
                Ok(f) => f,
                Err(e) => return fail(&e, 1),
            };
            let allowed = kg_terminals(&facts);
            let (d, alts) = match derive_grounded(&grammar, &start_sym, seed, max_depth, max_steps, &allowed) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("CFG_GROUNDED_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            if tree {
                print!("{}", render_tree(&d));
            }
            println!("CFG_TEXT {}", d.text);
            println!(
                "CFG_DERIVED steps={} leaves={} seed={} start={} text_sha256={}",
                d.steps, d.leaves, seed, start_sym, d.text_sha256
            );
            println!("CFG_GROUNDED facts={} terminals={} alternatives={}", facts.len(), allowed.len(), alts);
            ExitCode::SUCCESS
        }
        other => fail(&format!("subperintah cfg tidak dikenal: {}", other), 2),
    }
}

fn cmd_av(args: &[String]) -> ExitCode {
    if args.is_empty() {
        return fail("av butuh subperintah: synth <berkas.cfg>", 2);
    }
    match args[0].as_str() {
        "synth" => {
            let mut file: Option<String> = None;
            let mut start: Option<String> = None;
            let mut seed: u64 = 0;
            let mut max_depth: usize = 32;
            let mut max_steps: usize = 1000;
            let mut out: Option<String> = None;
            let mut rate: u32 = DEFAULT_RATE;
            let mut token_ms: u32 = DEFAULT_TOKEN_MS;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--start" => match need_arg(args, &mut i, "--start") {
                        Ok(v) => start = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--seed" => match need_arg(args, &mut i, "--seed") {
                        Ok(v) => match v.parse::<u64>() {
                            Ok(n) => seed = n,
                            Err(_) => return fail(&format!("seed tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-depth" => match need_arg(args, &mut i, "--max-depth") {
                        Ok(v) => match parse_usize_arg(&v, "--max-depth") {
                            Ok(n) if n > 0 => max_depth = n,
                            _ => return fail(&format!("max-depth tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-steps" => match need_arg(args, &mut i, "--max-steps") {
                        Ok(v) => match parse_usize_arg(&v, "--max-steps") {
                            Ok(n) if n > 0 => max_steps = n,
                            _ => return fail(&format!("max-steps tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--out" => match need_arg(args, &mut i, "--out") {
                        Ok(v) => out = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--sample-rate" => match need_arg(args, &mut i, "--sample-rate") {
                        Ok(v) => match v.parse::<u32>() {
                            Ok(n) if n > 0 => rate = n,
                            _ => return fail(&format!("sample-rate tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--token-ms" => match need_arg(args, &mut i, "--token-ms") {
                        Ok(v) => match v.parse::<u32>() {
                            Ok(n) if n > 0 => token_ms = n,
                            _ => return fail(&format!("token-ms tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    other => {
                        if other.starts_with("--") {
                            return fail(&format!("opsi tidak dikenal untuk av synth: {}", other), 2);
                        }
                        if file.is_none() {
                            file = Some(other.to_string());
                        } else {
                            return fail("av synth butuh satu <berkas.cfg>", 2);
                        }
                    }
                }
                i += 1;
            }
            let file = match file {
                Some(f) => f,
                None => return fail("av synth butuh <berkas.cfg>", 2),
            };
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return fail(&format!("gagal membaca {}: {}", file, e), 1),
            };
            let grammar = match parse_cfg(&text) {
                Ok(g) => g,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let start_sym = match start_symbol(&grammar, start.as_deref()) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let d = match derive(&grammar, &start_sym, seed, max_depth, max_steps) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let (wav, sum) = match synthesize(&d, rate, token_ms) {
                Ok(v) => v,
                Err(e) => return fail(&e, 2),
            };
            if let Some(path) = &out {
                if let Err(e) = std::fs::write(path, &wav) {
                    return fail(&format!("gagal menulis {}: {}", path, e), 1);
                }
            }
            println!("AV_TEXT {}", d.text);
            println!(
                "AV_SYNTH tokens={} samples={} rate={} token_ms={} duration_ms={} wav_sha256={}",
                sum.tokens, sum.samples, sum.rate, sum.token_ms, sum.duration_ms, sum.wav_sha256
            );
            if let Some(path) = &out {
                println!("AV_WRITTEN path={} bytes={}", path, wav.len());
            }
            ExitCode::SUCCESS
        }
        "frame" => {
            let mut file: Option<String> = None;
            let mut start: Option<String> = None;
            let mut seed: u64 = 0;
            let mut max_depth: usize = 32;
            let mut max_steps: usize = 1000;
            let mut out: Option<String> = None;
            let mut width: u32 = 64;
            let mut height: u32 = 64;
            let mut cell: u32 = 8;
            let mut i = 1;
            while i < args.len() {
                match args[i].as_str() {
                    "--start" => match need_arg(args, &mut i, "--start") {
                        Ok(v) => start = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--seed" => match need_arg(args, &mut i, "--seed") {
                        Ok(v) => match v.parse::<u64>() {
                            Ok(n) => seed = n,
                            Err(_) => return fail(&format!("seed tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-depth" => match need_arg(args, &mut i, "--max-depth") {
                        Ok(v) => match parse_usize_arg(&v, "--max-depth") {
                            Ok(n) if n > 0 => max_depth = n,
                            _ => return fail(&format!("max-depth tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--max-steps" => match need_arg(args, &mut i, "--max-steps") {
                        Ok(v) => match parse_usize_arg(&v, "--max-steps") {
                            Ok(n) if n > 0 => max_steps = n,
                            _ => return fail(&format!("max-steps tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--out" => match need_arg(args, &mut i, "--out") {
                        Ok(v) => out = Some(v),
                        Err(e) => return fail(&e, 2),
                    },
                    "--width" => match need_arg(args, &mut i, "--width") {
                        Ok(v) => match v.parse::<u32>() {
                            Ok(n) if n > 0 => width = n,
                            _ => return fail(&format!("width tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--height" => match need_arg(args, &mut i, "--height") {
                        Ok(v) => match v.parse::<u32>() {
                            Ok(n) if n > 0 => height = n,
                            _ => return fail(&format!("height tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    "--cell" => match need_arg(args, &mut i, "--cell") {
                        Ok(v) => match v.parse::<u32>() {
                            Ok(n) if n > 0 => cell = n,
                            _ => return fail(&format!("cell tidak valid: {:?}", v), 2),
                        },
                        Err(e) => return fail(&e, 2),
                    },
                    other => {
                        if other.starts_with("--") {
                            return fail(&format!("opsi tidak dikenal untuk av frame: {}", other), 2);
                        }
                        if file.is_none() {
                            file = Some(other.to_string());
                        } else {
                            return fail("av frame butuh satu <berkas.cfg>", 2);
                        }
                    }
                }
                i += 1;
            }
            let file = match file {
                Some(f) => f,
                None => return fail("av frame butuh <berkas.cfg>", 2),
            };
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return fail(&format!("gagal membaca {}: {}", file, e), 1),
            };
            let grammar = match parse_cfg(&text) {
                Ok(g) => g,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let start_sym = match start_symbol(&grammar, start.as_deref()) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let d = match derive(&grammar, &start_sym, seed, max_depth, max_steps) {
                Ok(d) => d,
                Err(e) => {
                    eprintln!("CFG_INVALID: {}", e);
                    return ExitCode::from(2);
                }
            };
            let (pgm, sum) = match render_frame(&d, seed, width, height, cell) {
                Ok(v) => v,
                Err(e) => return fail(&e, 2),
            };
            if let Some(path) = &out {
                if let Err(e) = std::fs::write(path, &pgm) {
                    return fail(&format!("gagal menulis {}: {}", path, e), 1);
                }
            }
            println!(
                "AV_FRAME width={} height={} pixels={} cell={} seed={} noise_seed={} text_sha256={} pgm_sha256={}",
                sum.width, sum.height, sum.pixels, sum.cell, seed, sum.noise_seed, d.text_sha256, sum.pgm_sha256
            );
            if let Some(path) = &out {
                println!("AV_WRITTEN path={} bytes={}", path, pgm.len());
            }
            ExitCode::SUCCESS
        }
        other => fail(&format!("subperintah av tidak dikenal: {}", other), 2),
    }
}

fn cmd_serve(args: &[String]) -> ExitCode {
    let mut db: Option<String> = None;
    let mut bind = "127.0.0.1:8080".to_string();
    let mut max_requests: Option<u64> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--bind" => match need_arg(args, &mut i, "--bind") {
                Ok(v) => bind = v,
                Err(e) => return fail(&e, 2),
            },
            "--max-requests" => match need_arg(args, &mut i, "--max-requests") {
                Ok(v) => match v.parse::<u64>() {
                    Ok(n) if n > 0 => max_requests = Some(n),
                    _ => return fail(&format!("max-requests tidak valid: {:?}", v), 2),
                },
                Err(e) => return fail(&e, 2),
            },
            other => {
                if other.starts_with("--") {
                    return fail(&format!("opsi tidak dikenal untuk serve: {}", other), 2);
                }
                if db.is_none() {
                    db = Some(other.to_string());
                } else {
                    return fail("serve butuh satu <db.sqlite>", 2);
                }
            }
        }
        i += 1;
    }
    let db = match db {
        Some(d) => d,
        None => return fail("serve butuh <db.sqlite>", 2),
    };
    match serve::serve(&db, &bind, VERSION, max_requests) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&e, 1),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        println!("{}", usage());
        return ExitCode::from(2);
    }
    match args[0].as_str() {
        "version" | "--version" | "-V" => {
            println!("cstlr {}", VERSION);
            ExitCode::SUCCESS
        }
        "help" | "--help" | "-h" => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        "hash" => {
            let text = args[1..].join(" ");
            println!("{}", sha256_hex(text.as_bytes()));
            ExitCode::SUCCESS
        }
        "hash-file" => {
            if args.len() != 2 {
                return fail("hash-file butuh satu berkas", 2);
            }
            match sha256_file(std::path::Path::new(&args[1])) {
                Ok(h) => {
                    println!("{}", h);
                    ExitCode::SUCCESS
                }
                Err(e) => fail(&format!("gagal membaca {}: {}", args[1], e), 1),
            }
        }
        "trace-demo" => cmd_trace_demo(&args[1..]),
        "verify-trace" => cmd_verify_trace(&args[1..]),
        "kg" => cmd_kg(&args[1..]),
        "tlr" => cmd_tlr(&args[1..]),
        "datalog" => cmd_datalog(&args[1..]),
        "jsonl" => cmd_jsonl(&args[1..]),
        "cs" => cmd_cs(&args[1..]),
        "cfg" => cmd_cfg(&args[1..]),
        "av" => cmd_av(&args[1..]),
        "serve" => cmd_serve(&args[1..]),
        other => fail(&format!("perintah tidak dikenal: {} (pakai --help)", other), 2),
    }
}
