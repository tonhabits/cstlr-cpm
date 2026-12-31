# Release Notes — CSTLR-CPM v0.2.0 (Sprint 1)

Tanggal: 2027-01-01
Status: rilis Sprint 1 (source + biner Linux/Windows + checksum)

## Ringkasan

Sprint 1 melengkapi mesin deterministik nol-LLM CSTLR-CPM dengan evaluasi aturan Datalog, jembatan TLR → KG, dan ekspor/impor JSONL untuk interoperabilitas read-only dengan red-bean-1 dan red-bean-3. Tidak ada perubahan pada arsitektur `red-bean-1` maupun `red-bean-3` (aditif).

## Yang baru

- **Datalog (`cstlr-datalog`)**: parser fakta/aturan (`%`/`#` komentar, wildcard `_`), validasi arity + keamanan variabel, stratifikasi graf dependensi (menolak siklus negasi dengan `DATALOG_INVALID:` exit 2), evaluator semi-naive deterministik terurut. CLI `cstlr datalog <program.dl> [--derived]` → `DATALOG_OK facts=N derived=M strata=K`. Fixture `fixtures/datalog_sample.dl` (26 fakta, 19 turunan, 2 strata) + `fixtures/datalog_unstratified.dl`.
- **Aturan TLR → KG (`cstlr-tlr::to_kg`)**: setiap `TrendResult` menjadi 6 fakta deterministik (`trend_accepted`, `trend_validated`, `trend_burst`, `trend_max_z`, `trend_sources`, `trend_evidence`). CLI `cstlr tlr to-kg <berkas.tsv> <db.sqlite> --source <s> --time <t> [opsi ambang]` → `TLR_KG facts=18 added=18 existed=0` (idempoten, transaksional).
- **Jembatan JSONL (`cstlr-core::jsonl` + CLI `jsonl`)**: ekspor kanonik 6 field terurut; impor memverifikasi `evidence_hash`, menolak field asing/baris rusak (`JSONL_INVALID: baris N: ...` exit 2); format `rb1` (`instruction`/`numbers` → `rb1_fact`) dan `rb3` (`fact`/`rule` → `rb3_fact`/`rb3_rule`); fixture `fixtures/rb1_facts.jsonl` + `fixtures/rb3_knowledge.jsonl`.
- **Tes**: 43 unit test workspace + 92 cek acceptance CLI; determinisme lintas-run (`trace`, `tlr`, `datalog`) diverifikasi `cmp` di `scripts/verify.sh`.
- **Rilis biner**: workflow `release-binaries.yml` membangun arsip Linux (`cstlr`) dan Windows (`cstlr.exe`) beserta `.sha256`; smoke arsip `--version`, `selftest`/`datalog`/`tlr` dijalankan dari biner arsip.

## Verifikasi

- `bash scripts/verify.sh`: VERIFIKASI LULUS (CSTLR-CPM v0.2.0; build release, 43 unit test, 92 acceptance lulus / 0 gagal, DETERMINISME_OK, LTC_GATE_CLI_OK).
- `bash ltc/tests/ci_acceptance.sh`: LTC CI ACCEPTANCE PASS (standalone).
- CI GitHub Actions: `verify` success, `ltc-acceptance` success.
- Smoke rilis dari arsip terunduh: `sha256sum -c`, `cstlr --version` → `cstlr 0.2.0`, `cstlr datalog fixtures/datalog_sample.dl` → `DATALOG_OK facts=26 derived=19 strata=2`, `cstlr tlr analyze fixtures/tlr_sample.tsv` → 3 baris JSON.

## Catatan

- Rilis biner membutuhkan `libsqlite3` sistem (Ubuntu: `libsqlite3-dev`; Windows: `sqlite3.dll` disertakan bila tersedia — lihat catatan workflow).
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif); LTC gate wajib; freepi dilarang permanen untuk klaster red-bean.
