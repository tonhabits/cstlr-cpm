use crate::sha256::sha256_hex;
use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_uchar, c_void};
use std::ptr;

#[repr(C)]
struct Sqlite3 {
    _private: [u8; 0],
}

#[repr(C)]
struct Sqlite3Stmt {
    _private: [u8; 0],
}

type SqliteDestructor = Option<unsafe extern "C" fn(*mut c_void)>;
type SqliteCallback = Option<unsafe extern "C" fn(*mut c_void, c_int, *mut *mut c_char, *mut *mut c_char) -> c_int>;

#[link(name = "sqlite3")]
extern "C" {
    fn sqlite3_open(filename: *const c_char, db: *mut *mut Sqlite3) -> c_int;
    fn sqlite3_close(db: *mut Sqlite3) -> c_int;
    fn sqlite3_errmsg(db: *mut Sqlite3) -> *const c_char;
    fn sqlite3_exec(
        db: *mut Sqlite3,
        sql: *const c_char,
        callback: SqliteCallback,
        arg: *mut c_void,
        errmsg: *mut *mut c_char,
    ) -> c_int;
    fn sqlite3_free(ptr: *mut c_void);
    fn sqlite3_prepare_v2(
        db: *mut Sqlite3,
        sql: *const c_char,
        nbyte: c_int,
        stmt: *mut *mut Sqlite3Stmt,
        tail: *mut *const c_char,
    ) -> c_int;
    fn sqlite3_bind_text(
        stmt: *mut Sqlite3Stmt,
        idx: c_int,
        text: *const c_char,
        n: c_int,
        destructor: SqliteDestructor,
    ) -> c_int;
    fn sqlite3_bind_null(stmt: *mut Sqlite3Stmt, idx: c_int) -> c_int;
    fn sqlite3_step(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_finalize(stmt: *mut Sqlite3Stmt) -> c_int;
    fn sqlite3_column_text(stmt: *mut Sqlite3Stmt, col: c_int) -> *const c_uchar;
    fn sqlite3_column_int64(stmt: *mut Sqlite3Stmt, col: c_int) -> i64;
    fn sqlite3_changes(db: *mut Sqlite3) -> c_int;
}

const SQLITE_OK: c_int = 0;
const SQLITE_ROW: c_int = 100;
const SQLITE_DONE: c_int = 101;

fn sqlite_transient() -> SqliteDestructor {
    unsafe { std::mem::transmute::<isize, SqliteDestructor>(-1) }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fact {
    pub subject: String,
    pub predicate: String,
    pub object: String,
    pub source: String,
    pub time: String,
    pub evidence_hash: String,
}

impl Fact {
    pub fn new(subject: &str, predicate: &str, object: &str, source: &str, time: &str) -> Self {
        let evidence_hash = fact_evidence_hash(subject, predicate, object, source, time);
        Fact {
            subject: subject.to_string(),
            predicate: predicate.to_string(),
            object: object.to_string(),
            source: source.to_string(),
            time: time.to_string(),
            evidence_hash,
        }
    }

    pub fn canonical_line(&self) -> String {
        format!(
            "{} | {} | {} | {} | {} | {}",
            self.subject, self.predicate, self.object, self.source, self.time, self.evidence_hash
        )
    }
}

pub fn fact_evidence_hash(subject: &str, predicate: &str, object: &str, source: &str, time: &str) -> String {
    let material = format!("{}\x1f{}\x1f{}\x1f{}\x1f{}", subject, predicate, object, source, time);
    sha256_hex(material.as_bytes())
}

pub fn validate_fact_fields(subject: &str, predicate: &str, object: &str, source: &str, time: &str) -> Result<(), String> {
    for (name, value) in [
        ("subject", subject),
        ("predicate", predicate),
        ("object", object),
        ("source", source),
        ("time", time),
    ] {
        if value.trim().is_empty() {
            return Err(format!("field {} kosong", name));
        }
        if value.contains('\n') || value.contains('\r') || value.contains('\x1f') || value.contains('|') {
            return Err(format!("field {} mengandung karakter terlarang", name));
        }
    }
    Ok(())
}

pub fn parse_fact_line(line: &str) -> Result<Fact, String> {
    let parts: Vec<&str> = line.split('|').map(|p| p.trim()).collect();
    if parts.len() != 5 {
        return Err(format!("butuh 5 field dipisah '|' (dapat {})", parts.len()));
    }
    validate_fact_fields(parts[0], parts[1], parts[2], parts[3], parts[4])?;
    Ok(Fact::new(parts[0], parts[1], parts[2], parts[3], parts[4]))
}

pub struct Kg {
    db: *mut Sqlite3,
}

pub fn verify_fact_hashes(facts: &[Fact]) -> Vec<(Fact, String)> {
    let mut bad = Vec::new();
    for fact in facts {
        let expected = fact_evidence_hash(&fact.subject, &fact.predicate, &fact.object, &fact.source, &fact.time);
        if expected != fact.evidence_hash {
            bad.push((fact.clone(), expected));
        }
    }
    bad
}

impl Kg {
    pub fn open(path: &str) -> Result<Self, String> {
        let c_path = CString::new(path).map_err(|_| "path mengandung NUL".to_string())?;
        let mut db: *mut Sqlite3 = ptr::null_mut();
        let rc = unsafe { sqlite3_open(c_path.as_ptr(), &mut db) };
        if rc != SQLITE_OK || db.is_null() {
            let msg = if db.is_null() {
                format!("sqlite3_open gagal rc={}", rc)
            } else {
                let m = unsafe { CStr::from_ptr(sqlite3_errmsg(db)) }.to_string_lossy().to_string();
                unsafe { sqlite3_close(db) };
                m
            };
            return Err(format!("buka KG gagal: {}", msg));
        }
        let kg = Kg { db };
        kg.init_schema()?;
        Ok(kg)
    }

    fn errmsg(&self) -> String {
        unsafe { CStr::from_ptr(sqlite3_errmsg(self.db)) }.to_string_lossy().to_string()
    }

    fn exec(&self, sql: &str) -> Result<(), String> {
        let c_sql = CString::new(sql).map_err(|_| "sql mengandung NUL".to_string())?;
        let mut err: *mut c_char = ptr::null_mut();
        let rc = unsafe { sqlite3_exec(self.db, c_sql.as_ptr(), None, ptr::null_mut(), &mut err) };
        if rc != SQLITE_OK {
            let msg = if err.is_null() {
                self.errmsg()
            } else {
                let m = unsafe { CStr::from_ptr(err) }.to_string_lossy().to_string();
                unsafe { sqlite3_free(err as *mut c_void) };
                m
            };
            return Err(format!("sqlite exec gagal rc={}: {}", rc, msg));
        }
        Ok(())
    }

    fn init_schema(&self) -> Result<(), String> {
        self.exec(
            "CREATE TABLE IF NOT EXISTS facts (\
             id INTEGER PRIMARY KEY AUTOINCREMENT,\
             subject TEXT NOT NULL,\
             predicate TEXT NOT NULL,\
             object TEXT NOT NULL,\
             source TEXT NOT NULL,\
             time TEXT NOT NULL,\
             evidence_hash TEXT NOT NULL,\
             UNIQUE(subject, predicate, object, source, time)\
             );",
        )?;
        self.exec("CREATE INDEX IF NOT EXISTS idx_facts_subject ON facts(subject);")?;
        self.exec("CREATE INDEX IF NOT EXISTS idx_facts_predicate ON facts(predicate);")?;
        self.exec("CREATE INDEX IF NOT EXISTS idx_facts_source ON facts(source);")?;
        Ok(())
    }

    fn prepare(&self, sql: &str) -> Result<*mut Sqlite3Stmt, String> {
        let c_sql = CString::new(sql).map_err(|_| "sql mengandung NUL".to_string())?;
        let mut stmt: *mut Sqlite3Stmt = ptr::null_mut();
        let rc = unsafe { sqlite3_prepare_v2(self.db, c_sql.as_ptr(), -1, &mut stmt, ptr::null_mut()) };
        if rc != SQLITE_OK {
            return Err(format!("sqlite prepare gagal rc={}: {}", rc, self.errmsg()));
        }
        Ok(stmt)
    }

    fn bind_text(&self, stmt: *mut Sqlite3Stmt, idx: c_int, value: &str) -> Result<(), String> {
        let c = CString::new(value).map_err(|_| "nilai mengandung NUL".to_string())?;
        let rc = unsafe { sqlite3_bind_text(stmt, idx, c.as_ptr(), c.as_bytes().len() as c_int, sqlite_transient()) };
        if rc != SQLITE_OK {
            return Err(format!("sqlite bind gagal rc={}: {}", rc, self.errmsg()));
        }
        Ok(())
    }

    pub fn add_fact(&self, fact: &Fact) -> Result<bool, String> {
        validate_fact_fields(&fact.subject, &fact.predicate, &fact.object, &fact.source, &fact.time)?;
        let stmt = self.prepare(
            "INSERT OR IGNORE INTO facts(subject, predicate, object, source, time, evidence_hash) VALUES(?1, ?2, ?3, ?4, ?5, ?6);",
        )?;
        let result = (|| -> Result<bool, String> {
            self.bind_text(stmt, 1, &fact.subject)?;
            self.bind_text(stmt, 2, &fact.predicate)?;
            self.bind_text(stmt, 3, &fact.object)?;
            self.bind_text(stmt, 4, &fact.source)?;
            self.bind_text(stmt, 5, &fact.time)?;
            self.bind_text(stmt, 6, &fact.evidence_hash)?;
            let rc = unsafe { sqlite3_step(stmt) };
            if rc != SQLITE_DONE {
                return Err(format!("sqlite step gagal rc={}: {}", rc, self.errmsg()));
            }
            let changed = unsafe { sqlite3_changes(self.db) };
            Ok(changed > 0)
        })();
        unsafe { sqlite3_finalize(stmt) };
        result
    }

    pub fn import_facts(&self, facts: &[Fact]) -> Result<(usize, usize), String> {
        self.exec("BEGIN IMMEDIATE;")?;
        let mut added = 0usize;
        let mut existed = 0usize;
        for fact in facts {
            match self.add_fact(fact) {
                Ok(true) => added += 1,
                Ok(false) => existed += 1,
                Err(e) => {
                    let _ = self.exec("ROLLBACK;");
                    return Err(e);
                }
            }
        }
        self.exec("COMMIT;")?;
        Ok((added, existed))
    }

    pub fn query(&self, subject: Option<&str>, predicate: Option<&str>) -> Result<Vec<Fact>, String> {
        let stmt = self.prepare(
            "SELECT subject, predicate, object, source, time, evidence_hash FROM facts \
             WHERE (?1 IS NULL OR subject = ?1) AND (?2 IS NULL OR predicate = ?2) ORDER BY id;",
        )?;
        let result = (|| -> Result<Vec<Fact>, String> {
            match subject {
                Some(s) => self.bind_text(stmt, 1, s)?,
                None => {
                    let rc = unsafe { sqlite3_bind_null(stmt, 1) };
                    if rc != SQLITE_OK {
                        return Err(format!("sqlite bind null gagal rc={}: {}", rc, self.errmsg()));
                    }
                }
            }
            match predicate {
                Some(p) => self.bind_text(stmt, 2, p)?,
                None => {
                    let rc = unsafe { sqlite3_bind_null(stmt, 2) };
                    if rc != SQLITE_OK {
                        return Err(format!("sqlite bind null gagal rc={}: {}", rc, self.errmsg()));
                    }
                }
            }
            let mut rows = Vec::new();
            loop {
                let rc = unsafe { sqlite3_step(stmt) };
                if rc == SQLITE_ROW {
                    let col = |i: c_int| -> String {
                        let ptr = unsafe { sqlite3_column_text(stmt, i) };
                        if ptr.is_null() {
                            String::new()
                        } else {
                            unsafe { CStr::from_ptr(ptr as *const c_char) }.to_string_lossy().to_string()
                        }
                    };
                    rows.push(Fact {
                        subject: col(0),
                        predicate: col(1),
                        object: col(2),
                        source: col(3),
                        time: col(4),
                        evidence_hash: col(5),
                    });
                } else if rc == SQLITE_DONE {
                    break;
                } else {
                    return Err(format!("sqlite step gagal rc={}: {}", rc, self.errmsg()));
                }
            }
            Ok(rows)
        })();
        unsafe { sqlite3_finalize(stmt) };
        result
    }

    pub fn digest(&self) -> Result<(String, usize), String> {
        let mut facts = self.query(None, None)?;
        let mut lines: Vec<String> = facts.drain(..).map(|f| f.canonical_line()).collect();
        lines.sort();
        let mut material = String::new();
        for line in &lines {
            material.push_str(line);
            material.push('\n');
        }
        Ok((sha256_hex(material.as_bytes()), lines.len()))
    }

    pub fn count(&self) -> Result<i64, String> {
        let stmt = self.prepare("SELECT COUNT(*) FROM facts;")?;
        let result = (|| -> Result<i64, String> {
            let rc = unsafe { sqlite3_step(stmt) };
            if rc != SQLITE_ROW {
                return Err(format!("sqlite step gagal rc={}: {}", rc, self.errmsg()));
            }
            Ok(unsafe { sqlite3_column_int64(stmt, 0) })
        })();
        unsafe { sqlite3_finalize(stmt) };
        result
    }
}

impl Drop for Kg {
    fn drop(&mut self) {
        if !self.db.is_null() {
            unsafe { sqlite3_close(self.db) };
            self.db = ptr::null_mut();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_db(name: &str) -> String {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir()
            .join(format!("cstlr_kg_{}_{}_{}_{}.db", name, std::process::id(), nanos, n))
            .to_string_lossy()
            .to_string()
    }

    #[test]
    fn add_query_duplicate() {
        let path = temp_db("basic");
        let kg = Kg::open(&path).unwrap();
        let f = Fact::new("hujan", "menyebabkan", "permukaan basah", "bmkg", "2026-12-31");
        assert!(kg.add_fact(&f).unwrap());
        assert!(!kg.add_fact(&f).unwrap());
        assert_eq!(kg.count().unwrap(), 1);
        let rows = kg.query(Some("hujan"), None).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0], f);
        assert_eq!(rows[0].evidence_hash, fact_evidence_hash("hujan", "menyebabkan", "permukaan basah", "bmkg", "2026-12-31"));
        assert!(kg.query(None, Some("tidak-ada")).unwrap().is_empty());
        drop(kg);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn persistence_and_import() {
        let path = temp_db("persist");
        let facts = vec![
            Fact::new("a", "p", "x", "s1", "2026-01-01"),
            Fact::new("b", "p", "y", "s2", "2026-01-02"),
        ];
        {
            let kg = Kg::open(&path).unwrap();
            let (added, existed) = kg.import_facts(&facts).unwrap();
            assert_eq!((added, existed), (2, 0));
            let (added, existed) = kg.import_facts(&facts).unwrap();
            assert_eq!((added, existed), (0, 2));
        }
        let kg = Kg::open(&path).unwrap();
        assert_eq!(kg.count().unwrap(), 2);
        assert_eq!(kg.query(None, Some("p")).unwrap().len(), 2);
        assert_eq!(kg.query(Some("b"), None).unwrap().len(), 1);
        drop(kg);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn verify_fact_hashes_detects_tamper() {
        let mut good = Fact::new("a", "p", "x", "s", "t");
        let mut tampered_obj = good.clone();
        tampered_obj.object = "y".to_string();
        let mut tampered_hash = good.clone();
        tampered_hash.evidence_hash = "0".repeat(64);
        assert!(verify_fact_hashes(&[good.clone()]).is_empty());
        let bad = verify_fact_hashes(&[good.clone(), tampered_obj, tampered_hash]);
        assert_eq!(bad.len(), 2);
        assert_eq!(bad[0].0.object, "y");
        assert_eq!(bad[0].1, fact_evidence_hash("a", "p", "y", "s", "t"));
        good.evidence_hash = fact_evidence_hash("a", "p", "x", "s", "t");
        assert!(verify_fact_hashes(&[good]).is_empty());
    }

    #[test]
    fn digest_is_order_independent_and_tamper_sensitive() {
        let p1 = temp_db("digest1");
        let p2 = temp_db("digest2");
        let f1 = Fact::new("a", "p", "x", "s1", "2026-01-01");
        let f2 = Fact::new("b", "p", "y", "s2", "2026-01-02");
        let f3 = Fact::new("c", "q", "z", "s3", "2026-01-03");
        {
            let kg = Kg::open(&p1).unwrap();
            kg.add_fact(&f1).unwrap();
            kg.add_fact(&f2).unwrap();
            kg.add_fact(&f3).unwrap();
        }
        {
            let kg = Kg::open(&p2).unwrap();
            kg.add_fact(&f3).unwrap();
            kg.add_fact(&f1).unwrap();
            kg.add_fact(&f2).unwrap();
        }
        let kg1 = Kg::open(&p1).unwrap();
        let kg2 = Kg::open(&p2).unwrap();
        let (d1, n1) = kg1.digest().unwrap();
        let (d2, n2) = kg2.digest().unwrap();
        assert_eq!((n1, n2), (3, 3));
        assert_eq!(d1, d2);
        assert_eq!(d1.len(), 64);
        drop(kg2);
        drop(kg1);
        {
            let kg = Kg::open(&p2).unwrap();
            kg.exec("UPDATE facts SET evidence_hash = '0' WHERE subject = 'a';").unwrap();
            let (d3, _) = kg.digest().unwrap();
            assert_ne!(d3, d1);
        }
        let empty = temp_db("digest_empty");
        let kg = Kg::open(&empty).unwrap();
        let (de, ne) = kg.digest().unwrap();
        assert_eq!(ne, 0);
        assert_eq!(de, sha256_hex(b""));
        drop(kg);
        for p in [&p1, &p2, &empty] {
            let _ = std::fs::remove_file(p);
        }
    }

    #[test]
    fn parse_line_validation() {
        let f = parse_fact_line("hujan | menyebabkan | permukaan basah | bmkg | 2026-12-31").unwrap();
        assert_eq!(f.subject, "hujan");
        assert!(parse_fact_line("a | b | c").is_err());
        assert!(parse_fact_line(" | b | c | d | e").is_err());
        assert!(parse_fact_line("a | b | c | d | e | f").is_err());
    }
}
