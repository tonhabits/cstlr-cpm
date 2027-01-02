# QUALITY — CSTLR-CPM (produk utama: mesin deterministik nol-LLM untuk klaster red-bean)

Checklist pengalaman inti yang dirasakan user/pengembang saat memakai CSTLR-CPM, plus standar
pembanding dari riset domain. Setiap siklus menutup ≥1 item material dengan bukti (tes/benchmark/
screenshot/GIF). Status: `[x]` selesai + bukti, `[ ]` belum.

## Pengalaman inti

| # | Item | Status | Bukti |
| --- | --- | --- | --- |
| Q1 | Satu biner `cstlr` std-only tanpa crate eksternal; build tanpa jaringan | [x] | `cargo build --release --locked`; `Cargo.toml` tanpa dependensi eksternal; KG via FFI `libsqlite3` sistem |
| Q2 | Proof trace berantai SHA-256 byte-identik lintas-run | [x] | `cstlr trace-demo`, unit test SHA-256 vs vektor NIST; `scripts/verify.sh` determinisme `DETERMINISME_OK` |
| Q3 | Knowledge graph SQLite: import/export JSONL, query, hitung, roundtrip deterministik | [x] | `kg import`, `jsonl export`, `kg query`, `kg count`; `JSONL_EXPORT` + `cmp` di benchmark realdata |
| Q4 | Integritas KG dapat diverifikasi & tamper terdeteksi | [x] | `cstlr kg verify` → `KG_VERIFY_OK facts=N`; tamper → `KG_VERIFY_FAIL facts=N tampered=M` exit 1; 8 cek acceptance + 1 unit test |
| Q5 | Validasi sinyal tren TLR (Kleinberg burst, z-score lintas sumber, Shannon entropy + TTR anti-slop) | [x] | `cstlr tlr analyze`, `tlr to-kg`, `tlr kg-load`, `tlr analyze-kg`; acceptance test |
| Q6 | Datalog semi-naive + negasi terstratifikasi deterministik | [x] | `cstlr datalog`; unit test + acceptance; `fixtures/datalog_*.dl` |
| Q7 | CSP domain-hingga: branch-and-bound + minimal unsat core | [x] | `cstlr cs solve`; `fixtures/csp_*.csp`; benchmark deterministik 12 tugas/16 assertion (`BENCH_OK tasks=12`) |
| Q8 | CFG ber-seed + pohon turunan + grounding KG + sintesis AV prosedural (frame PGM, audio) | [x] | `cfg derive`, `cfg derive-grounded`, `av synth`, `av frame`; `AV_FRAME` sha256 deterministik; unit test |
| Q9 | HTTP lokal std-only (`/health`, `/kg/count`, `/kg/query`, `/tlr/analyze`) | [x] | `cstlr serve`; smoke arsip v0.6.0 (`SERVE_LISTEN`, `/health` 200, `/tlr/analyze`, `SERVE_DONE requests=3`) |
| Q10 | Real-world test berdata nyata + benchmark yang bisa dijalankan ulang | [x] | `scripts/benchmark_realdata.sh` (World Bank `IT.NET.BBND.P2`, 50 fakta, `REALDATA_OK facts=50`, 12/12) + `scripts/benchmark_realdata_internet.sh` (World Bank `IT.NET.USER.ZS`, 50 fakta, `REALDATA2_OK facts=50`, 12/12) + `scripts/benchmark_realdata_agriland.sh` (World Bank `AG.LND.AGRI.ZS`, 50 fakta, `REALDATA3_OK facts=50`, 12/12) + `scripts/benchmark_realdata_birthrate.sh` (World Bank `SP.DYN.CBRT.IN`, 50 fakta, `REALDATA4_OK facts=50`, 12/12); `docs/BENCHMARK_REALDATA_V1.md`, `BENCHMARK_REALDATA2_V1.md`, `BENCHMARK_REALDATA3_V1.md`, `BENCHMARK_REALDATA4_V1.md` |
| Q11 | Dapat dipahami sekali lihat: screenshot CLI/HTTP, animasi prosedural, klip audiovisual | [x] | `docs/assets/{screenshot-cli.png,screenshot-kg-serve.png,demo.gif,demo.webm}` + `scripts/make_visual_assets.sh`; README **Demo visual** |
| Q12 | Riset domain nyata tercatat dan memandu fitur | [x] | `docs/INSIGHTS.md` (sumber nyata: World Bank API, SQLite PRAGMA, W3C PROV-O) |
| Q13 | Version manager/launcher + ikon aplikasi (.png/.ico) di README & aset rilis | [x] | `scripts/cstlr-manager.sh` (install/use/switch/reinstall/remove/run/doctor, SHA256 + data aman) + `docs/VERSION_MANAGER.md`; `docs/assets/logo.{png,ico}` via `scripts/make_logo.py`; `packaging/cstlr.desktop`; workflow menyalin `cstlr-manager`, desktop, `share/icons/cstlr.{png,ico}`; acceptance test |
| Q14 | Sidik KG deterministik (`kg digest`) untuk verifikasi lintas sumber tanpa bergantung urutan penyisipan | [x] | `cstlr kg digest <db> [--expect <sha256>]` → `KG_DIGEST sha256=… facts=N`, `KG_DIGEST_COCOK`/`KG_DIGEST_BEDA`; unit test urutan-independen + tamper + KG kosong; `scripts/benchmark_digest.sh` 11 assertion (`DIGEST_BENCH_OK checks=11`); `tests/accept.sh` 285 cek; `scripts/verify.sh`; `docs/INSIGHTS.md` siklus 4 |

## Standar pembanding (riset domain)

- **Determinisme dapat diuji ulang**: setiap keluaran punya hash SHA-256 yang bisa dibandingkan
  lintas-run dan lintas-biner (arsip rilis Linux/Windows).
- **Provenans**: setiap fakta KG menyimpan `evidence_hash` yang dihitung ulang saat `kg verify`
  (selaras semangat PROV-O: asal-usul data dapat dilacak dan dipertukarkan).
- **Kejujuran batas**: fixture data nyata disalin apa adanya dari API World Bank (1–2 desimal,
  `lastupdated` dicatat), bukan angka sintetis; label FAKTA vs SIMULASI dibedakan di docs.
- **Std-only & tanpa jaringan pada jalur komputasi**: tidak ada jam dinding, RNG, atau panggilan
  jaringan di jalur keputusan; HTTP server hanya loopback.

## Siklus berikut (kandidat item material)

1. ~~Rilis v0.8.0 yang menyertakan `cstlr-manager`, ikon, `.desktop`, dan `docs/QUALITY.md`/`docs/INSIGHTS.md` di arsip rilis.~~ (selesai v0.8.0)
2. ~~Indikator World Bank ketiga (`AG.LND.AGRI.ZS` lahan pertanian 2 desimal) sebagai benchmark realdata #3.~~ (selesai: `scripts/benchmark_realdata_agriland.sh`, `REALDATA3_OK facts=50`, 12/12, T/A cek acceptance baru)
3. ~~Indikator World Bank keempat (`SP.DYN.CBRT.IN` tingkat kelahiran kasar 1 desimal) sebagai benchmark realdata #4.~~ (selesai: `scripts/benchmark_realdata_birthrate.sh`, `REALDATA4_OK facts=50`, 12/12, 8 cek acceptance baru total 276)
4. ~~Sidik KG deterministik `cstlr kg digest <db> [--expect <sha256>]` + benchmark 11 assertion.~~ (selesai: Sprint 8, `DIGEST_BENCH_OK checks=11`, acceptance 285 cek)
5. Siklus INSIGHTS berikutnya — riset pemakaian nyata + item material pengalaman inti berikutnya; kumpulkan 2–3 item untuk rilis v0.9.0 (kini realdata #3 + realdata #4 + `kg digest` = 3 item).
