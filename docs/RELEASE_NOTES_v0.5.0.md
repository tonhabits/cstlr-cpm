# Release Notes — CSTLR-CPM v0.5.0 (Sprint 4)

Tanggal: 2027-01-01
Status: rilis Sprint 4 (source + biner Linux/Windows + checksum)

## Ringkasan

Sprint 4 menegakkan prinsip "tanpa klaim tanpa provenance" pada engine CFG (konten hanya dari token yang ada di KG), melengkapi sintesis AV prosedural dengan grafis value-noise deterministik, dan memperluas benchmark deterministik ke 12 tugas. Semua fitur tetap std-only (tanpa crate eksternal; KG memakai `libsqlite3` sistem via FFI), tanpa jam/RNG/jaringan pada jalur komputasi, dan aditif: tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3`.

## Yang baru

- **CFG ber-grounding KG (`cstlr-cpm::kg_terminals`, `grounded_alternatives`, `derive_grounded` + CLI `cfg derive-grounded`)**: himpunan terminal diizinkan = token dari `subject`/`object` semua fakta KG (dipisah karakter non-alfanumerik); alternatif grammar dipruning ke fixed point (semua terminal diizinkan dan semua nonterminal ber-grounding); derivasi memilih di antara alternatif sah dengan `SplitMix64(seed) % jumlah_alternatif_sah` dan mencatat indeks alternatif asli (1-based) di pohon bukti. CLI `cstlr cfg derive-grounded <db.sqlite> <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]` → baris `cfg derive` + `CFG_GROUNDED facts=F terminals=T alternatives=A`; start tanpa turunan ber-grounding → `CFG_GROUNDED_INVALID: ...` (exit 2). Fixture `fixtures/grounding_facts.txt` (13 fakta kata) memulihkan seluruh 14 alternatif grammar kampanye sehingga keluaran identik `cfg derive`; KG terbatas (`beras`, `naik`) memaksa HEADLINE → `beras naik` (3 alternatif) dan CAPTION tidak layak (exit 2).
- **Grafis prosedural (`cstlr-cpm::av::value_noise`, `render_frame` + CLI `av frame`)**: value-noise integer dua oktave (lattice `mix64((gx<<32)^gy ^ seed) % 256`, interpolasi bilinear integer; piksel `(3*coarse + fine)/4`, `noise_seed = u64(16 hex pertama text_sha256) XOR seed`), keluaran PGM biner `P5\n<W> <H>\n255\n` + piksel abu-abu. CLI `cstlr av frame <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.pgm>] [--width <n>] [--height <n>] [--cell <n>] [--max-depth <n>] [--max-steps <n>]` → `AV_FRAME width=W height=H pixels=P cell=C seed=S noise_seed=N text_sha256=<hash> pgm_sha256=<hash>` (+ `AV_WRITTEN path=<f> bytes=B`). Default 64×64 cell 8 → 4109 byte, `pgm_sha256=0d2ca968194444e66f98c801a2fb4ae82b776aa6392737c32135f02e7c76f64a` (CAPTION seed 7); 32×16 cell 4 → 512 piksel, `pgm_sha256=e16ab718a6c51a5012a280b062c101eef942e529a41f9b1fb2c2d903b1388946`; dimensi 1..1024, cell 1..256.
- **Benchmark deterministik diperluas** `scripts/benchmark_cstlr.sh [bin]` → **12 tugas / 16 assertion** (tambah `cfg derive-grounded` dan `av frame`); keluaran `BENCH_RINGKASAN: 16 lulus, 0 gagal`, `BENCH_OK tasks=12`. Dokumentasi `docs/BENCHMARK_V1.md`, ARCHITECTURE §16.
- **Tes**: 72 unit test workspace + 221 cek acceptance CLI + benchmark 16 assertion; determinisme lintas-run (`trace`, `tlr`, `datalog`, `cs`, `cfg`, `cfgkg`, `av`, `tlrkg`, `grd`) diverifikasi `cmp` di `scripts/verify.sh`.
- **Rilis biner**: workflow `release-binaries.yml` membangun arsip Linux (`cstlr`) dan Windows (`cstlr.exe` + `sqlite3.dll`) beserta `.sha256`; smoke arsip kini juga menjalankan `cfg derive-grounded` (`KG_IMPORT added=13`, `CFG_GROUNDED facts=13 terminals=14 alternatives=14`, `text_sha256=bd73b03c…`) dan `av frame` (`pgm_sha256=0d2ca968…`, `bytes=4109`) selain smoke Sprint 1–3 (`datalog`, `tlr`, `jsonl`, `cs`, `cfg`, `cfgkg`, `av synth`, `tlr kg-load`/`analyze-kg`, `serve` `/health` + `/tlr/analyze`).

## Verifikasi

- `bash scripts/verify.sh`: VERIFIKASI LULUS (CSTLR-CPM v0.5.0; build release `--locked`, 72 unit test workspace, 221 acceptance lulus / 0 gagal, benchmark `BENCH_OK tasks=12`, `DETERMINISME_OK`, `LTC_GATE_CLI_OK`).
- `bash tests/accept.sh target/release/cstlr` diulang 3x: 3/3 `RINGKASAN: 221 lulus, 0 gagal`.
- `python3 scripts/ltc_gate.py`: OK (profil red-bean, freepi dilarang).
- CI GitHub Actions: `verify` success, `ltc-acceptance` success.
- Smoke rilis dari arsip terunduh: dicatat pada pembaruan rilis setelah aset `cstlr-v0.5.0-*` terunggah dan diuji (sha256sum -c, sidecar, `version` → `cstlr 0.5.0`, perintah Sprint 2–4 + `serve` dari biner arsip).

## Catatan

- Rilis biner membutuhkan `libsqlite3` sistem di Linux (Ubuntu: `libsqlite3-dev`); arsip Windows menyertakan `sqlite3.dll`.
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif); LTC gate wajib; freepi dilarang permanen untuk klaster red-bean.
