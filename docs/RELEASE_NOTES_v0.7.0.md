# Release Notes — CSTLR-CPM v0.7.0 (Sprint 6)

Tanggal: 2027-01-01
Status: rilis Sprint 6 (source + biner Linux/Windows + checksum)

## Ringkasan

Sprint 6 memperluas **real-world test** dengan indikator World Bank kedua (`IT.NET.USER.ZS`, pengguna internet % populasi, 2 desimal) dan menutup siklus integritas: hasil round-trip JSONL setiap benchmark realdata kini diverifikasi ulang dengan `kg verify` (`KG_VERIFY_OK facts=50`). Ditambah `docs/QUALITY.md` (checklist pengalaman inti Q1–Q13), `docs/INSIGHTS.md` (riset domain dari sumber nyata: World Bank API, SQLite PRAGMA, W3C PROV-O), dan aset visual README (`docs/assets/`). Semua fitur tetap std-only (tanpa crate eksternal; KG memakai `libsqlite3` sistem via FFI), tanpa jam/RNG/jaringan pada jalur komputasi, dan aditif: tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3`.

## Yang baru

- **Benchmark realdata #2** `scripts/benchmark_realdata_internet.sh [bin]` + fixture `fixtures/worldbank_internet_users_2019_2023_2dp.txt`: data nyata World Bank API `IT.NET.USER.ZS` (*Individuals using the Internet (% of population)*, 2019–2023, 2 desimal ROUND_HALF_UP, `lastupdated 2026-12-16`, 10 negara × 5 tahun = 50 baris, 50/50 nilai terisi, **FAKTA**). 12 assertion: `KG_COUNT n=50`; query Indonesia 5 baris + `2023:69.21`; Nigeria `2019:29.74`; United Kingdom 5 baris; `JSONL_EXPORT facts=50`; ekspor deterministik (`cmp`); sha256 ekspor `eee1c49e1b7ea5079830665d14b30101c63f02bb76ea4e47d7e0414867d456e4`; `JSONL_IMPORT facts=50 added=50 existed=0`; impor ulang `added=0 existed=50`; `kg verify` round-trip `KG_VERIFY_OK facts=50`. Keluaran `BENCH_REALDATA2 <nama> OK`, `REALDATA2_RINGKASAN: 12 lulus, 0 gagal`, `REALDATA2_OK facts=50`. Dokumentasi: `docs/BENCHMARK_REALDATA2_V1.md`, ARCHITECTURE §20.
- **`kg verify` round-trip JSONL** di benchmark realdata #1 (`scripts/benchmark_realdata.sh`): assertion ke-12 `KG_VERIFY_OK facts=50` → `REALDATA_RINGKASAN: 12 lulus, 0 gagal`; `BENCH_REALDATA kg_verify_roundtrip OK`.
- **Tes**: 73 unit test workspace + 240 cek acceptance CLI (termasuk menjalankan kedua benchmark realdata + kg verify round-trip) + benchmark deterministik 12 tugas / 16 assertion + realdata 12 assertion + realdata #2 12 assertion; determinisme lintas-run (`trace`, `tlr`, `datalog`, `cs`, `cfg`, `cfgkg`, `av`, `tlrkg`, `grd`) diverifikasi `cmp` di `scripts/verify.sh`.
- **Dokumentasi**: `docs/QUALITY.md` Q1–Q13 (checklist pengalaman inti + bukti + standar pembanding), `docs/INSIGHTS.md` (3 sumber nyata HTTP 200 2027-01-01), README bagian **Demo visual** + **Kualitas & riset**, aset `docs/assets/` (2 screenshot, `demo.gif`, `demo.webm`) + `scripts/make_visual_assets.sh`.
- **Rilis biner**: workflow `release-binaries.yml` membangun arsip Linux (`cstlr`) dan Windows (`cstlr.exe` + `sqlite3.dll` + `fixtures/`) beserta `.sha256`; smoke arsip menjalankan seluruh perintah Sprint 1–5 (`datalog`, `tlr`, `jsonl`, `cs`, `cfg`, `cfgkg`, `av synth`, `av frame`, `cfg derive-grounded`, `tlr kg-load`/`analyze-kg`, `kg verify`, `serve` `/health` + `/tlr/analyze`).

## Verifikasi

- `bash scripts/verify.sh`: VERIFIKASI LULUS (CSTLR-CPM v0.7.0; build release `--locked`, 73 unit test workspace, 240 acceptance lulus / 0 gagal, benchmark `BENCH_OK tasks=12`, realdata `REALDATA_OK facts=50` 12/12, realdata2 `REALDATA2_OK facts=50` 12/12, `DETERMINISME_OK`, `LTC_GATE_CLI_OK`).
- `python3 scripts/ltc_gate.py`: OK (profil red-bean, freepi dilarang).
- CI GitHub Actions: `verify` success, `ltc-acceptance` success.

## Catatan

- Rilis biner membutuhkan `libsqlite3` sistem di Linux (Ubuntu: `libsqlite3-dev`); arsip Windows menyertakan `sqlite3.dll`.
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif); LTC gate wajib; freepi dilarang permanen untuk klaster red-bean.
