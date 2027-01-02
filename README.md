# CSTLR-CPM

<p align="center"><img src="docs/assets/logo.png" alt="Logo CSTLR-CPM" width="140"></p>

Mesin deterministik nol-LLM untuk klaster red-bean: **proof trace** berantai hash SHA-256, **knowledge graph** SQLite, dan **validasi tren** (Kleinberg burst, z-score lintas sumber, Shannon entropy + TTR anti-slop).

Repo ini membangun arsitektur CSTLR-CPM secara bertahap (Sprint 0 fondasi v0.1.0 + Sprint 1 Datalog/TLR→KG/JSONL v0.2.0 + Sprint 2 CSP solver + CPM CFG engine + provenance KG + sintesis AV + KG→TLR) dan bersifat aditif: tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3`.

## Version manager & launcher (`cstlr-manager`)

`scripts/cstlr-manager.sh` (ikut di arsip rilis sebagai `cstlr-manager`) memasang, memilih,
berpindah, dan memasang ulang versi `cstlr` dari GitHub Release dengan verifikasi SHA256 +
smoke `cstlr version`; data pengguna di `~/.local/share/cstlr/data` tidak pernah disentuh.

```bash
./cstlr-manager install 0.7.0     # unduh + verifikasi sha256 + ekstrak + smoke
./cstlr-manager list              # versi terpasang (* = aktif)
./cstlr-manager use 0.7.0         # pindah versi aktif (switch)
./cstlr-manager reinstall 0.7.0   # pasang ulang; data aman
./cstlr-manager run -- version    # jalankan cstlr versi aktif
./cstlr-manager doctor            # versi aktif, jumlah data + checksum data
```

Launcher desktop: `packaging/cstlr.desktop` + ikon `docs/assets/logo.png` / `logo.ico`
(disalin ke `share/applications` dan `share/icons` di arsip rilis). Detail:
[docs/VERSION_MANAGER.md](docs/VERSION_MANAGER.md).

## Demo visual

Semua aset dihasilkan dari biner `cstlr` nyata oleh `scripts/make_visual_assets.sh` (screenshot terminal dirender dengan PIL; animasi dan klip audiovisual memakai keluaran prosedural engine sendiri — `av frame` value-noise dan `av synth` ADSR).

![Screenshot CLI cstlr: version, cs solve, cfg derive, cfg derive-grounded, av synth, av frame, benchmark deterministik](docs/assets/screenshot-cli.png)

![Screenshot cstlr serve (HTTP lokal /health, /kg/count, /tlr/analyze), kg verify, benchmark data nyata World Bank](docs/assets/screenshot-kg-serve.png)

![Animasi prosedural av frame — value-noise deterministik 10 seed (CAPTION)](docs/assets/demo.gif)

Klip audiovisual pendek (8 detik, WebM VP9 + Opus; audio dari `cstlr av synth`, video dari `cstlr av frame`): [docs/assets/demo.webm](docs/assets/demo.webm)

## Kualitas & riset

- Checklist pengalaman inti + status bukti: [docs/QUALITY.md](docs/QUALITY.md)
- Riset domain & sumber nyata yang memandu fitur: [docs/INSIGHTS.md](docs/INSIGHTS.md)

## Prinsip

- **Std-only**: workspace Rust tanpa crate eksternal. SHA-256 diimplementasikan murni di Rust; SQLite diakses lewat FFI ke `libsqlite3` sistem.
- **Deterministik**: keluaran byte-identik lintas-run untuk input yang sama; tanpa jam dinding, tanpa RNG, tanpa jaringan, tanpa LLM.
- **Terlacak**: setiap langkah penalaran tercatat sebagai record JSONL kanonik dengan hash chain SHA-256.
- **Anti-slop**: teks sintesis wajib melewati ambang panjang minimum, type-token ratio, dan Shannon entropy.
- **LTC**: seluruh berkas mengikuti Local Trusted Core; freepi dilarang permanen untuk klaster red-bean.

## Struktur

```
crates/cstlr-core   SHA-256, proof-trace hash chain, KG SQLite (FFI libsqlite3)
crates/cstlr-tlr    Kleinberg 2-state burst, z-score lintas sumber, entropy + TTR anti-slop, aturan TLR→KG
crates/cstlr-datalog Datalog semi-naive + negasi terstratifikasi (deterministik)
crates/cstlr-cs     CSP domain-hingga: branch-and-bound + minimal unsat core (deterministik)
crates/cstlr-cpm    CFG engine deterministik ber-seed + pohon turunan (bukti) + provenance KG + sintesis AV prosedural
crates/cstlr        CLI tunggal `cstlr`
fixtures/           fixture deterministik (fakta, grounding, TLR, Datalog, JSONL rb1/rb3, CSP, CFG, data nyata World Bank)
tests/accept.sh     acceptance test CLI (285 cek)
scripts/verify.sh   build + unit test + acceptance + benchmark + determinisme
scripts/benchmark_cstlr.sh benchmark deterministik 12 tugas (lihat docs/BENCHMARK_V1.md)
scripts/benchmark_realdata.sh benchmark data nyata World Bank IT.NET.BBND.P2 (lihat docs/BENCHMARK_REALDATA_V1.md)
scripts/benchmark_realdata_internet.sh benchmark data nyata #2 World Bank IT.NET.USER.ZS (lihat docs/BENCHMARK_REALDATA2_V1.md)
scripts/benchmark_realdata_agriland.sh benchmark data nyata #3 World Bank AG.LND.AGRI.ZS (lihat docs/BENCHMARK_REALDATA3_V1.md)
scripts/benchmark_realdata_birthrate.sh benchmark data nyata #4 World Bank SP.DYN.CBRT.IN (lihat docs/BENCHMARK_REALDATA4_V1.md)
scripts/benchmark_digest.sh benchmark kg digest deterministik (urutan-independen, tamper, --expect)
scripts/ltc_gate.py pre-commit gate LTC (profile red-bean)
scripts/cstlr-manager.sh version manager & launcher (install/use/reinstall, data aman)
scripts/make_logo.py  ikon projek docs/assets/logo.{png,ico} (PIL)
ltc/                vendored LTC (Zona A/B, standalone acceptance test)
docs/               arsitektur, LTC
```

## Build & verifikasi

```bash
cargo build --release --locked
cargo test --workspace --locked
bash tests/accept.sh target/release/cstlr
bash scripts/verify.sh
```

Butuh `libsqlite3` sistem (Ubuntu: `libsqlite3-dev`). Tanpa crate eksternal; build tidak memerlukan jaringan.

## Pemakaian CLI

```bash
cstlr version
cstlr hash "abc"
cstlr hash-file <berkas>
cstlr trace-demo [--out trace.jsonl]
cstlr verify-trace trace.jsonl [--head <hash>]
cstlr kg init <db.sqlite>
cstlr kg add <db.sqlite> <subjek> <predikat> <objek> --source <s> --time <t>
cstlr kg import <db.sqlite> <fakta.txt>
cstlr kg query <db.sqlite> [--subject <s>] [--predicate <p>]
cstlr kg count <db.sqlite>
cstlr kg verify <db.sqlite>
cstlr kg digest <db.sqlite> [--expect <sha256>]
cstlr tlr analyze <berkas.tsv> [opsi ambang]
cstlr datalog <program.dl> [--derived]
cstlr tlr to-kg <berkas.tsv> <db.sqlite> --source <s> --time <t> [opsi ambang]
cstlr jsonl export <db.sqlite> [--out <berkas.jsonl>] [--subject <s>] [--predicate <p>]
cstlr jsonl import <db.sqlite> <berkas.jsonl> [--format cstlr|rb1|rb3] [--source <s>] [--time <t>]
cstlr cs solve <berkas.csp>
cstlr cfg derive <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]
cstlr cfg derive-kg <db.sqlite> <berkas.cfg> --source <s> --time <t> [opsi derive]
cstlr cfg derive-grounded <db.sqlite> <berkas.cfg> [--start <SYM>] [--seed <n>] [opsi derive]
cstlr av synth <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.wav>] [--sample-rate <n>] [--token-ms <n>]
cstlr av frame <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.pgm>] [--width <n>] [--height <n>] [--cell <n>]
cstlr tlr kg-load <berkas.tsv> <db.sqlite> --source <s> --time <t>
cstlr tlr analyze-kg <db.sqlite> [opsi ambang]
cstlr serve <db.sqlite> [--bind <addr:port>] [--max-requests <n>]
```

Contoh:

```bash
cstlr trace-demo --out /tmp/demo.jsonl
cstlr verify-trace /tmp/demo.jsonl
# TRACE_OK steps=6 head=<sha256>

cstlr kg init /tmp/kg.sqlite
cstlr kg import /tmp/kg.sqlite fixtures/facts_sample.txt
cstlr kg query /tmp/kg.sqlite --subject harga_beras

cstlr tlr analyze fixtures/tlr_sample.tsv

cstlr datalog fixtures/datalog_sample.dl
# DATALOG_OK facts=26 derived=19 strata=2

cstlr tlr to-kg fixtures/tlr_sample.tsv /tmp/tlr.sqlite --source tlr --time 2026-12-31
# TLR_KG facts=18 added=18 existed=0

cstlr jsonl export /tmp/tlr.sqlite --out /tmp/facts.jsonl
cstlr jsonl import /tmp/kb.sqlite /tmp/facts.jsonl
# JSONL_IMPORT facts=18 added=18 existed=0

cstlr cs solve fixtures/csp_campaign.csp
# CS_OPTIMAL objective=20 nodes=... backtracks=...

cstlr cfg derive fixtures/grammar_campaign.cfg --start CAPTION --seed 7
# CFG_TEXT kesehatan naik baca selengkapnya

cstlr cfg derive-kg /tmp/cfg.sqlite fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --source cstlr --time 2027-01-01
# CFG_KG facts=10 added=10 existed=0

cstlr av synth fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out /tmp/caption.wav
# AV_SYNTH tokens=4 samples=6400 rate=8000 token_ms=200 duration_ms=800 wav_sha256=...

cstlr av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out /tmp/caption.pgm
# AV_FRAME width=64 height=64 pixels=4096 cell=8 ... pgm_sha256=...

cstlr tlr kg-load fixtures/tlr_sample.tsv /tmp/tlrkg.sqlite --source cstlr --time 2027-01-01
# TLR_KG_LOAD facts=45 added=45 existed=0
cstlr tlr analyze-kg /tmp/tlrkg.sqlite

cstlr serve /tmp/tlrkg.sqlite --bind 127.0.0.1:8080
# SERVE_LISTEN addr=127.0.0.1:8080 db=/tmp/tlrkg.sqlite
```

Format keluaran dan rumus lengkap ada di [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## LTC gate

```bash
python3 scripts/ltc_gate.py            # memindai perubahan staged
python3 scripts/ltc_gate.py --files README.md
```

Gate memakai LTC service Zona A (`127.0.0.1:8795`, override `LTC_URL`/`LTC_TOKEN`), profil `red-bean`, dan menolak K3 dengan redaksi > 0. Folder `ltc/` dikecualikan dari pemindaian; berkas `.rs` dan `.tsv` ikut dipindai. CI menjalankan `ltc-acceptance.yml` (standalone, tanpa layanan eksternal) dan `verify.yml`.

## Status

- Versi: **0.9.0** (Sprint 8, 2 Jan 2027) — lihat [CHANGELOG.md](CHANGELOG.md) dan [docs/RELEASE_NOTES_v0.9.0.md](docs/RELEASE_NOTES_v0.9.0.md).
- Lisensi: Apache-2.0 (lihat [LICENSE](LICENSE)).

## Rilis

- **v0.9.0 (Sprint 8)** — tiga item material: benchmark data nyata #3 World Bank `AG.LND.AGRI.ZS` (2 desimal, 50 fakta, 12 assertion), benchmark data nyata #4 World Bank `SP.DYN.CBRT.IN` (1 desimal, 50 fakta, 12 assertion), dan `cstlr kg digest <db> [--expect <sha256>]` (sidik SHA-256 KG deterministik urutan-independen, 11 assertion benchmark); total 74 unit test + 285 cek acceptance + 4 benchmark realdata + benchmark digest; docs ARCHITECTURE §21–§23, QUALITY Q10/Q14, INSIGHTS siklus 2–4. Catatan rilis: [docs/RELEASE_NOTES_v0.9.0.md](docs/RELEASE_NOTES_v0.9.0.md).
- **v0.8.0 (Sprint 7)** — `cstlr-manager` (version manager/launcher: install/use/reinstall/remove, data aman, SHA256) + ikon `docs/assets/logo.{png,ico}` + `packaging/cstlr.desktop` + `docs/QUALITY.md`/`docs/INSIGHTS.md`/`docs/VERSION_MANAGER.md` di arsip rilis; biner Linux/Windows + checksum di GitHub Release: `cstlr-v0.8.0-linux-x86_64.tar.gz` (+ `.sha256`) dan `cstlr-v0.8.0-windows-x86_64.zip` (+ `.sha256`, berisi `cstlr.exe` + `sqlite3.dll` + `fixtures/`). Catatan rilis: [docs/RELEASE_NOTES_v0.8.0.md](docs/RELEASE_NOTES_v0.8.0.md).
- **v0.7.0 (Sprint 6)** — benchmark data nyata kedua World Bank `IT.NET.USER.ZS` (50 fakta, 12 assertion) + `kg verify` round-trip JSONL di kedua benchmark realdata + `docs/QUALITY.md` + `docs/INSIGHTS.md` + aset visual; biner Linux/Windows + checksum di GitHub Release: `cstlr-v0.7.0-linux-x86_64.tar.gz` (+ `.sha256`) dan `cstlr-v0.7.0-windows-x86_64.zip` (+ `.sha256`, berisi `cstlr.exe` + `sqlite3.dll` + `fixtures/`). Catatan rilis: [docs/RELEASE_NOTES_v0.7.0.md](docs/RELEASE_NOTES_v0.7.0.md).
- **v0.6.0 (Sprint 5)** — benchmark data nyata World Bank `IT.NET.BBND.P2` (50 fakta, 11 assertion) + verifikasi integritas KG (`kg verify`); biner Linux/Windows + checksum di GitHub Release: `cstlr-v0.6.0-linux-x86_64.tar.gz` (+ `.sha256`) dan `cstlr-v0.6.0-windows-x86_64.zip` (+ `.sha256`, berisi `cstlr.exe` + `sqlite3.dll` + `fixtures/`). Catatan rilis: [docs/RELEASE_NOTES_v0.6.0.md](docs/RELEASE_NOTES_v0.6.0.md).
- **v0.5.0 (Sprint 4)** — CFG ber-grounding KG (`cfg derive-grounded`) + grafis prosedural (`av frame`, value-noise PGM) + benchmark deterministik 12 tugas; biner Linux/Windows + checksum di GitHub Release: `cstlr-v0.5.0-linux-x86_64.tar.gz` (+ `.sha256`) dan `cstlr-v0.5.0-windows-x86_64.zip` (+ `.sha256`, berisi `cstlr.exe` + `sqlite3.dll` + `fixtures/`). Catatan rilis: [docs/RELEASE_NOTES_v0.5.0.md](docs/RELEASE_NOTES_v0.5.0.md).
- **v0.4.0 (Sprint 3)** — HTTP lokal `cstlr serve` (`/health`, `/kg/count`, `/kg/query`, `/tlr/analyze`) + benchmark deterministik 10 tugas (`scripts/benchmark_cstlr.sh`, `fixtures/csp_bench.csp`, `docs/BENCHMARK_V1.md`); biner Linux/Windows + checksum di GitHub Release: `cstlr-v0.4.0-linux-x86_64.tar.gz` (+ `.sha256`) dan `cstlr-v0.4.0-windows-x86_64.zip` (+ `.sha256`, berisi `cstlr.exe` + `sqlite3.dll` + `fixtures/`). Catatan rilis: [docs/RELEASE_NOTES_v0.4.0.md](docs/RELEASE_NOTES_v0.4.0.md).
- **v0.3.0 (Sprint 2)** — CSP solver, CFG engine + provenance KG, sintesis AV prosedural, integrasi KG→TLR; biner Linux/Windows + checksum di GitHub Release: `cstlr-v0.3.0-linux-x86_64.tar.gz` (+ `.sha256`) dan `cstlr-v0.3.0-windows-x86_64.zip` (+ `.sha256`, berisi `cstlr.exe` + `sqlite3.dll` + `fixtures/`). Catatan rilis: [docs/RELEASE_NOTES_v0.3.0.md](docs/RELEASE_NOTES_v0.3.0.md).
- **v0.2.0 (Sprint 1)** — biner Linux/Windows + checksum di GitHub Release: `cstlr-v0.2.0-linux-x86_64.tar.gz` (+ `.sha256`) dan `cstlr-v0.2.0-windows-x86_64.zip` (+ `.sha256`, berisi `cstlr.exe` + `sqlite3.dll` + `fixtures/`). Smoke arsip: `version`, `trace-demo`, `datalog`, `tlr analyze`, `tlr to-kg`, `jsonl export/import`. Catatan rilis: [docs/RELEASE_NOTES_v0.2.0.md](docs/RELEASE_NOTES_v0.2.0.md).
- **v0.1.0 (Sprint 0)** — rilis source-only fondasi core/TLR; catatan: [docs/RELEASE_NOTES_v0.1.0.md](docs/RELEASE_NOTES_v0.1.0.md).
