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
- GitHub Release `v0.5.0` (tag di main `52de45d`): `release-binaries` run 53138078422 **success** → 4 aset: `cstlr-v0.5.0-linux-x86_64.tar.gz` (489.135 B) + `.sha256`, `cstlr-v0.5.0-windows-x86_64.zip` (1.021.639 B) + `.sha256`.
- Unduh ke direktori bersih + `sha256sum -c` kedua sidecar: **OK**. Ekstrak: Linux `cstlr` 1.038.512 B; Windows `cstlr.exe` 890.880 B PE32+ x86-64 + `sqlite3.dll` 1.149.440 B + `fixtures/` (11 berkas) + README + LICENSE.
- Smoke dari biner arsip Linux (di direktori arsip): `version` → `cstlr 0.5.0`; `kg import smoke_ground.sqlite fixtures/grounding_facts.txt` → `KG_IMPORT added=13 existed=0`; `cfg derive-grounded … CAPTION seed 7` → `CFG_DERIVED steps=5 leaves=4 seed=7 start=CAPTION text_sha256=bd73b03c8d7af7d09e299f833e6537921ecf7a140e9d7fac94424c37da57fdce` + `CFG_GROUNDED facts=13 terminals=14 alternatives=14`; `av frame … --out smoke.pgm` → `AV_FRAME width=64 height=64 pixels=4096 cell=8 seed=7 noise_seed=13651448669608277975 … pgm_sha256=0d2ca968194444e66f98c801a2fb4ae82b776aa6392737c32135f02e7c76f64a` + `AV_WRITTEN path=smoke.pgm bytes=4109`; `cs solve fixtures/csp_bench.csp` → `CS_OPTIMAL objective=30 nodes=314 backtracks=313`; `tlr kg-load` → `TLR_KG_LOAD facts=45 added=45 existed=0`; `scripts/benchmark_cstlr.sh <biner arsip>` → `BENCH_RINGKASAN: 16 lulus, 0 gagal` + `BENCH_OK tasks=12`.
- Smoke `serve` dari biner arsip (`serve smoke_tlr.sqlite --bind 127.0.0.1:0 --max-requests 3`): `SERVE_LISTEN addr=127.0.0.1:41195`; `GET /health` → `{"status":"ok","service":"cstlr","version":"0.5.0"}`; `GET /tlr/analyze` → `"count":3`; `GET /kg/count` → `{"facts":45}`; `SERVE_DONE requests=3`, exit 0.

## Catatan

- Rilis biner membutuhkan `libsqlite3` sistem di Linux (Ubuntu: `libsqlite3-dev`); arsip Windows menyertakan `sqlite3.dll`.
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif); LTC gate wajib; freepi dilarang permanen untuk klaster red-bean.
