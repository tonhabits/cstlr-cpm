# Benchmark Deterministik CSTLR-CPM v1

Tanggal: 2027-01-01
Skrip: `scripts/benchmark_cstlr.sh [path-ke-binary]` (dijalankan juga oleh `scripts/verify.sh`)

## Prinsip

Benchmark ini **deterministik**: setiap tugas memiliki keluaran kunci yang harus sama persis di setiap run dan lintas platform — bukan klaim waktu. Ukuran kerja solver/bukti adalah angka yang dapat direproduksi (`nodes`, `backtracks`, `steps`, `leaves`, `facts`, `sha256`); waktu dinding hanya informasional dan bergantung mesin.

## Tugas (12 tugas, 16 assertion)

| # | Tugas | Perintah | Keluaran kunci deterministik |
|---|---|---|---|
| 1 | CSP kampanye | `cstlr cs solve fixtures/csp_campaign.csp` | `CS_OPTIMAL objective=20 nodes=89 backtracks=88` |
| 2 | CSP benchmark (6 var, 7 constraint, 4 slot) | `cstlr cs solve fixtures/csp_bench.csp` | `CS_OPTIMAL objective=30 nodes=314 backtracks=313`; `a = 3` |
| 3 | CSP unsat core | `cstlr cs solve fixtures/csp_unsat.csp` | `CS_UNSAT core=c1,c2 nodes=1 backtracks=0` |
| 4 | Datalog sample | `cstlr datalog fixtures/datalog_sample.dl` | `DATALOG_OK facts=26 derived=19 strata=2` |
| 5 | CFG derive | `cstlr cfg derive fixtures/grammar_campaign.cfg --start CAPTION --seed 7` | `CFG_DERIVED steps=5 leaves=4 seed=7 start=CAPTION text_sha256=bd73b03c…fdce` |
| 6 | Provenance KG | `cstlr cfg derive-kg <db> fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --source cstlr-bench --time 2027-01-01T00:00:00Z` | `CFG_KG facts=10 added=10 existed=0` |
| 7 | Sintesis AV | `cstlr av synth fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out <wav>` | `AV_SYNTH tokens=4 samples=6400 rate=8000 token_ms=200 duration_ms=800 wav_sha256=63bf7408…b24c`; `AV_WRITTEN bytes=12844` |
| 8 | Muat input TLR ke KG | `cstlr tlr kg-load fixtures/tlr_sample.tsv <db> --source cstlr-bench --time 2027-01-01T00:00:00Z` | `TLR_KG_LOAD facts=45 added=45 existed=0` |
| 9 | Analisis TLR dari KG | `cstlr tlr analyze-kg <db>` | 3 baris JSON, sha256 `39b37d79d301a40999e90fd652f25c28dabf71d70c6cb6ba7c840999d4fd0913` |
| 10 | Round-trip JSONL | `cstlr tlr to-kg` → `jsonl export` → `jsonl import` | `JSONL_IMPORT facts=18 added=18 existed=0` |
| 11 | CFG ber-grounding KG | `cstlr cfg derive-grounded <db> fixtures/grammar_campaign.cfg --start CAPTION --seed 7` (db diimpor `fixtures/grounding_facts.txt`) | `CFG_GROUNDED facts=13 terminals=14 alternatives=14`; `text_sha256=bd73b03c…fdce` |
| 12 | Grafis prosedural | `cstlr av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out <pgm>` | `AV_FRAME width=64 height=64 pixels=4096 cell=8 seed=7 noise_seed=13651448669608277975 … pgm_sha256=0d2ca968…f64a`; `AV_WRITTEN bytes=4109` |

Keluaran akhir skrip: `BENCH_RINGKASAN: 16 lulus, 0 gagal` dan `BENCH_OK tasks=12`.

## Fixture benchmark baru: `fixtures/csp_bench.csp`

Penjadwalan 6 konten ke 4 slot + anggaran: variabel `a b c d = 1..6`, `slot = 1..4`, `budget = 1..10`; constraint `neq a b`, `neq b c`, `neq c d`, `lt a slot`, `le slot budget`, `lin a + b + c + d <= 14`, `lin 2 * slot + budget >= 9`; objective `max 3*a + 2*b + c + d + slot`. Solusi optimal leksikografis terkecil: `a=3 b=6 budget=4 c=1 d=4 slot=4`, objective 30, 314 node, 313 backtrack.

## Waktu dinding kasar (mesin pengembangan ini, 1 run, informasional)

| Tugas | Waktu |
|---|---|
| `cs solve csp_campaign` | ~2 ms |
| `cs solve csp_bench` | ~23 ms |
| `datalog sample` | ~176 ms |
| `cfg derive` | ~4 ms |
| `av synth` | ~1 ms |
| `benchmark_cstlr.sh` total (12 tugas, termasuk start proses) | ~1 dtk |

## Interpretasi

- Semua angka bukti (nodes/backtracks/steps/leaves/facts/sha256) stabil dan diuji ulang oleh `scripts/verify.sh` di setiap push; perubahan angka berarti perubahan algoritma dan harus disertai pembaruan benchmark ini.
- Benchmark tidak memakai jam, RNG, atau jaringan; hash `sha256` mengikat setiap keluaran.
