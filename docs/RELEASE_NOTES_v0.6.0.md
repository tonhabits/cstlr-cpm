# Release Notes — CSTLR-CPM v0.6.0 (Sprint 5)

Tanggal: 2027-01-01
Status: rilis Sprint 5 (source + biner Linux/Windows + checksum)

## Ringkasan

Sprint 5 menambah dukungan **real-world test** berdata nyata (World Bank `IT.NET.BBND.P2`) dan verifikasi integritas KG (`kg verify`) untuk mendeteksi perubahan fakta atau hash bukti palsu. Semua fitur tetap std-only (tanpa crate eksternal; KG memakai `libsqlite3` sistem via FFI), tanpa jam/RNG/jaringan pada jalur komputasi, dan aditif: tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3`.

## Yang baru

- **Benchmark data nyata** `scripts/benchmark_realdata.sh [bin]` + fixture `fixtures/worldbank_broadband_2019_2023_2dp.txt`: data nyata World Bank API `IT.NET.BBND.P2` (fixed broadband subscriptions per 100 people, 2019–2023, 2 desimal, `lastupdated 2026-12-16`; 10 negara × 5 tahun = 50 baris; salinan identik dataset red-bean-1; **FAKTA**, bukan simulasi). 11 assertion: ingest 50 fakta `negara | broadband_pct_2dp | tahun:nilai | worldbank-IT.NET.BBND.P2 | 2026-12-16` ke KG → `KG_COUNT n=50`; query Indonesia 5 baris + `2023:4.82`; Nigeria `2019:0.04`; United Kingdom 5 baris; `JSONL_EXPORT facts=50`; ekspor deterministik (`cmp`); sha256 ekspor `643f706b3b5080fe38a7712092c6c1fe48b95392b8c22ee58255e26a65b424a3`; `JSONL_IMPORT facts=50 added=50 existed=0`; impor ulang `added=0 existed=50`. Keluaran `BENCH_REALDATA <nama> OK`, `REALDATA_RINGKASAN: 11 lulus, 0 gagal`, `REALDATA_OK facts=50`. Dokumentasi: `docs/BENCHMARK_REALDATA_V1.md`, ARCHITECTURE §17.
- **Verifikasi integritas KG** (`cstlr-core::kg::verify_fact_hashes` + CLI `cstlr kg verify <db.sqlite>`): hitung ulang `evidence_hash` setiap fakta dan bandingkan dengan yang tersimpan → `KG_VERIFY_OK facts=N` (exit 0, termasuk KG kosong `facts=0`) atau baris `KG_TAMPERED subject=… predicate=… object=… stored=<hash> expected=<hash>` + `KG_VERIFY_FAIL facts=N tampered=M` (exit 1); mendeteksi perubahan field maupun hash bukti palsu. ARCHITECTURE §18.
- **Tes**: 73 unit test workspace + 229 cek acceptance CLI + benchmark deterministik 12 tugas / 16 assertion + benchmark data nyata 11 assertion; determinisme lintas-run (`trace`, `tlr`, `datalog`, `cs`, `cfg`, `cfgkg`, `av`, `tlrkg`, `grd`) diverifikasi `cmp` di `scripts/verify.sh`.
- **Rilis biner**: workflow `release-binaries.yml` membangun arsip Linux (`cstlr`) dan Windows (`cstlr.exe` + `sqlite3.dll`) beserta `.sha256`; smoke arsip kini juga menjalankan `kg verify smoke_tlr.sqlite` (`KG_VERIFY_OK facts=45`) selain smoke Sprint 1–4 (`datalog`, `tlr`, `jsonl`, `cs`, `cfg`, `cfgkg`, `av synth`, `av frame`, `cfg derive-grounded`, `tlr kg-load`/`analyze-kg`, `serve` `/health` + `/tlr/analyze`).

## Verifikasi

- `bash scripts/verify.sh`: VERIFIKASI LULUS (CSTLR-CPM v0.6.0; build release `--locked`, 73 unit test workspace, 229 acceptance lulus / 0 gagal, benchmark `BENCH_OK tasks=12`, real-data `REALDATA_OK facts=50`, `DETERMINISME_OK`, `LTC_GATE_CLI_OK`).
- `bash tests/accept.sh target/release/cstlr` diulang 3x: 3/3 `RINGKASAN: 229 lulus, 0 gagal`.
- `python3 scripts/ltc_gate.py`: OK (profil red-bean, freepi dilarang).
- CI GitHub Actions: `verify` success, `ltc-acceptance` success.
- Smoke rilis dari arsip terunduh: dicatat pada pembaruan rilis setelah aset `cstlr-v0.6.0-*` terunggah dan diuji (sha256sum -c, sidecar, `version` → `cstlr 0.6.0`, perintah Sprint 2–5 + `serve` dari biner arsip).

## Catatan

- Rilis biner membutuhkan `libsqlite3` sistem di Linux (Ubuntu: `libsqlite3-dev`); arsip Windows menyertakan `sqlite3.dll`.
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif); LTC gate wajib; freepi dilarang permanen untuk klaster red-bean.
