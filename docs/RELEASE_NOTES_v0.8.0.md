# Release Notes — CSTLR-CPM v0.8.0 (Sprint 7 / Q13)

Tanggal: 2027-01-01
Status: rilis Sprint 7 (source + biner Linux/Windows + checksum)

## Ringkasan

Sprint 7 menutup Q13 (arahan owner 1 Jan 2027 15:38 UTC): CSTLR-CPM kini punya **version manager/launcher** (`cstlr-manager`), **ikon projek** (`logo.png`/`logo.ico`), dan **entri desktop** (`cstlr.desktop`), serta membawa `docs/QUALITY.md`, `docs/INSIGHTS.md`, dan `docs/VERSION_MANAGER.md` ke dalam arsip rilis. Semua fitur tetap std-only (tanpa crate eksternal; KG memakai `libsqlite3` sistem via FFI), tanpa jam/RNG/jaringan pada jalur komputasi, dan aditif: tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3`.

## Yang baru

- **Version manager & launcher `cstlr-manager`** (`scripts/cstlr-manager.sh`, ikut arsip rilis): `install <ver>`, `use`/`switch <ver>`, `reinstall <ver>`, `remove <ver>`, `list`, `current`, `run -- <args>`, `path`, `remote`, `doctor`. Layout `$CSTLR_VM_HOME/{versions/<ver>, current -> versions/<ver>, data/}`; unduh `cstlr-v<ver>-linux-x86_64.tar.gz` + `.sha256` dari GitHub Release (atau `CSTLR_VM_SOURCE` lokal), verifikasi SHA256, ekstrak staging + `mv`, smoke `cstlr version`. Data pengguna di `data/` tidak pernah disentuh switch/reinstall/remove; checksum rusak dan remove versi aktif ditolak. Dokumentasi: `docs/VERSION_MANAGER.md`, README bagian **Version manager & launcher**.
- **Ikon & launcher desktop**: `docs/assets/logo.png` (512×512) + `logo.ico` (16..256) + `logo-160.png` via `scripts/make_logo.py` (motif rantai bukti 3 blok + node verifikasi hijau + aksen amber), logo di kepala README; `packaging/cstlr.desktop` (`Name=CSTLR-CPM`, `Icon=cstlr`, `Exec=cstlr-manager run -- version`; `desktop-file-validate` bersih).
- **Arsip rilis**: workflow `release-binaries.yml` menyalin `cstlr-manager`, `packaging/cstlr.desktop`, `share/icons/cstlr.{png,ico}`, `docs/QUALITY.md`, `docs/INSIGHTS.md`, `docs/VERSION_MANAGER.md`, `docs/assets/*` ke arsip Linux dan Windows.
- **Tes**: 73 unit test workspace + 260 cek acceptance CLI (20 cek baru Q13: install/switch/reinstall/remove, data aman, checksum rusak ditolak, doctor, run version, logo, `.desktop`, workflow) + benchmark deterministik 12 tugas / 16 assertion + realdata 12 assertion + realdata #2 12 assertion; determinisme lintas-run diverifikasi `cmp` di `scripts/verify.sh`.

## Verifikasi

- `bash scripts/verify.sh`: VERIFIKASI LULUS (CSTLR-CPM v0.8.0; build release `--locked`, 73 unit test workspace, 260 acceptance lulus / 0 gagal, benchmark `BENCH_OK tasks=12`, realdata `REALDATA_OK facts=50` 12/12, realdata2 `REALDATA2_OK facts=50` 12/12, `DETERMINISME_OK`, `LTC_GATE_CLI_OK`).
- `python3 scripts/ltc_gate.py`: OK (profil red-bean, freepi dilarang).
- CI GitHub Actions: `verify` success, `ltc-acceptance` success.
- GitHub Release `v0.8.0` (tag di main `db5632a`): `release-binaries` run 53220686739 **success** → 4 aset: `cstlr-v0.8.0-linux-x86_64.tar.gz` (1.212.621 B) + `.sha256`, `cstlr-v0.8.0-windows-x86_64.zip` (1.746.352 B) + `.sha256`.
- Unduh ke direktori bersih + `sha256sum -c` kedua sidecar: **OK**. Arsip Linux memuat `cstlr` 1.042.064 B, `cstlr-manager` 8.158 B executable, `share/applications/cstlr.desktop`, `share/icons/cstlr.{png,ico}`, `docs/{QUALITY.md,INSIGHTS.md,VERSION_MANAGER.md,assets/*}`, `fixtures/`; arsip Windows memuat `cstlr.exe` 895.488 B PE32+ x86-64 + `sqlite3.dll` 1.149.440 B + `cstlr-manager` + docs/share/fixtures yang sama.
- Smoke dari biner arsip Linux: `version` → `cstlr 0.8.0`; `benchmark_cstlr.sh <biner arsip>` → `BENCH_RINGKASAN: 16 lulus, 0 gagal` + `BENCH_OK tasks=12`; `benchmark_realdata.sh <biner arsip>` → `REALDATA_RINGKASAN: 12 lulus, 0 gagal` + `REALDATA_OK facts=50`; `benchmark_realdata_internet.sh <biner arsip>` → `REALDATA2_RINGKASAN: 12 lulus, 0 gagal` + `REALDATA2_OK facts=50`; `tlr kg-load` + `kg verify` → `KG_VERIFY_OK facts=45`.
- Smoke `cstlr-manager` dari arsip: `cstlr-manager install 0.8.0` (unduh GitHub Release v0.8.0 + verifikasi SHA256) → `terpasang v0.8.0 (sha256 7446bc1a4ccb07cc32e1b4740599b404d6c219e320c89468b56d0ecfcdf0e4b1)`; `run -- version` → `cstlr 0.8.0`; `doctor` → `doctor=OK`.

## Catatan

- Rilis biner membutuhkan `libsqlite3` sistem di Linux (Ubuntu: `libsqlite3-dev`); arsip Windows menyertakan `sqlite3.dll`.
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif); LTC gate wajib; freepi dilarang permanen untuk klaster red-bean.
