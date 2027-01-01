use cstlr_core::kg::Kg;
use cstlr_core::trace::json_escape;
use cstlr_tlr::{analyze, kg_facts_to_inputs, AnalyzeParams};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};

pub struct Request {
    pub method: String,
    pub path: String,
    pub query: Vec<(String, String)>,
}

pub fn parse_request_line(line: &str) -> Result<Request, String> {
    let parts: Vec<&str> = line.split_whitespace().collect();
    if parts.len() != 3 {
        return Err("request line butuh 3 bagian (METHOD TARGET VERSION)".to_string());
    }
    let method = parts[0].to_string();
    if !matches!(method.as_str(), "GET" | "HEAD" | "POST" | "PUT" | "DELETE") {
        return Err(format!("method tidak dikenal: {}", method));
    }
    let target = parts[1];
    if !target.starts_with('/') {
        return Err(format!("target tidak valid: {}", target));
    }
    let (path, raw_query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), Some(q)),
        None => (target.to_string(), None),
    };
    let mut query = Vec::new();
    if let Some(q) = raw_query {
        for pair in q.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            if k.is_empty() {
                return Err("nama parameter kosong".to_string());
            }
            query.push((k.to_string(), v.to_string()));
        }
    }
    Ok(Request { method, path, query })
}

fn fact_json(fact: &cstlr_core::Fact) -> String {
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

pub fn route(kg: &Kg, version: &str, req: &Request) -> (u16, String) {
    let allowed = matches!(req.path.as_str(), "/health" | "/kg/count" | "/kg/query" | "/tlr/analyze");
    if !allowed {
        return (404, "{\"error\":\"not found\"}".to_string());
    }
    if req.method != "GET" {
        return (405, "{\"error\":\"method not allowed\"}".to_string());
    }
    match req.path.as_str() {
        "/health" => (
            200,
            format!("{{\"status\":\"ok\",\"service\":\"cstlr\",\"version\":{}}}", json_escape(version)),
        ),
        "/kg/count" => match kg.count() {
            Ok(n) => (200, format!("{{\"facts\":{}}}", n)),
            Err(e) => (500, format!("{{\"error\":{}}}", json_escape(&e))),
        },
        "/kg/query" => {
            let mut subject: Option<&str> = None;
            let mut predicate: Option<&str> = None;
            for (k, v) in &req.query {
                match k.as_str() {
                    "subject" => subject = Some(v.as_str()),
                    "predicate" => predicate = Some(v.as_str()),
                    other => return (400, format!("{{\"error\":{}}}", json_escape(&format!("parameter tidak dikenal: {}", other)))),
                }
            }
            match kg.query(subject, predicate) {
                Ok(facts) => {
                    let items: Vec<String> = facts.iter().map(fact_json).collect();
                    (200, format!("{{\"count\":{},\"facts\":[{}]}}", facts.len(), items.join(",")))
                }
                Err(e) => (500, format!("{{\"error\":{}}}", json_escape(&e))),
            }
        }
        _ => {
            if let Some((k, _)) = req.query.first() {
                return (400, format!("{{\"error\":{}}}", json_escape(&format!("parameter tidak dikenal: {}", k))));
            }
            let mut facts = Vec::new();
            for predicate in cstlr_tlr::TLR_KG_INPUT_PREDICATES {
                match kg.query(None, Some(predicate)) {
                    Ok(mut rows) => facts.append(&mut rows),
                    Err(e) => return (500, format!("{{\"error\":{}}}", json_escape(&e))),
                }
            }
            let inputs = match kg_facts_to_inputs(&facts) {
                Ok(v) => v,
                Err(e) => return (500, format!("{{\"error\":{}}}", json_escape(&e))),
            };
            let params = AnalyzeParams::default();
            let mut items = Vec::new();
            for input in &inputs {
                match analyze(input, &params) {
                    Ok(r) => items.push(r.canonical_json()),
                    Err(e) => return (500, format!("{{\"error\":{}}}", json_escape(&e))),
                }
            }
            (200, format!("{{\"count\":{},\"results\":[{}]}}", items.len(), items.join(",")))
        }
    }
}

pub fn handle_connection(kg: &Kg, version: &str, stream: &mut TcpStream) -> Result<String, String> {
    let mut buf = [0u8; 8192];
    let mut data = Vec::new();
    loop {
        let n = match stream.read(&mut buf) {
            Ok(n) => n,
            Err(e) => return Err(format!("baca gagal: {}", e)),
        };
        if n == 0 {
            break;
        }
        data.extend_from_slice(&buf[..n]);
        if data.windows(4).any(|w| w == b"\r\n\r\n") || data.len() >= 8192 {
            break;
        }
    }
    let text = String::from_utf8_lossy(&data);
    let line = text.lines().next().unwrap_or("");
    let (status, body, req_method) = match parse_request_line(line) {
        Ok(req) => {
            let (s, b) = route(kg, version, &req);
            (s, b, req.method)
        }
        Err(e) => (400, format!("{{\"error\":{}}}", json_escape(&e)), String::new()),
    };
    let reason = match status {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        _ => "Internal Server Error",
    };
    let body_bytes = body.as_bytes();
    let head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        status,
        reason,
        body_bytes.len()
    );
    stream.write_all(head.as_bytes()).map_err(|e| format!("tulis gagal: {}", e))?;
    if req_method != "HEAD" {
        stream.write_all(body_bytes).map_err(|e| format!("tulis gagal: {}", e))?;
    }
    stream.flush().map_err(|e| format!("flush gagal: {}", e))?;
    Ok(format!("{} {}", status, line))
}

pub fn serve(db: &str, bind: &str, version: &str, max_requests: Option<u64>) -> Result<(), String> {
    let kg = Kg::open(db)?;
    let listener = TcpListener::bind(bind).map_err(|e| format!("bind {} gagal: {}", bind, e))?;
    let addr = listener.local_addr().map_err(|e| format!("local_addr gagal: {}", e))?;
    println!("SERVE_LISTEN addr={} db={}", addr, db);
    let _ = std::io::stdout().flush();
    let mut handled: u64 = 0;
    for stream in listener.incoming() {
        let mut stream = match stream {
            Ok(s) => s,
            Err(e) => return Err(format!("accept gagal: {}", e)),
        };
        match handle_connection(&kg, version, &mut stream) {
            Ok(line) => println!("SERVE_REQ {}", line),
            Err(e) => println!("SERVE_REQ_ERR {}", e),
        }
        let _ = std::io::stdout().flush();
        handled += 1;
        if let Some(limit) = max_requests {
            if handled >= limit {
                break;
            }
        }
    }
    println!("SERVE_DONE requests={}", handled);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_request_line_basic() {
        let r = parse_request_line("GET /health HTTP/1.1").expect("parse");
        assert_eq!(r.method, "GET");
        assert_eq!(r.path, "/health");
        assert!(r.query.is_empty());
        let r2 = parse_request_line("GET /kg/query?predicate=tlr_text&subject=beras HTTP/1.1").expect("parse");
        assert_eq!(r2.path, "/kg/query");
        assert_eq!(r2.query, vec![("predicate".to_string(), "tlr_text".to_string()), ("subject".to_string(), "beras".to_string())]);
    }

    #[test]
    fn parse_request_line_errors() {
        assert!(parse_request_line("").is_err());
        assert!(parse_request_line("GET /health").is_err());
        assert!(parse_request_line("FETCH /health HTTP/1.1").is_err());
        assert!(parse_request_line("GET health HTTP/1.1").is_err());
        assert!(parse_request_line("GET /health?a=1&=x HTTP/1.1").is_err());
    }

    #[test]
    fn route_unknown_and_method() {
        let dir = std::env::temp_dir().join(format!("cstlr-serve-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let db = dir.join("t.sqlite");
        let db_s = db.to_string_lossy().to_string();
        let _ = std::fs::remove_file(&db);
        let kg = Kg::open(&db_s).expect("open");
        let req = parse_request_line("GET /nope HTTP/1.1").expect("parse");
        assert_eq!(route(&kg, "0.4.0", &req).0, 404);
        let req = parse_request_line("POST /health HTTP/1.1").expect("parse");
        assert_eq!(route(&kg, "0.4.0", &req).0, 405);
        let req = parse_request_line("GET /health HTTP/1.1").expect("parse");
        let (st, body) = route(&kg, "0.4.0", &req);
        assert_eq!(st, 200);
        assert_eq!(body, "{\"status\":\"ok\",\"service\":\"cstlr\",\"version\":\"0.4.0\"}");
        let req = parse_request_line("GET /kg/count HTTP/1.1").expect("parse");
        let (st, body) = route(&kg, "0.4.0", &req);
        assert_eq!(st, 200);
        assert_eq!(body, "{\"facts\":0}");
        let req = parse_request_line("GET /kg/query?bad=1 HTTP/1.1").expect("parse");
        assert_eq!(route(&kg, "0.4.0", &req).0, 400);
        let req = parse_request_line("GET /tlr/analyze HTTP/1.1").expect("parse");
        let (st, body) = route(&kg, "0.4.0", &req);
        assert_eq!(st, 200);
        assert_eq!(body, "{\"count\":0,\"results\":[]}");
        let req = parse_request_line("GET /tlr/analyze?x=1 HTTP/1.1").expect("parse");
        assert_eq!(route(&kg, "0.4.0", &req).0, 400);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
