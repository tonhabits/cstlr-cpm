# Release Notes — CSTLR-CPM v0.4.0 (Sprint 3)

Tanggal: 2027-01-01
Status: rilis Sprint 3 (source + biner Linux/Windows + checksum)

## Ringkasan

Sprint 3 menambahkan antarmuka HTTP lokal deterministik (`cstlr serve`) dan benchmark deterministik 10 tugas untuk mengikat keluaran kunci seluruh engine CSTLR-CPM. Semua fitur tetap std-only (tanpa crate eksternal; KG memakai `libsqlite3` sistem via FFI), tanpa jam/RNG/jaringan pada jalur komputasi, dan aditif: tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3`.

## Yang baru

- **HTTP lokal `cstlr serve`** (`crates/cstlr/src/serve.rs`, std-only `TcpListener`, tanpa axum/hyper): `cstlr serve <db.sqlite> [--bind <addr:port>] [--max-requests <n>]` (default `127.0.0.1:8080`) → `SERVE_LISTEN addr=<ip:port> db=<path>`, `SERVE_REQ <status> <request line>`, `SERVE_DONE requests=N`.
  - `GET /health` → `{"status":"ok","service":"cstlr","version":"0.4.0"}`.
  - `GET /kg/count` → `{"facts":N}`.
  - `GET /kg/query[?subject=<s>&predicate=<p>]` → `{"count":N,"facts":[{subject,predicate,object,source,time,evidence_hash},...]}`; parameter asing → 400.
  - `GET /tlr/analyze` → membaca fakta `tlr_sample`/`tlr_text` dari KG, menjalankan pipeline `analyze` default, `{"count":N,"results":[<TrendResult kanonik>,...]}` (sama dengan `tlr analyze-kg`); parameter asing → 400; KG kosong → `{"count":0,"results":[]}`.
  - Path tak dikenal → 404; method non-GET pada path dikenal → 405; request line rusak → 400; `HEAD` mengirim header tanpa body; respons `HTTP/1.1` + `Content-Type: application/json` + `Content-Length` + `Connection: close`.
- **Benchmark deterministik** `scripts/benchmark_cstlr.sh [bin]` (10 tugas / 12 assertion, dijalankan juga oleh `scripts/verify.sh`): CSP `csp_campaign` (`objective=20 nodes=89 backtracks=88`), fixture baru `fixtures/csp_bench.csp` (6 var, 7 constraint → `objective=30 nodes=314 backtracks=313`, `a=3`), `csp_unsat` (`core=c1,c2 nodes=1 backtracks=0`), Datalog (`facts=26 derived=19 strata=2`), CFG (`text_sha256=bd73b03c…`), provenance KG (`CFG_KG facts=10 added=10 existed=0`), AV (`wav_sha256=63bf7408… bytes=12844`), TLR KG (`facts=45`, `analyze-kg` sha256 `39b37d79…`), round-trip JSONL (`facts=18`). Keluaran `BENCH <nama> OK`, `BENCH_RINGKASAN: 12 lulus, 0 gagal`, `BENCH_OK tasks=10`. Dokumentasi: `docs/BENCHMARK_V1.md`, ARCHITECTURE §16.
- **Tes**: 66 unit test workspace + 194 cek acceptance CLI + benchmark 12 assertion; determinisme lintas-run (`trace`, `tlr`, `datalog`, `cs`, `cfg`, `cfgkg`, `av`, `tlrkg`) diverifikasi `cmp` di `scripts/verify.sh`.
- **Rilis biner**: workflow `release-binaries.yml` membangun arsip Linux (`cstlr`) dan Windows (`cstlr.exe` + `sqlite3.dll`) beserta `.sha256`; smoke arsip kini juga menjalankan `cs solve`, `cfg derive`, `cfg derive-kg`, `av synth`, `tlr kg-load`, `tlr analyze-kg`, dan `serve` (`/health`, `/tlr/analyze`) dari biner arsip.

## Verifikasi

- `bash scripts/verify.sh`: VERIFIKASI LULUS (CSTLR-CPM v0.4.0; build release `--locked`, 66 unit test workspace, 194 acceptance lulus / 0 gagal, benchmark `BENCH_OK tasks=10`, `DETERMINISME_OK`, `LTC_GATE_CLI_OK`).
- `bash tests/accept.sh target/release/cstlr` diulang 3x: 3/3 `RINGKASAN: 194 lulus, 0 gagal`.
- `python3 scripts/ltc_gate.py`: OK (profil red-bean, freepi dilarang).
- CI GitHub Actions: `verify` success, `ltc-acceptance` success.
- GitHub Release `v0.4.0` (tag di main `495b9c0`): `release-binaries` run 53124861525 **success** → 4 aset: `cstlr-v0.4.0-linux-x86_64.tar.gz` (471.610 B) + `.sha256`, `cstlr-v0.4.0-windows-x86_64.zip` (1.003.642 B) + `.sha256`.
- Unduh ke direktori bersih + `sha256sum -c` kedua sidecar: **OK**. Ekstrak: Linux `cstlr` 995.200 B; Windows `cstlr.exe` 839.168 B PE32+ x86-64 + `sqlite3.dll` 1.149.440 B + `fixtures/` (10 berkas) + README + LICENSE.
- Smoke dari biner arsip Linux (di direktori arsip): `version` → `cstlr 0.4.0`; `datalog fixtures/datalog_sample.dl` → `DATALOG_OK facts=26 derived=19 strata=2`; `cs solve fixtures/csp_bench.csp` → `CS_OPTIMAL objective=30 nodes=314 backtracks=313`; `cfg derive --start CAPTION --seed 7` → `CFG_DERIVED … text_sha256=bd73b03c8d7af7d09e299f833e6537921ecf7a140e9d7fac94424c37da57fdce`; `av synth --out smoke.wav` → `AV_SYNTH tokens=4 samples=6400 rate=8000 token_ms=200 duration_ms=800 wav_sha256=63bf740849e72637ea01455ed3f1ed03091e730e18f2f5ba7c5c863f77b7b24c` (`AV_WRITTEN bytes=12844`); `tlr kg-load` → `TLR_KG_LOAD facts=45 added=45 existed=0`; `tlr analyze-kg` → sha256 `39b37d79d301a40999e90fd652f25c28dabf71d70c6cb6ba7c840999d4fd0913`; `scripts/benchmark_cstlr.sh <biner arsip>` → `BENCH_RINGKASAN: 12 lulus, 0 gagal` + `BENCH_OK tasks=10`.
- Smoke `serve` dari biner arsip (`serve smoke_tlr.sqlite --bind 127.0.0.1:0 --max-requests 3`): `SERVE_LISTEN addr=127.0.0.1:44311 db=smoke_tlr.sqlite`; `GET /health` → `{"status":"ok","service":"cstlr","version":"0.4.0"}`; `GET /tlr/analyze` → `"count":3` (memuat `beras`); `GET /kg/count` → `{"facts":45}`; `SERVE_DONE requests=3`, exit 0.

## Catatan

- Rilis biner membutuhkan `libsqlite3` sistem di Linux (Ubuntu: `libsqlite3-dev`); arsip Windows menyertakan `sqlite3.dll`.
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif); LTC gate wajib; freepi dilarang permanen untuk klaster red-bean.
