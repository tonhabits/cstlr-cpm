# Release Notes — CSTLR-CPM v0.9.0 (Sprint 8: realdata #3 + realdata #4 + `kg digest`)

Tanggal: 2027-01-02
Status: rilis Sprint 8 (source + biner Linux/Windows + checksum)

## Ringkasan

Sprint 8 mengumpulkan tiga item material (mengikuti catatan churn rilis): benchmark data nyata #3
World Bank `AG.LND.AGRI.ZS`, benchmark data nyata #4 World Bank `SP.DYN.CBRT.IN`, dan fitur
`cstlr kg digest` untuk sidik KG deterministik. Semua fitur tetap std-only (tanpa crate eksternal;
KG memakai `libsqlite3` sistem via FFI), tanpa jam/RNG/jaringan pada jalur komputasi, dan aditif:
tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3`. Framing: repo ini adalah mesin
referensi konsep CSTLR-CPM, bukan lini produk terpisah.

## Yang baru

- **Benchmark data nyata #3 — World Bank `AG.LND.AGRI.ZS`** (`scripts/benchmark_realdata_agriland.sh`
  + `fixtures/worldbank_agri_land_2019_2023_2dp.txt`, 2 desimal, 50 baris, `lastupdated 2026-12-16`,
  salinan identik dataset red-bean-1): ingest 50 fakta `agri_land_pct_2dp` ber-provenance
  (`worldbank-AG.LND.AGRI.ZS`), 12 assertion (query Indonesia `2023:28.91`, Nigeria `2019:75.11`,
  United Kingdom 5 baris, JSONL export deterministik sha256 `f4a66550…5d6e`, impor round-trip
  idempoten, `kg verify` round-trip `KG_VERIFY_OK facts=50`) → `REALDATA3_RINGKASAN: 12 lulus, 0 gagal`,
  `REALDATA3_OK facts=50`; docs `docs/BENCHMARK_REALDATA3_V1.md`, ARCHITECTURE §21, QUALITY Q10.
- **Benchmark data nyata #4 — World Bank `SP.DYN.CBRT.IN`** (`scripts/benchmark_realdata_birthrate.sh`
  + `fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt`, 1 desimal, 50 baris, `lastupdated
  2026-12-16`, salinan identik dataset red-bean-1): ingest 50 fakta `crude_birth_rate_1dp`
  (`worldbank-SP.DYN.CBRT.IN`), 12 assertion (query Indonesia `2023:15.9`, Nigeria `2019:34.7`,
  JSONL export deterministik sha256 `2637661a…0c4f`, impor round-trip idempoten, `kg verify`
  round-trip `KG_VERIFY_OK facts=50`) → `REALDATA4_RINGKASAN: 12 lulus, 0 gagal`, `REALDATA4_OK
  facts=50`; docs `docs/BENCHMARK_REALDATA4_V1.md`, ARCHITECTURE §22, QUALITY Q10, INSIGHTS siklus 3.
- **`cstlr kg digest <db.sqlite> [--expect <sha256>]`** (`crates/cstlr-core/src/kg.rs` +
  `crates/cstlr/src/main.rs`): sidik SHA-256 deterministik atas baris kanonik fakta terurut
  (tidak bergantung urutan penyisipan; perubahan field/`evidence_hash` mengubah sidik; KG kosong =
  `sha256("")` `e3b0c442… facts=0`); keluaran `KG_DIGEST sha256=… facts=N`, `--expect` →
  `KG_DIGEST_COCOK` (exit 0) / `KG_DIGEST_BEDA` (exit 1). Unit test Rust urutan-independen + tamper +
  kosong; `scripts/benchmark_digest.sh` 11 assertion (`DIGEST_BENCH_OK checks=11`, fixture 50 fakta
  `SP.DYN.CBRT.IN` sidik `0b050639…17a8`); 9 cek acceptance baru; docs ARCHITECTURE §23, QUALITY Q14,
  INSIGHTS siklus 4 (RFC 8785, RFC 9162, W3C PROV-O).
- **Tes**: 74 unit test workspace + 285 cek acceptance CLI + benchmark deterministik 12 tugas /
  16 assertion + realdata #1–#4 masing-masing 12 assertion + benchmark digest 11 assertion;
  determinisme lintas-run diverifikasi `cmp` di `scripts/verify.sh`.

## Verifikasi

- `bash scripts/verify.sh`: VERIFIKASI LULUS (CSTLR-CPM v0.9.0; build release `--locked`, 74 unit
  test workspace, 285 acceptance lulus / 0 gagal, benchmark `BENCH_OK tasks=12`, realdata #1–#4
  masing-masing 12/12 + `kg verify` round-trip, `BENCH_DIGEST` 11/11, `DETERMINISME_OK`,
  `LTC_GATE_CLI_OK`).
- `python3 scripts/ltc_gate.py`: OK (profil red-bean, freepi dilarang).
- CI GitHub Actions: `verify` success, `ltc-acceptance` success.
- GitHub Release `v0.9.0`: `release-binaries` run **success** → 4 aset (lihat bukti smoke di bawah).

## Catatan

- Rilis biner membutuhkan `libsqlite3` sistem di Linux (Ubuntu: `libsqlite3-dev`); arsip Windows
  menyertakan `sqlite3.dll`.
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif); LTC gate wajib; freepi
  dilarang permanen untuk klaster red-bean.
