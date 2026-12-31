# Release Notes — CSTLR-CPM v0.1.0 (Sprint 0)

Tanggal: 2026-12-31
Status: rilis fondasi (source-only; biner Linux/Windows direncanakan Sprint 1)

## Ringkasan

Sprint 0 menghadirkan fondasi mesin deterministik nol-LLM untuk klaster red-bean di repo publik `tonhabits/cstlr-cpm`: workspace Rust std-only tanpa crate eksternal, proof-trace hash chain SHA-256, knowledge graph SQLite via FFI `libsqlite3`, validasi tren (Kleinberg 2-state burst, z-score lintas sumber, Shannon entropy + TTR anti-slop), CLI `cstlr`, tes deterministik, LTC gate, dan CI.

## Yang baru

- **cstlr-core**: SHA-256 murni Rust (vektor NIST), trace JSONL kanonik dengan hash chain (`hash = sha256_hex(seq\nkind\npayload\nprev_hash\n)`, genesis 64 nol), `verify_jsonl` dengan deteksi tamper/rusak/head mismatch, KG SQLite (`facts`, `UNIQUE(subject, predicate, object, source, time)`, `evidence_hash` kanonik, import transaksional idempoten).
- **cstlr-tlr**: Kleinberg Viterbi deterministik, z-score populasi lintas sumber independen (`z >= z_min` pada `>= k` sumber), anti-slop (min token, TTR, Shannon entropy) dengan alasan penolakan, pipeline `analyze` + `evidence_hash` kanonik.
- **cstlr CLI**: `version`, `hash`, `hash-file`, `trace-demo [--out]`, `verify-trace [--head]`, `kg init|add|import|query|count`, `tlr analyze <file.tsv>` dengan opsi ambang.
- **Tes**: 23 unit test workspace + 42 cek acceptance CLI; determinisme lintas-run diverifikasi `cmp` (trace & TLR).
- **LTC & CI**: `scripts/ltc_gate.py` (profil `red-bean`, freepi dilarang, `.rs`/`.tsv` dipindai), `ltc/` vendored v0.2.1, workflow `verify.yml` dan `ltc-acceptance.yml`.

## Verifikasi

- `bash scripts/verify.sh`: VERIFIKASI LULUS (build release, 23 unit test, 42 acceptance lulus / 0 gagal, DETERMINISME_OK, LTC_GATE_CLI_OK).
- `bash ltc/tests/ci_acceptance.sh`: LTC CI ACCEPTANCE PASS (standalone).
- CI GitHub Actions pada commit `32d69ea`: `verify` success, `ltc-acceptance` success.

## Catatan

- Rilis ini source-only; biner Linux/Windows + checksum menyusul pada Sprint 1 bersama workflow rilis dan smoke test arsip.
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif).
