# Release Notes — CSTLR-CPM v0.3.0 (Sprint 2)

Tanggal: 2027-01-01
Status: rilis Sprint 2 (source + biner Linux/Windows + checksum)

## Ringkasan

Sprint 2 melengkapi mesin deterministik nol-LLM CSTLR-CPM dengan solver CSP, engine CFG ber-seed dengan pohon turunan, provenance KG untuk turunan CFG, sintesis audio-visual prosedural deterministik, dan integrasi KG→TLR untuk input tren. Semua fitur std-only (tanpa crate eksternal; KG memakai `libsqlite3` sistem via FFI), tanpa jam/RNG/jaringan, dan bersifat aditif: tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3`.

## Yang baru

- **CSP solver (`cstlr-cs`)**: parser `.csp` (`var`, `constraint eq|neq|lt|le|gt|ge`, `forbid`, `lin ... <=|>=|==`, `objective max|min`), propagasi arc-consistency + batas interval linier, backtracking deterministik dengan branch-and-bound, dan **minimal unsat core** (deletion filter). CLI `cstlr cs solve <berkas.csp>` → `CS_OPTIMAL objective=20 nodes=X backtracks=Y` / `CS_SAT ...` / `CS_UNSAT core=c1,c2 ...`; fixture `fixtures/csp_campaign.csp` (objective 20; topik=3 format=1 kanal=3 jadwal=5 anggaran=1) dan `fixtures/csp_unsat.csp` (core `c1,c2`).
- **CPM CFG engine (`cstlr-cpm`)**: grammar `NAMA -> alt1 | alt2` dengan validasi nonterminal ganda/tak terdefinisi/alternatif kosong; derivasi kiri dengan PRNG SplitMix64 ber-seed (`next() % jumlah_alternatif`), batas kedalaman (32) dan langkah (1000), pohon turunan sebagai bukti (`--tree`), `text_sha256`. CLI `cstlr cfg derive <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]`; fixture `fixtures/grammar_campaign.cfg` (seed 1 HEADLINE → `digital terbaru`, seed 7 CAPTION → `kesehatan naik baca selengkapnya`).
- **Provenance KG (`cfg derive-kg`)**: `cstlr-cpm::provenance_facts` mencatat setiap turunan ke KG dengan subjek `text_sha256` dan predikat `cpm_text`, `cpm_start`, `cpm_seed`, `cpm_steps`, `cpm_leaves`, serta `cpm_node` per nonterminal DFS (`{idx}:{SYMBOL}:alt{n}:d{depth}`). CLI `cstlr cfg derive-kg <db.sqlite> <berkas.cfg> --source <s> --time <t> [opsi derive]` → `CFG_KG facts=N added=X existed=Y` (transaksional, idempoten; CAPTION seed 7 → 10 fakta, HEADLINE seed 1 → 8 fakta).
- **Sintesis AV prosedural (`cstlr-cpm::av` + `av synth`)**: aritmetika integer penuh (byte-identik lintas platform) — osilator kotak + amplop ADSR integer, token → frekuensi pentatonik via `sha256_hex(token) % 8`, PCM 16-bit mono (default 8000 Hz, 200 ms/token), encoder WAV RIFF 44 byte. CLI `cstlr av synth <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.wav>] [--sample-rate <n>] [--token-ms <n>]` → `AV_SYNTH tokens=N samples=S rate=R token_ms=M duration_ms=D wav_sha256=<hash>` (+ `AV_WRITTEN path=<f> bytes=B`); CAPTION seed 7 → 4 token, 6400 sampel, 800 ms, WAV 12844 byte, sha256 `63bf740849e72637ea01455ed3f1ed03091e730e18f2f5ba7c5c863f77b7b24c`.
- **Integrasi KG→TLR (`cstlr-tlr::kg_io` + `tlr kg-load`/`analyze-kg`)**: input TLR disimpan sebagai fakta KG `tlr_sample` (`{window};{source};{count};{total}`) dan `tlr_text` (token dijoin spasi); `cstlr tlr kg-load <berkas.tsv> <db.sqlite> --source <s> --time <t>` → `TLR_KG_LOAD facts=45 added=45 existed=0` (fixture `tlr_sample.tsv`, idempoten); `cstlr tlr analyze-kg <db.sqlite> [opsi ambang]` → JSON kanonik byte-identik dengan `tlr analyze`; KG kosong/objek rusak → `TLR_KG_INVALID:` exit 2.
- **Tes**: 63 unit test workspace (`cstlr-core` 13, `cstlr-tlr` 21, `cstlr-datalog` 5, `cstlr-cs` 5, `cstlr-cpm` 12, `cstlr` 18, dll.) + 175 cek acceptance CLI; determinisme lintas-run untuk `trace`, `tlr`, `datalog`, `cs solve`, `cfg derive`, `cfg derive-kg` (+ JSONL), `av synth` (WAV + ringkasan), `tlr kg-load`/`analyze-kg` diverifikasi `cmp` di `scripts/verify.sh` (`DETERMINISME_OK ... cfgkg=4c4fad78… av=63bf7408… tlrkg=39b37d79…`).
- **Perbaikan OPE-14**: flake SIGPIPE `printf '%s' "$X" | grep -qF` di `tests/accept.sh` (baris 29/159/385) diganti here-string `grep -qF -- "$needle" <<<"$haystack"`; acceptance 10x berturut-turut 10/10 lulus (sebelumnya 6/60 gagal).
- **Rilis biner**: workflow `release-binaries.yml` membangun arsip Linux (`cstlr`) dan Windows (`cstlr.exe` + `sqlite3.dll`) beserta `.sha256`, dengan smoke arsip yang kini juga menjalankan `cs solve`, `cfg derive`, `cfg derive-kg`, `av synth`, `tlr kg-load`, `tlr analyze-kg` dari biner arsip.

## Verifikasi

- `bash scripts/verify.sh`: VERIFIKASI LULUS (CSTLR-CPM v0.3.0; build release `--locked`, 63 unit test workspace, 175 acceptance lulus / 0 gagal, `DETERMINISME_OK`, `LTC_GATE_CLI_OK`).
- `bash tests/accept.sh target/release/cstlr` diulang 10x: 10/10 `RINGKASAN: 175 lulus, 0 gagal`.
- `python3 scripts/ltc_gate.py`: OK (profil red-bean, freepi dilarang).
- CI GitHub Actions: `verify` success, `ltc-acceptance` success.
- GitHub Release `v0.3.0` (tag di main `646d693`): `release-binaries` run 53114325984 **success** → 4 aset: `cstlr-v0.3.0-linux-x86_64.tar.gz` (452.264 B) + `.sha256`, `cstlr-v0.3.0-windows-x86_64.zip` (983.811 B) + `.sha256`.
- Unduh ke direktori bersih + `sha256sum -c` kedua sidecar: **OK**. Ekstrak: Linux `cstlr` 954.184 B; Windows `cstlr.exe` 793.600 B PE32+ x86-64 + `sqlite3.dll` 1.149.440 B + `fixtures/` (9 berkas) + README + LICENSE (README/LICENSE ber-CRLF, isi identik dengan repo).
- Smoke dari biner arsip Linux (di direktori arsip): `version` → `cstlr 0.3.0`; `trace-demo` → 6 baris; `datalog fixtures/datalog_sample.dl` → `DATALOG_OK facts=26 derived=19 strata=2`; `tlr analyze fixtures/tlr_sample.tsv` → 3 baris; `cs solve fixtures/csp_campaign.csp` → `CS_OPTIMAL objective=20 nodes=89 backtracks=88`; `cs solve fixtures/csp_unsat.csp` → `CS_UNSAT core=c1,c2 nodes=1 backtracks=0`; `cfg derive --start CAPTION --seed 7` → `CFG_TEXT kesehatan naik baca selengkapnya`; `cfg derive-kg` → `CFG_KG facts=10 added=10 existed=0`; `av synth --out smoke.wav` → `AV_SYNTH tokens=4 samples=6400 rate=8000 token_ms=200 duration_ms=800 wav_sha256=63bf740849e72637ea01455ed3f1ed03091e730e18f2f5ba7c5c863f77b7b24c` (`AV_WRITTEN bytes=12844`); `tlr kg-load` → `TLR_KG_LOAD facts=45 added=45 existed=0`; `tlr analyze-kg` → 3 baris sha256 `39b37d79d301a40999e90fd652f25c28dabf71d70c6cb6ba7c840999d4fd0913` (sama dengan `tlr analyze` dan `DETERMINISME_OK`).

## Catatan

- Rilis biner membutuhkan `libsqlite3` sistem di Linux (Ubuntu: `libsqlite3-dev`); arsip Windows menyertakan `sqlite3.dll`.
- Tidak mengubah arsitektur `red-bean-1` maupun `red-bean-3` (aditif); LTC gate wajib; freepi dilarang permanen untuk klaster red-bean.
