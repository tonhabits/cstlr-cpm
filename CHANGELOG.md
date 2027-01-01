# Changelog

Semua perubahan penting proyek ini dicatat di berkas ini.
Format mengikuti Keep a Changelog; versi mengikuti Semantic Versioning.

## [Unreleased] — Sprint 3: HTTP lokal (`cstlr serve`)

### Added

- Server HTTP/1.1 lokal std-only (`crates/cstlr/src/serve.rs` + CLI `cstlr serve <db.sqlite> [--bind <addr:port>] [--max-requests <n>]`, default `127.0.0.1:8080`): endpoint `GET /health` (`{"status":"ok","service":"cstlr","version":"0.3.0"}`), `GET /kg/count` (`{"facts":N}`), `GET /kg/query[?subject=<s>&predicate=<p>]` (`{"count":N,"facts":[...]}`); path tak dikenal → 404, method non-GET pada path dikenal → 405, parameter asing → 400, request line rusak → 400; mencetak `SERVE_LISTEN addr=<ip:port> db=<path>`, `SERVE_REQ <status> <request line>`, `SERVE_DONE requests=N`. Tanpa crate eksternal (tanpa axum/hyper), tanpa jam/RNG. 3 unit test `cstlr` baru (total 66) + 15 cek acceptance baru (total 190 cek); docs ARCHITECTURE §5/§7/§15, README.

## [0.3.0] - 2027-01-01 — Sprint 2: CSP solver deterministik (cstlr-cs) + CPM CFG engine (cstlr-cpm) + provenance KG + sintesis AV + KG→TLR

### Added

- Crate baru `cstlr-cs` (std-only): solver CSP domain-hingga deterministik — parser format `.csp` (`var`, `constraint eq|neq|lt|le|gt|ge`, `forbid`, `lin ... <=|>=|==`, `objective max|min`), propagasi arc-consistency untuk constraint biner + batas interval untuk constraint linier, backtracking dengan branch-and-bound untuk objective linier, dan **minimal unsat core** (deletion filter) saat tidak layak; tanpa jam/RNG/jaringan, urutan variabel deklarasi + nilai menaik.
- CLI `cstlr cs solve <berkas.csp>`: mencetak penugasan `nama = nilai` terurut + `CS_OPTIMAL objective=N nodes=X backtracks=Y` (dengan objective), `CS_SAT nodes=X backtracks=Y` (tanpa objective), atau `CS_UNSAT core=c1,c2 nodes=X backtracks=Y`; galat `CS_INVALID: ...` (exit 2) untuk format invalid, exit 1 untuk berkas hilang.
- Fixture `fixtures/csp_campaign.csp` (5 variabel, 5 constraint, objective max → `objective=20`, topik=3 format=1 kanal=3 jadwal=5 anggaran=1) dan `fixtures/csp_unsat.csp` (core minimal `c1,c2`); 5 unit test `cstlr-cs` (total 48) + 16 cek acceptance baru (total 108 cek) + determinisme `cs solve` di `scripts/verify.sh`.
- Crate baru `cstlr-cpm` (std-only): grammar CFG deterministik (`NAMA -> alt1 | alt2`, terminal dijoin spasi, komentar `#`), validasi nonterminal ganda/tak terdefinisi/alternatif kosong, derivasi kiri dengan PRNG SplitMix64 ber-seed (pilihan alternatif = `next() % jumlah_alternatif`), batas kedalaman (default 32) dan langkah (default 1000), pohon turunan sebagai bukti (`--tree`), dan `text_sha256` dari teks hasil.
- CLI `cstlr cfg derive <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]`: mencetak `CFG_TEXT <teks>` + `CFG_DERIVED steps=N leaves=M seed=S start=SYM text_sha256=<hash>`; galat `CFG_INVALID: ...` (exit 2), berkas hilang exit 1.
- Fixture `fixtures/grammar_campaign.cfg` (headline + caption + CTA; seed 1 → `digital terbaru`, seed 7 start CAPTION → `kesehatan naik baca selengkapnya`); 6 unit test `cstlr-cpm` (total 54) + 14 cek acceptance baru (total 122 cek) + determinisme `cfg derive` di `scripts/verify.sh`.
- Integrasi KG→CFG provenance (`cstlr-cpm::provenance_facts` + CLI `cfg derive-kg <db.sqlite> <berkas.cfg> --source <s> --time <t> [opsi derive]`): mencatat setiap turunan ke KG dengan subjek `text_sha256` dan predikat `cpm_text`, `cpm_start`, `cpm_seed`, `cpm_steps`, `cpm_leaves`, serta `cpm_node` per nonterminal (`{idx}:{SYMBOL}:alt{n}:d{depth}`, DFS kiri-ke-kanan) → mencetak keluaran `cfg derive` + `CFG_KG facts=N added=X existed=Y` (transaksional, idempoten); galat `source kosong`/`time kosong` exit 2, `CFG_INVALID` exit 2, KG gagal exit 1. Fixture `grammar_campaign.cfg`: CAPTION seed 7 → 10 fakta (5 + 5 node), HEADLINE seed 1 → 8 fakta; 3 unit test `cstlr-cpm` baru (total 57) + 19 cek acceptance baru (total 141 cek) + determinisme `cfg derive-kg` + ekspor JSONL di `scripts/verify.sh`.
- Sintesis AV prosedural (`cstlr-cpm::av` + CLI `av synth <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.wav>] [--sample-rate <n>] [--token-ms <n>]`): osilator kotak + amplop ADSR integer (tanpa floating point), pemetaan token → frekuensi pentatonik via `sha256_hex(token) % 8`, PCM 16-bit mono default 8000 Hz / 200 ms per token, encoder WAV RIFF 44 byte; ringkasan `AV_SYNTH tokens=N samples=S rate=R token_ms=M duration_ms=D wav_sha256=<hash>` + `AV_WRITTEN path=<f> bytes=B` bila `--out`; CAPTION seed 7 → 4 token, 6400 sampel, 800 ms, WAV 12844 byte sha256 `63bf7408…b24c`; 3 unit test `cstlr-cpm` baru (total 60) + 18 cek acceptance baru (total 159 cek) + determinisme `av synth` (WAV + ringkasan) di `scripts/verify.sh`.
- Integrasi KG→TLR (`cstlr-tlr::kg_io` + CLI `tlr kg-load <berkas.tsv> <db.sqlite> --source <s> --time <t>` dan `tlr analyze-kg <db.sqlite> [opsi ambang]`): input TLR disimpan sebagai fakta KG `tlr_sample` (`{window};{source};{count};{total}`) dan `tlr_text` (token dijoin spasi) ber-provenance, lalu dianalisis ulang dari KG dengan pipeline `analyze` yang sama → JSON kanonik byte-identik dengan `tlr analyze` TSV (fixture `tlr_sample.tsv`: 45 fakta, 3 baris JSON identik); `TLR_KG_LOAD facts=N added=X existed=Y` idempoten; KG kosong/objek rusak → `TLR_KG_INVALID` exit 2. 3 unit test `cstlr-tlr` baru (total 63) + 16 cek acceptance baru (total 175 cek) + determinisme `tlr kg-load`/`analyze-kg` di `scripts/verify.sh`.

### Fixed

- OPE-14: flake SIGPIPE di `tests/accept.sh` — `check_contains` dan dua assertion `printf '%s' "$X" | grep -qF` diganti here-string `grep -qF -- "$needle" <<<"$haystack"` sehingga `grep -q` keluar cepat tidak lagi memicu `printf` SIGPIPE 141 di bawah `set -euo pipefail` (terukur 6/60 run gagal → 0/30 pada uji HOME-4; 159 → 175 cek acceptance).

## [0.2.0] - 2027-01-01 — Sprint 1: Datalog semi-naive + negasi terstratifikasi, aturan TLR → KG, jembatan JSONL

### Added

- Crate baru `cstlr-datalog` (std-only): parser Datalog (`pred(a, b).`, aturan `head :- body`, `not` negasi, komentar `%`/`#`, wildcard `_`), validasi arity + keamanan variabel (head dan negasi harus terikat literal positif), stratifikasi graf dependensi (menolak siklus negasi), dan evaluator semi-naive deterministik dengan keluaran terurut.
- CLI `cstlr datalog <program.dl> [--derived]`: mencetak fakta `pred(a, b).` terurut + ringkasan `DATALOG_OK facts=N derived=M strata=K`; galat `DATALOG_INVALID:` (exit 2) untuk program tidak valid/tidak terstratifikasi, exit 1 untuk berkas hilang.
- Fixture `fixtures/datalog_sample.dl` (jangkauan graf + `root` + `unreachable`; 26 fakta, 19 turunan, 2 strata) dan `fixtures/datalog_unstratified.dl`; 12 unit test `cstlr-datalog` + 15 cek acceptance baru (total 57 cek) + determinisme `datalog` di `scripts/verify.sh`.
- Aturan TLR → KG (`cstlr-tlr::to_kg`): setiap `TrendResult` menjadi 6 fakta deterministik (`trend_accepted`, `trend_validated`, `trend_burst`, `trend_max_z`, `trend_sources`, `trend_evidence`) dengan `source`/`time` tervalidasi; CLI `cstlr tlr to-kg <berkas.tsv> <db.sqlite> --source <s> --time <t> [opsi ambang]` → `TLR_KG facts=18 added=18 existed=0` (idempoten, transaksional); 3 unit test baru (total 38) + 15 cek acceptance baru (total 72 cek).
- Jembatan JSONL (`cstlr-core::jsonl` + CLI `jsonl export|import`): ekspor kanonik 6 field (`subject`, `predicate`, `object`, `source`, `time`, `evidence_hash`) terurut; impor memverifikasi `evidence_hash` dan menolak field asing/baris rusak (`JSONL_INVALID: baris N: ...`, exit 2); format `rb1` (`instruction`/`numbers` → `rb1_fact`) dan `rb3` (`fact`/`rule` → `rb3_fact`/`rb3_rule`) untuk jembatan read-only red-bean-1/red-bean-3; 5 unit test baru (total 43) + 20 cek acceptance baru (total 92 cek); fixture `fixtures/rb1_facts.jsonl` dan `fixtures/rb3_knowledge.jsonl`.

## [0.1.0] - 2026-12-31

### Added

- Workspace Rust std-only (`Cargo.toml`) berisi tiga crate: `cstlr-core`, `cstlr-tlr`, `cstlr` (CLI), tanpa dependensi crate eksternal.
- `cstlr-core`: implementasi SHA-256 murni Rust (vektor uji NIST), proof trace JSONL kanonik dengan hash chain SHA-256 per langkah (`hash = sha256_hex(seq\nkind\npayload\nprev_hash\n)`, genesis 64 nol), verifikasi rantai `verify_jsonl` dengan deteksi tamper/terpotong/rusak, dan knowledge graph SQLite via FFI `libsqlite3` (tabel `facts` dengan `UNIQUE(subject, predicate, object, source, time)` dan `evidence_hash` kanonik).
- `cstlr-tlr`: Kleinberg 2-state burst (Viterbi deterministik, parameter lambda0/lambda1/gamma/sigma), z-score lintas sumber (rate = count/total, sigma populasi, sumber independen unik, validasi `z >= z_min` pada minimal `k` sumber), Shannon entropy + TTR anti-slop (alasan penolakan deterministik), dan pipeline `analyze` yang menghasilkan `TrendResult` JSON kanonik dengan `evidence_hash`.
- CLI `cstlr`: `version`, `hash`, `hash-file`, `trace-demo [--out]`, `verify-trace <file> [--head]`, `kg init|add|import|query|count`, `tlr analyze <file.tsv>` dengan opsi ambang.
- Fixture deterministik `fixtures/facts_sample.txt` dan `fixtures/tlr_sample.tsv` (tiga keyword: `beras` diterima dengan burst jendela 5..8, `sloppy` ditolak anti-slop, `sepi` tidak tervalidasi).
- Acceptance test CLI `tests/accept.sh` (42 cek: SHA-256, trace determinisme/tamper/head anchoring, KG SQLite idempoten, TLR burst/z-score/anti-slop/determinisme) dan `scripts/verify.sh` (build, unit test workspace, acceptance, determinisme lintas-run, LTC gate CLI).
- LTC gate `scripts/ltc_gate.py` (profil `red-bean`, `freepi` dilarang, memindai `.rs` dan `.tsv`), folder `ltc/` vendored (VERSION 0.2.1), dan workflow CI `verify.yml` + `ltc-acceptance.yml`.
- Dokumentasi: `README.md`, `docs/ARCHITECTURE.md`, `docs/LTC_REDBEAN.md`, `docs/RELEASE_NOTES_v0.1.0.md`, lisensi Apache-2.0.
