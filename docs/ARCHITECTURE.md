# Arsitektur CSTLR-CPM (Sprint 0–1, Sprint 2 CSP + CFG + provenance KG + sintesis AV + KG→TLR)

CSTLR-CPM adalah lapisan deterministik nol-LLM untuk klaster red-bean. Sprint 0 membangun fondasi yang dapat diverifikasi ulang: bukti langkah (proof trace), penyimpanan fakta (knowledge graph), dan validasi sinyal tren (TLR). Tidak ada perubahan pada arsitektur `red-bean-1` atau `red-bean-3`.

## Peta crate

| Crate | Tanggung jawab | Dependensi |
|---|---|---|
| `cstlr-core` | SHA-256, proof-trace hash chain, KG SQLite (FFI) | std + `libsqlite3` sistem |
| `cstlr-tlr` | Kleinberg burst, z-score lintas sumber, Shannon entropy + TTR anti-slop, pipeline `analyze` | `cstlr-core` |
| `cstlr-datalog` | Datalog semi-naive + negasi terstratifikasi (std-only, deterministik) | std |
| `cstlr-cs` | CSP domain-hingga: branch-and-bound + minimal unsat core (std-only, deterministik) | std |
| `cstlr-cpm` | CFG engine deterministik ber-seed + pohon turunan + provenance KG + sintesis AV prosedural (std-only) | `cstlr-core` (sha256, kg) |
| `cstlr` | CLI tunggal | `cstlr-core`, `cstlr-tlr`, `cstlr-datalog`, `cstlr-cs`, `cstlr-cpm` |

## 1. SHA-256 (`cstlr-core::sha256`)

Implementasi murni Rust tanpa crate eksternal, diuji terhadap vektor NIST (string kosong, `abc`, dua blok, satu juta `a`). API: `sha256`, `sha256_hex`, `sha256_file`.

## 2. Proof trace (`cstlr-core::trace`)

Setiap langkah adalah record JSONL kanonik dengan urutan field tetap:

```json
{"seq":0,"kind":"input","payload":"...","prev_hash":"<64 nol>","hash":"<sha256>"}
```

Rumus hash:

```
hash = sha256_hex(seq + "\n" + kind + "\n" + payload + "\n" + prev_hash + "\n")
```

- `seq` mulai dari 0 dan harus berurutan.
- Record pertama memakai `prev_hash` = 64 karakter `0` (genesis).
- String di-escape kanonik (`\"`, `\\`, `\n`, `\r`, `\t`, `\u00XX` untuk kontrol < 0x20).
- `verify_jsonl` memeriksa: newline akhir, baris kosong, urutan field, hex lowercase, `seq`, `prev_hash`, dan recomputasi `hash`. Pelanggaran menghasilkan `TRACE_INVALID: baris N: ...`.
- `verify-trace --head <hash>` menambatkan head yang diharapkan sehingga pemotongan ekor rantai terdeteksi.

`trace-demo` membangun rantai 6 langkah deterministik (input, rule, evidence, zscore, synthesis, verdict) yang dipakai acceptance test.

## 3. Knowledge graph SQLite (`cstlr-core::kg`)

Akses SQLite lewat FFI `#[link(name = "sqlite3")]` (tanpa crate). Skema:

```sql
CREATE TABLE IF NOT EXISTS facts (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  subject TEXT NOT NULL,
  predicate TEXT NOT NULL,
  object TEXT NOT NULL,
  source TEXT NOT NULL,
  time TEXT NOT NULL,
  evidence_hash TEXT NOT NULL,
  UNIQUE(subject, predicate, object, source, time)
);
```

- `evidence_hash = sha256_hex(subject + 0x1f + predicate + 0x1f + object + 0x1f + source + 0x1f + time)`.
- `add_fact` memakai `INSERT OR IGNORE`; duplikat mengembalikan `false` (`FACT_EXISTS`).
- `import_facts` berjalan dalam transaksi `BEGIN IMMEDIATE ... COMMIT` dengan rollback bila ada galat.
- `query` memfilter opsional `subject`/`predicate` dan mengurutkan berdasarkan `id`.
- Field menolak karakter `|`, newline, `\r`, dan `0x1f` agar format baris kanonik tidak ambigu.

Format berkas fakta: `subject | predicate | object | source | time` (baris `#` dan kosong dilewati).

## 4. Validasi tren (`cstlr-tlr`)

### 4.1 Kleinberg 2-state burst (`kleinberg.rs`)

Dua state (0 = laju dasar `lambda0`, 1 = burst `lambda1`), emisi Poisson:

```
cost(count | lambda) = sigma * (ln(count!) + lambda - count * ln(lambda))
```

Viterbi deterministik atas biaya: transisi antar-state dikenai `gamma`, state awal 0 (memulai di state 1 membayar `gamma`), tie-break memilih tetap/state 0. Keluaran: vektor level 0/1 per jendela. Default `lambda0=2`, `lambda1=8`, `gamma=1`, `sigma=1`.

### 4.2 Z-score lintas sumber (`zscore.rs`)

Untuk tiap jendela, tiap sumber independen `i` punya `rate_i = count_i / total_i` (total > 0, `count <= total`, nama sumber unik dalam satu jendela):

```
mean = (1/n) * sum(rate_i)
std  = sqrt((1/n) * sum((rate_i - mean)^2))   # sigma populasi
z_i  = (rate_i - mean) / std                   # 0 bila std == 0
```

Sumber dinyatakan di atas ambang bila `z_i >= z_min`; jendela tervalidasi bila minimal `k` sumber independen di atas ambang. Catatan kalibrasi: untuk `n` sumber dengan sigma populasi, `max(z) <= sqrt(n-1)`, sehingga ambang default `z_min=0.5`, `k=2` (butuh minimal 3 sumber). Nilai dapat diubah lewat opsi CLI.

### 4.3 Anti-slop (`antislop.rs`)

Aturan teks sintesis (default `min_tokens=8`, `min_ttr=0.35`, `min_entropy=2.0` bit):

- panjang minimum token,
- type-token ratio `unique / total`,
- Shannon entropy `H = -sum(p * log2 p)` atas distribusi token.

Penolakan mencantumkan alasan deterministik (`terlalu pendek`, `ttr rendah`, `entropi rendah`).

### 4.4 Pipeline `analyze`

1. Parse TSV: baris `W | window | keyword | source | count | total` dan `T | keyword | token...`; keyword diurutkan alfabetis.
2. Kelompokkan sampel per jendela; hitung z-score; tandai jendela tervalidasi (`>= k` sumber) dan kumpulkan sumber di atas ambang.
3. Agregasi `count` per jendela (dibulatkan ke bilangan bulat) lalu jalankan Kleinberg burst.
4. Jalankan anti-slop atas token keyword.
5. `accepted = validated && anti_slop.accepted`.
6. `evidence_hash = sha256_hex` atas kanonik: `keyword=...`, baris sampel terurut `w=...|s=...|c=<hex bits>|t=<hex bits>`, dan `tokens=...`.
7. Keluaran satu baris JSON kanonik per keyword dengan urutan field tetap; angka dibulatkan 4 desimal.

## 5. Kontrak CLI

| Perintah | Keluaran sukses |
|---|---|
| `version` | `cstlr 0.8.0` |
| `hash <teks>` | hex SHA-256 |
| `hash-file <berkas>` | hex SHA-256 |
| `trace-demo [--out <f>]` | JSONL atau `TRACE_WRITTEN steps=N head=<hash> path=<f>` |
| `verify-trace <f> [--head <h>]` | `TRACE_OK steps=N head=<hash>` |
| `kg init <db>` | `KG_OK db=<path> schema=1 facts=N` |
| `kg add ...` | `FACT_ADDED <baris>` / `FACT_EXISTS <baris>` |
| `kg import <db> <f>` | `KG_IMPORT added=N existed=M` |
| `kg query <db> [opsi]` | baris fakta + `KG_QUERY rows=N` |
| `kg count <db>` | `KG_COUNT n=N` |
| `kg verify <db>` | `KG_VERIFY_OK facts=N` atau baris `KG_TAMPERED subject=… predicate=… object=… stored=<hash> expected=<hash>` + `KG_VERIFY_FAIL facts=N tampered=M` (exit 1) |
| `tlr analyze <f.tsv> [opsi]` | JSON kanonik per keyword |
| `tlr to-kg <f.tsv> <db> --source <s> --time <t> [opsi]` | `TLR_KG facts=N added=X existed=Y` |
| `datalog <program.dl> [--derived]` | fakta `pred(a, b).` + `DATALOG_OK facts=N derived=M strata=K` |
| `jsonl export <db> [--out <f>] [--subject <s>] [--predicate <p>]` | JSONL kanonik + `JSONL_EXPORT facts=N [path=<f>]` |
| `jsonl import <db> <f> [--format cstlr\|rb1\|rb3] [--source <s>] [--time <t>]` | `JSONL_IMPORT facts=N added=X existed=Y` |
| `cs solve <berkas.csp>` | penugasan `nama = nilai` + `CS_OPTIMAL objective=N nodes=X backtracks=Y` / `CS_SAT ...` / `CS_UNSAT core=c1,c2 ...` |
| `cfg derive <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]` | `CFG_TEXT <teks>` + `CFG_DERIVED steps=N leaves=M seed=S start=SYM text_sha256=<hash>` (+ pohon turunan bila `--tree`) |
| `cfg derive-kg <db.sqlite> <berkas.cfg> --source <s> --time <t> [opsi derive]` | baris `cfg derive` (+ pohon bila `--tree`) + `CFG_KG facts=N added=X existed=Y` |
| `cfg derive-grounded <db.sqlite> <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]` | baris `cfg derive` (+ pohon bila `--tree`) + `CFG_GROUNDED facts=F terminals=T alternatives=A` |
| `av synth <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.wav>] [--sample-rate <n>] [--token-ms <n>] [--max-depth <n>] [--max-steps <n>]` | `AV_TEXT <teks>` + `AV_SYNTH tokens=N samples=S rate=R token_ms=M duration_ms=D wav_sha256=<hash>` (+ `AV_WRITTEN path=<f> bytes=B`) |
| `av frame <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.pgm>] [--width <n>] [--height <n>] [--cell <n>] [--max-depth <n>] [--max-steps <n>]` | `AV_FRAME width=W height=H pixels=P cell=C seed=S noise_seed=N text_sha256=<hash> pgm_sha256=<hash>` (+ `AV_WRITTEN path=<f> bytes=B`) |
| `tlr kg-load <berkas.tsv> <db.sqlite> --source <s> --time <t>` | `TLR_KG_LOAD facts=N added=X existed=Y` |
| `tlr analyze-kg <db.sqlite> [opsi ambang]` | JSON kanonik `TrendResult` per keyword (identik dengan `tlr analyze <berkas.tsv>`) |
| `serve <db.sqlite> [--bind <addr:port>] [--max-requests <n>]` | `SERVE_LISTEN addr=<ip:port> db=<path>`, log `SERVE_REQ <status> <request line>`, `SERVE_DONE requests=N`; endpoint `GET /health`, `/kg/count`, `/kg/query?subject=&predicate=`, `/tlr/analyze` |

Kode keluar: 0 sukses, 1 galat runtime/verifikasi, 2 galat pemakaian. Galat runtime ke stderr dengan prefiks `CSTLR ERROR:` (atau `TRACE_INVALID:` untuk verifikasi trace).

## 6. Determinisme & keamanan

- Tanpa jam, RNG, jaringan, atau filesystem di luar berkas yang disebut eksplisit.
- Semua koleksi keluaran diurutkan (BTreeMap/BTreeSet atau sort eksplisit).
- Tidak ada secret dalam repo; LTC gate wajib sebelum commit; `freepi` dilarang permanen untuk klaster red-bean.

## 7. Roadmap singkat

- Sprint 0 (selesai, v0.1.0): fondasi core, TLR, CLI, tes deterministik, LTC gate + CI.
- Sprint 1 (selesai, v0.2.0): Datalog semi-naive + negasi terstratifikasi, aturan TLR → KG, jembatan JSONL red-bean-1/red-bean-3, 43 unit test + 92 cek acceptance, rilis biner Linux/Windows.
- Sprint 2 (selesai, v0.3.0): CSP solver deterministik (`cstlr-cs`) + CPM CFG engine deterministik ber-seed (`cstlr-cpm`) + integrasi KG→CFG provenance (`cfg derive-kg`) + sintesis AV prosedural (`av synth`) + integrasi KG→TLR (`tlr kg-load`/`analyze-kg`), 63 unit test + 175 cek acceptance, rilis biner Linux/Windows.
- Sprint 3 (selesai, v0.4.0): HTTP lokal `cstlr serve` (`/health`, `/kg/count`, `/kg/query`, `/tlr/analyze`) + benchmark deterministik `scripts/benchmark_cstlr.sh` (10 tugas / 12 assertion) + `fixtures/csp_bench.csp`, 66 unit test + 194 cek acceptance, rilis biner Linux/Windows.
- Sprint 4 (selesai, v0.5.0): CFG ber-grounding KG (`cfg derive-grounded`) + grafis prosedural (`av frame`) + benchmark 12 tugas / 16 assertion, 72 unit test + 221 cek acceptance, rilis biner Linux/Windows.
- Sprint 6 (selesai, v0.7.0): benchmark data nyata kedua World Bank `IT.NET.USER.ZS` (`scripts/benchmark_realdata_internet.sh` + `fixtures/worldbank_internet_users_2019_2023_2dp.txt`, 12 assertion) di `scripts/verify.sh` + acceptance test; `kg verify` pada hasil round-trip JSONL ditambahkan ke kedua benchmark realdata.
- Sprint 7 (realdata #3, main): benchmark data nyata ketiga World Bank `AG.LND.AGRI.ZS` (`scripts/benchmark_realdata_agriland.sh` + `fixtures/worldbank_agri_land_2019_2023_2dp.txt`, 12 assertion) di `scripts/verify.sh` + acceptance test.
- Sprint 8 (realdata #4, main): benchmark data nyata keempat World Bank `SP.DYN.CBRT.IN` (`scripts/benchmark_realdata_birthrate.sh` + `fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt`, 12 assertion) di `scripts/verify.sh` + acceptance test (276 cek).
- Sprint 8 (`kg digest`, main): sidik SHA-256 KG deterministik (`cstlr kg digest <db> [--expect <sha256>]`) + `scripts/benchmark_digest.sh` (11 assertion) di `scripts/verify.sh` + acceptance test (285 cek).
- Sprint 5 (selesai, v0.6.0): benchmark data nyata World Bank `IT.NET.BBND.P2` (`scripts/benchmark_realdata.sh` + `fixtures/worldbank_broadband_2019_2023_2dp.txt`) + verifikasi integritas KG (`kg verify`), 73 unit test + 229 cek acceptance + benchmark 12 tugas/16 assertion + real-data 12 assertion, rilis biner Linux/Windows.

## 8. Datalog (`cstlr-datalog`)

Evaluator Datalog deterministik std-only untuk aturan turunan di atas fakta KG.

- **Sintaks**: fakta `p(a, b).` dan aturan `head(X, Y) :- body1(X, Z), body2(Z, Y), not body3(X).`; komentar `%` atau `#` sampai akhir baris; predikat huruf kecil, variabel huruf besar (`X`, `_` wildcard anonim), konstanta huruf kecil/angka (termasuk bilangan bulat negatif). Arity predikat harus konsisten; fakta tidak boleh memuat variabel.
- **Keamanan (range restriction)**: setiap variabel di head dan di literal negasi harus terikat oleh minimal satu literal positif di body; `_` tidak boleh di head.
- **Stratifikasi**: graf dependensi predikat (edge head → predikat body, bobot 1 untuk `not`) di-relaksasi hingga tetap; bila ada siklus negasi (program tidak terstratifikasi) evaluasi ditolak dengan `DATALOG_INVALID: program tidak terstratifikasi: siklus negasi pada predikat ...` (exit 2).
- **Semi-naive**: setiap strata dievaluasi berurutan; putaran awal mengevaluasi semua aturan strata terhadap relasi yang ada, lalu iterasi memakai delta fakta baru per predikat strata (varian join dengan satu literal delta) sampai delta kosong. Negasi diperiksa terhadap strata lebih rendah yang sudah final. Relasi dan keluaran diurutkan (`BTreeMap`/`BTreeSet`) sehingga byte-identik lintas-run.
- **Keluaran CLI**: `cstlr datalog <program.dl> [--derived]` mencetak fakta `pred(a, b).` terurut lalu baris ringkasan `DATALOG_OK facts=N derived=M strata=K`; `--derived` hanya mencetak fakta turunan baru (bukan fakta EDB).
- **Fixture**: `fixtures/datalog_sample.dl` (jangkauan graf + `root` + `unreachable` dengan negasi; 26 fakta, 19 turunan, 2 strata) dan `fixtures/datalog_unstratified.dl` (ditolak).

## 9. Aturan TLR → KG (`cstlr-tlr::to_kg`)

Setiap `TrendResult` dipetakan deterministik menjadi 6 fakta KG dengan `source` dan `time` dari pemanggil (divalidasi: tanpa `|`, newline, `\r`, `0x1f`, tidak kosong):

| Predikat | Objek |
|---|---|
| `trend_accepted` | `true` / `false` |
| `trend_validated` | `true` / `false` |
| `trend_burst` | string level burst (`0`/`1`, mis. `000001111000`) |
| `trend_max_z` | `{:.4}` dari `max_z` |
| `trend_sources` | sumber dipisah koma terurut, atau `-` bila kosong |
| `trend_evidence` | `evidence_hash` kanonik `TrendResult` |

CLI: `cstlr tlr to-kg <berkas.tsv> <db.sqlite> --source <s> --time <t> [opsi ambang]` menjalankan pipeline `analyze` yang sama lalu `Kg::import_facts` transaksional; ringkasan `TLR_KG facts=N added=X existed=Y`; impor ulang idempoten (`added=0`). Fixture `fixtures/tlr_sample.tsv` menghasilkan 18 fakta (3 keyword × 6 aturan).

## 10. Jembatan JSONL (`cstlr-core::jsonl` + CLI `jsonl`)

Ekspor/impor fakta KG sebagai JSONL kanonik; jembatan read-only dari red-bean-1/red-bean-3 (tidak ada penulisan balik ke repo lama).

- **Ekspor kanonik**: `cstlr jsonl export <db.sqlite> [--out <berkas.jsonl>] [--subject <s>] [--predicate <p>]` — satu objek per baris dengan urutan field tetap `subject`, `predicate`, `object`, `source`, `time`, `evidence_hash` (escape kanonik `json_escape`), terurut sesuai `kg query`; tanpa `--out` JSONL ke stdout dan ringkasan `JSONL_EXPORT facts=N` ke stderr; dengan `--out` ringkasan `JSONL_EXPORT facts=N path=<path>` ke stdout.
- **Impor kanonik**: `cstlr jsonl import <db.sqlite> <berkas.jsonl>` — wajib field `subject`/`predicate`/`object`/`source`/`time`, `evidence_hash` opsional tetapi bila ada harus cocok dengan hash hitungan ulang; field asing ditolak; baris kosong dilewati; impor transaksional idempoten → `JSONL_IMPORT facts=N added=X existed=Y`; galat `JSONL_INVALID: baris N: ...` (exit 2).
- **Format `rb1`**: baris `{"instruction":"...","numbers":"..."}` (fakta vault red-bean-1) → fakta KG `instruction | rb1_fact | numbers | <source> | <time>`; wajib `--source`/`--time`.
- **Format `rb3`**: baris `{"type":"fact","proposition":"..."}` → `proposition | rb3_fact | asserted | <source> | <time>`; baris `{"type":"rule","premises":"a,b","conclusion":"c"}` → `c | rb3_rule | a,b | <source> | <time>`; wajib `--source`/`--time`.
- **Fixture**: `fixtures/rb1_facts.jsonl` (3 fakta) dan `fixtures/rb3_knowledge.jsonl` (2 fakta + 1 aturan); round-trip `tlr to-kg` → `jsonl export` → `jsonl import` menghasilkan 18 fakta identik.

## 11. CSP solver (`cstlr-cs`)

Solver CSP domain-hingga deterministik std-only untuk merumuskan solusi/kampanye sebagai constraint (pengganti Z3/OR-Tools di lingkungan tanpa dependensi eksternal; semantik sama: variabel + domain + hard constraint + objective linier + bukti).

- **Format `.csp`** (baris `#` komentar):
  - `var NAME = a..b` (rentang inklusif) atau `var NAME = v1, v2, ...` (daftar bilangan bulat; diurutkan & diduplikasi).
  - `constraint eq|neq|lt|le|gt|ge X Y` — relasi biner atas nilai variabel.
  - `constraint forbid X V` — variabel `X` tidak boleh bernilai `V`.
  - `constraint lin TERMS <=|>=|== RHS` — ekspresi linier (`X`, `2 * X`, `+`, `-`) terhadap konstanta.
  - `objective max|min TERMS` — objective linier opsional.
  - Constraint diberi id berurutan `c1`, `c2`, ... sesuai urutan baris.
- **Solver**: propagasi sampai fixpoint — `forbid` membuang nilai, relasi biner melakukan arc-consistency atas pasangan domain, constraint linier memeriksa batas interval dan membuang nilai yang tidak punya dukungan; lalu backtracking deterministik (variabel urut deklarasi, nilai menaik) dengan branch-and-bound untuk objective linier (prune bila batas ≤ best untuk `max` / ≥ best untuk `min`, sehingga solusi optimal pertama adalah yang leksikografis terkecil). Tanpa jam, RNG, atau jaringan.
- **Minimal unsat core**: bila tidak ada solusi, deletion filter berurutan atas id constraint menghasilkan subset minimal yang tetap tidak layak (contoh `fixtures/csp_unsat.csp` → `core=c1,c2`).
- **Keluaran CLI**: `cstlr cs solve <berkas.csp>` mencetak `nama = nilai` terurut alfabetis lalu `CS_OPTIMAL objective=N nodes=X backtracks=Y` (dengan objective), `CS_SAT nodes=X backtracks=Y` (tanpa objective), atau `CS_UNSAT core=... nodes=X backtracks=Y`; exit 0 untuk hasil valid (termasuk UNSAT), exit 2 untuk format invalid (`CS_INVALID: ...`), exit 1 untuk berkas hilang.
- **Fixture**: `fixtures/csp_campaign.csp` (5 variabel, 5 constraint, objective max → `objective=20`, topik=3 format=1 kanal=3 jadwal=5 anggaran=1) dan `fixtures/csp_unsat.csp` (core minimal `c1,c2`).

## 12. CPM CFG engine (`cstlr-cpm`)

Engine grammar bebas-konteks deterministik std-only untuk produksi konten (headline, caption, CTA, skrip) dengan pohon turunan sebagai bukti.

- **Format `.cfg`**: satu aturan per baris `NONTERMINAL -> alt1 | alt2`; nonterminal `[A-Z_][A-Z0-9_]*` huruf besar (maks 64 karakter), terminal token huruf kecil/simbol dijoin satu spasi; komentar `#`. Validasi menolak aturan ganda, alternatif kosong, dan nonterminal tak terdefinisi.
- **Derivasi**: ekspansi kiri rekursif; setiap nonterminal memilih alternatif `SplitMix64(seed) % jumlah_alternatif` (urutan draw deterministik DFS kiri-ke-kanan). Batas kedalaman default 32 dan langkah default 1000 mencegah rekursi tak berujung (`CFG_INVALID`).
- **Bukti**: pohon turunan (setiap nonterminal mencatat indeks alternatif 1-based) dicetak dengan `--tree`; ringkasan `CFG_DERIVED steps=N leaves=M seed=S start=SYM text_sha256=<sha256 teks>` mengikat keluaran ke hash.
- **Keluaran CLI**: `cstlr cfg derive <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]`; start default = aturan pertama urut alfabetis; exit 0 sukses, exit 2 `CFG_INVALID`/pemakaian, exit 1 berkas hilang.
- **Fixture**: `fixtures/grammar_campaign.cfg` (headline + caption + CTA); seed 1 `--start HEADLINE` → `digital terbaru` (3 langkah, 2 daun), seed 7 `--start CAPTION` → `kesehatan naik baca selengkapnya` (5 langkah, 4 daun), seed 2 → `kesehatan naik`.
- **CFG ber-grounding KG (`cstlr-cpm::derive_grounded` + CLI `cfg derive-grounded`)**: konten CFG hanya boleh memakai token yang ada di KG ("tanpa klaim tanpa provenance"). Himpunan terminal diizinkan = token dari `subject` dan `object` semua fakta KG dipisah karakter non-alfanumerik (`kg_terminals`). Alternatif grammar dipruning ke fixed point (`grounded_alternatives`): alternatif sah bila semua terminalnya diizinkan dan semua nonterminalnya ber-grounding; derivasi memilih di antara alternatif sah dengan `SplitMix64(seed) % jumlah_alternatif_sah` sambil mencatat indeks alternatif asli (1-based) di pohon bukti. CLI `cstlr cfg derive-grounded <db.sqlite> <berkas.cfg> [--start <SYM>] [--seed <n>] [--max-depth <n>] [--max-steps <n>] [--tree]` → baris `cfg derive` + `CFG_GROUNDED facts=F terminals=T alternatives=A`; start tanpa turunan ber-grounding → `CFG_GROUNDED_INVALID: ...` (exit 2). Fixture `fixtures/grounding_facts.txt` (13 fakta kata) memulihkan seluruh 14 alternatif grammar kampanye sehingga keluaran identik dengan `cfg derive` biasa; KG terbatas (`beras`, `naik`) memaksa HEADLINE → `beras naik` (3 alternatif) dan CAPTION tidak layak (exit 2).
- **Provenance KG (`cstlr-cpm::provenance_facts` + CLI `cfg derive-kg`)**: setiap turunan dicatat ke knowledge graph dengan subjek `text_sha256` dan `source`/`time` dari pemanggil (divalidasi). Enam predikat: `cpm_text` (teks hasil), `cpm_start`, `cpm_seed`, `cpm_steps`, `cpm_leaves`, dan `cpm_node` per nonterminal dalam urutan DFS kiri-ke-kanan dengan objek `{idx}:{SYMBOL}:alt{n}:d{depth}` (`idx` 1-based, `alt` 1-based, `depth` akar = 0). `cstlr cfg derive-kg <db.sqlite> <berkas.cfg> --source <s> --time <t> [opsi derive]` mencetak keluaran `cfg derive` (+ pohon bila `--tree`) lalu `CFG_KG facts=N added=X existed=Y`; impor transaksional idempoten (`added=0` pada ulang). Fixture `fixtures/grammar_campaign.cfg`: CAPTION seed 7 → 10 fakta (5 ringkasan + 5 node), HEADLINE seed 1 → 8 fakta (5 + 3 node), dua turunan berbeda menghasilkan subjek berbeda sehingga bergabung menjadi 18 fakta.

## 13. Sintesis AV prosedural (`cstlr-cpm::av`)

Sintesis audio-visual prosedural deterministik std-only tanpa model generatif; aritmetika bilangan bulat penuh (tanpa floating point/libm) sehingga byte-identik lintas platform.

- **Pemetaan token → nada**: setiap terminal daun dipetakan ke frekuensi skala pentatonik `SCALE_HZ = [220, 262, 294, 330, 392, 440, 523, 587]` Hz dengan indeks `byte pertama sha256_hex(token) % 8`; token yang sama selalu berbunyi sama.
- **Osilator & amplop**: gelombang kotak integer (`phase` akumulator modulo `rate`, setengah periode positif); amplop ADSR integer per token (`attack = dur/8`, `decay = dur/8`, `sustain = dur/2` pada level 8400, `release = dur/4`, puncak 12000). Sampel 16-bit PCM mono little-endian, default 8000 Hz dan 200 ms per token (1600 sampel/token). Token di-sequensial tanpa tumpang tindih.
- **WAV**: header RIFF/WAVE PCM 44 byte standar + data; ringkasan `AV_SYNTH tokens=N samples=S rate=R token_ms=M duration_ms=D wav_sha256=<sha256 WAV>` mengikat keluaran ke hash.
- **Keluaran CLI**: `cstlr av synth <berkas.cfg> [--start <SYM>] [--seed <n>] [--out <berkas.wav>] [--sample-rate <n>] [--token-ms <n>] [--max-depth <n>] [--max-steps <n>]`; tanpa `--out` hanya ringkasan yang dicetak (tidak menulis berkas); `rate` 1..192000 dan `token-ms` 1..60000 (minimal 8 sampel/token); exit 0 sukses, exit 2 `CFG_INVALID`/opsi invalid, exit 1 berkas hilang.
- **Fixture**: `fixtures/grammar_campaign.cfg` CAPTION seed 7 → `kesehatan naik baca selengkapnya`, 4 token, 6400 sampel, 800 ms, WAV 12844 byte, `wav_sha256=63bf740849e72637ea01455ed3f1ed03091e730e18f2f5ba7c5c863f77b7b24c`; HEADLINE seed 1 → 2 token, 3200 sampel, 400 ms.
- **Grafis prosedural (`render_frame` + CLI `av frame`)**: value-noise integer dua oktave (lattice `mix64((gx<<32)^gy ^ seed) % 256`, interpolasi bilinear integer) dengan `noise_seed = u64(16 hex pertama text_sha256) XOR seed`; keluaran PGM biner `P5\n<W> <H>\n255\n` + piksel abu-abu `(3 * coarse + fine) / 4` (coarse cell `2*cell`, fine cell `cell`). Default 64×64, cell 8 → 4109 byte, `pgm_sha256=0d2ca968194444e66f98c801a2fb4ae82b776aa6392737c32135f02e7c76f64a` (CAPTION seed 7); 32×16 cell 4 → 512 piksel, `pgm_sha256=e16ab718a6c51a5012a280b062c101eef942e529a41f9b1fb2c2d903b1388946`. Dimensi 1..1024, cell 1..256; tanpa `--out` hanya ringkasan; exit 2 untuk opsi/dimensi invalid atau `CFG_INVALID`, exit 1 berkas hilang.

## 14. Integrasi KG → TLR (`cstlr-tlr::kg_io` + CLI `tlr kg-load` / `tlr analyze-kg`)

Input pipeline TLR (sampel jendela + token teks) dapat disimpan sebagai fakta KG ber-provenance lalu dianalisis ulang dari KG tanpa berkas TSV.

- **Predikat**: `tlr_sample` dengan subjek keyword dan objek `{window};{source};{count};{total}` (pemisah `;`, `count`/`total` format desimal terpendek Rust yang round-trip bit-identik ke f64; `source` sampel tidak boleh kosong/mengandung `;`/spasi); `tlr_text` dengan subjek keyword dan objek token dijoin satu spasi.
- **`cstlr tlr kg-load <berkas.tsv> <db.sqlite> --source <s> --time <t>`**: mem-parse TSV (validator sama dengan `tlr analyze`) lalu mengimpor fakta `tlr_sample`/`tlr_text` transaksional-idempoten → `TLR_KG_LOAD facts=N added=X existed=Y`. Fixture `fixtures/tlr_sample.tsv` → 45 fakta (42 sampel + 3 teks).
- **`cstlr tlr analyze-kg <db.sqlite> [opsi ambang]`**: membaca fakta `tlr_sample`/`tlr_text` dari KG, mengelompokkan per subjek (urut alfabetis), mengurutkan sampel per `(window, source)`, menjalankan pipeline `analyze` yang sama, dan mencetak JSON kanonik per keyword — byte-identik dengan `tlr analyze fixtures/tlr_sample.tsv` (termasuk dengan opsi `--k`, `--z-min`, dst.). KG kosong atau objek rusak → `TLR_KG_INVALID: ...` (exit 2); berkas hilang exit 1.
- **Fixture**: round-trip `tlr kg-load` → `tlr analyze-kg` pada `fixtures/tlr_sample.tsv` menghasilkan 3 baris JSON identik dengan `tlr analyze`; unit test `cstlr-tlr` (3 baru, total 63 unit workspace) dan 16 cek acceptance baru (total 175 cek).

## 15. HTTP lokal (`cstlr serve`)

Server HTTP/1.1 minimal std-only (`std::net::TcpListener`) untuk mengakses KG dan status secara lokal tanpa dependensi eksternal (tanpa axum/hyper).

- **Pemakaian**: `cstlr serve <db.sqlite> [--bind <addr:port>] [--max-requests <n>]`; default bind `127.0.0.1:8080`. Setelah bind, mencetak `SERVE_LISTEN addr=<ip:port> db=<path>` (port 0 → port ephemeral yang diberikan OS), lalu per koneksi `SERVE_REQ <status> <request line>` (atau `SERVE_REQ_ERR ...`), dan `SERVE_DONE requests=N` saat berhenti (`--max-requests` untuk pengujian/terminasi deterministik).
- **Endpoint (GET saja)**:
  - `/health` → `{"status":"ok","service":"cstlr","version":"0.8.0"}`.
  - `/kg/count` → `{"facts":N}`.
  - `/kg/query[?subject=<s>&predicate=<p>]` → `{"count":N,"facts":[{subject,predicate,object,source,time,evidence_hash},...]}` terurut sesuai `kg query`; parameter asing → 400 `{"error":"parameter tidak dikenal: ..."}`.
  - `/tlr/analyze` → membaca fakta `tlr_sample`/`tlr_text` dari KG (lihat §14), menjalankan pipeline `analyze` dengan `AnalyzeParams::default()`, dan mengembalikan `{"count":N,"results":[<TrendResult kanonik>,...]}` (subjek urut alfabetis, sama dengan `tlr analyze-kg`); parameter asing → 400; KG kosong → `{"count":0,"results":[]}`.
  - Path lain → 404 `{"error":"not found"}`; method selain GET pada path dikenal → 405 `{"error":"method not allowed"}`.
- **Protokol**: membaca request line (`METHOD TARGET VERSION`) hingga `\r\n\r\n` (maks 8192 byte), membalas `HTTP/1.1 <status> <reason>`, `Content-Type: application/json`, `Content-Length`, `Connection: close`; `HEAD` mengirim header tanpa body; request line rusak → 400. Tanpa jam/RNG; respons deterministik untuk state KG yang sama.
- **Kesalahan CLI**: tanpa `<db.sqlite>` atau `--max-requests 0` → exit 2; bind gagal / KG gagal → exit 1.
- **Tes**: 3 unit test `cstlr` (`parse_request_line`, error, routing) + 19 cek acceptance untuk `serve` (15 dasar + 4 `/tlr/analyze`; total 194 cek) yang menjalankan server ephemeral (`--max-requests 7`) dan mengirim request via `/dev/tcp`.

## 16. Benchmark deterministik (`scripts/benchmark_cstlr.sh`)

Benchmark tetap 12 tugas / 16 assertion yang mengikat keluaran kunci setiap engine (lihat [BENCHMARK_V1.md](BENCHMARK_V1.md)): CSP (`csp_campaign` → `objective=20 nodes=89 backtracks=88`; `fixtures/csp_bench.csp` 6 variabel/7 constraint → `objective=30 nodes=314 backtracks=313`, `a=3`; `csp_unsat` → `core=c1,c2`), Datalog (`facts=26 derived=19 strata=2`), CFG (`text_sha256=bd73b03c…`), provenance KG (`facts=10`), AV (`wav_sha256=63bf7408…`, `bytes=12844`), TLR KG (`facts=45`, `analyze-kg` sha256 `39b37d79…`), round-trip JSONL (`facts=18`), CFG ber-grounding (`facts=13 terminals=14 alternatives=14`, `text_sha256=bd73b03c…`), grafis prosedural (`pixels=4096 cell=8 noise_seed=13651448669608277975 pgm_sha256=0d2ca968…f64a`, `bytes=4109`). Skrip mencetak `BENCH <nama> OK`, `BENCH_RINGKASAN: N lulus, M gagal`, `BENCH_OK tasks=12` dan dijalankan `scripts/verify.sh`; tanpa jam/RNG/jaringan — waktu dinding hanya informasional.

## 17. Benchmark data nyata (`scripts/benchmark_realdata.sh`)

Benchmark jalur data nyata memakai dataset World Bank **IT.NET.BBND.P2** (fixed broadband subscriptions per 100 people, 2019–2023, 2 desimal, `lastupdated 2026-12-16`): `fixtures/worldbank_broadband_2019_2023_2dp.txt` (10 negara × 5 tahun = 50 baris, FAKTA — salinan identik dataset red-bean-1). Skrip meng-ingest 50 fakta `negara | broadband_pct_2dp | tahun:nilai | worldbank-IT.NET.BBND.P2 | 2026-12-16` ke KG, lalu memverifikasi 12 assertion: `KG_COUNT n=50`; query Indonesia 5 baris + `2023:4.82`; Nigeria `2019:0.04`; United Kingdom 5 baris; `JSONL_EXPORT facts=50`; ekspor deterministik (`cmp`); sha256 ekspor `643f706b…424a3`; `JSONL_IMPORT facts=50 added=50 existed=0`; impor ulang `added=0 existed=50`; `kg verify` round-trip `KG_VERIFY_OK facts=50`. Keluaran `BENCH_REALDATA <nama> OK`, `REALDATA_RINGKASAN: 12 lulus, 0 gagal`, `REALDATA_OK facts=50`; dijalankan `scripts/verify.sh`. Detail: [BENCHMARK_REALDATA_V1.md](BENCHMARK_REALDATA_V1.md).

## 18. Verifikasi integritas KG (`kg verify`)

`cstlr kg verify <db.sqlite>` memeriksa setiap fakta di KG: `evidence_hash` tersimpan dibandingkan dengan `fact_evidence_hash(subject, predicate, object, source, time)` (SHA-256 atas 5 field dipisah `0x1f`). Semua cocok → `KG_VERIFY_OK facts=N` (exit 0, termasuk KG kosong `facts=0`). Bila ada yang tidak cocok → satu baris per fakta `KG_TAMPERED subject=… predicate=… object=… stored=<hash tersimpan> expected=<hash hitungan ulang>` lalu `KG_VERIFY_FAIL facts=N tampered=M` (exit 1). Fungsi pustaka `cstlr-core::kg::verify_fact_hashes(&[Fact]) -> Vec<(Fact, String)>`; mendeteksi perubahan objek/subjek/predikat/sumber/waktu maupun hash bukti yang dipalsukan. Fixture `tlr_sample.tsv` (45 fakta via `tlr kg-load`) → `KG_VERIFY_OK facts=45`; uji tamper (UPDATE objek atau evidence_hash via SQLite) → `tampered=1`, exit 1.

## 19. Aset visual README (`docs/assets/`)

`scripts/make_visual_assets.sh [bin]` membangun ulang seluruh aset visual dari biner `cstlr` nyata: dua screenshot terminal PNG (`screenshot-cli.png`, `screenshot-kg-serve.png`; dirender dengan PIL, font DejaVu Sans Mono, baris panjang di-wrap 160 karakter), animasi `demo.gif` (10 seed `av frame` CAPTION, 320×320, 5 fps, 8 dtk, 4 frame per seed), dan klip audiovisual `demo.webm` (VP9 + Opus, 8 dtk: 80 frame `av frame` 480×480 @10 fps + 10 WAV `av synth` 800 ms disambung). README menyematkan screenshot + GIF dengan path relatif dan menautkan `demo.webm`; arsip rilis `release-binaries.yml` menyertakan `docs/assets/`. Aset adalah keluaran prosedural engine sendiri (bukan rekaman eksternal), deterministik dan dapat direproduksi.

## 20. Benchmark data nyata #2 (`scripts/benchmark_realdata_internet.sh`)

Benchmark data nyata kedua memakai indikator World Bank **IT.NET.USER.ZS** (*Individuals using the Internet (% of population)*, 2019–2023, 2 desimal, `lastupdated 2026-12-16`, 50/50 nilai terisi): `fixtures/worldbank_internet_users_2019_2023_2dp.txt` (10 negara × 5 tahun = 50 baris, FAKTA). Skrip meng-ingest 50 fakta `negara | internet_users_pct_2dp | tahun:nilai | worldbank-IT.NET.USER.ZS | 2026-12-16` lalu 12 assertion: `KG_COUNT n=50`; query Indonesia 5 baris + `2023:69.21`; Nigeria `2019:29.74`; United Kingdom 5 baris; `JSONL_EXPORT facts=50`; ekspor deterministik (`cmp`); sha256 ekspor `eee1c49e…56e4`; `JSONL_IMPORT facts=50 added=50 existed=0`; impor ulang `added=0 existed=50`; `kg verify` round-trip `KG_VERIFY_OK facts=50`. Keluaran `BENCH_REALDATA2 <nama> OK`, `REALDATA2_RINGKASAN: 12 lulus, 0 gagal`, `REALDATA2_OK facts=50`; dijalankan `scripts/verify.sh` dan `tests/accept.sh`. Detail: [BENCHMARK_REALDATA2_V1.md](BENCHMARK_REALDATA2_V1.md).


## 21. Benchmark data nyata #3 (`scripts/benchmark_realdata_agriland.sh`)

Benchmark data nyata ketiga memakai indikator World Bank **AG.LND.AGRI.ZS** (*Agricultural land (% of land area)*, 2019–2023, 2 desimal, `lastupdated 2026-12-16`, 50/50 nilai terisi): `fixtures/worldbank_agri_land_2019_2023_2dp.txt` (10 negara × 5 tahun = 50 baris, FAKTA — salinan identik dataset red-bean-1). Skrip meng-ingest 50 fakta `negara | agri_land_pct_2dp | tahun:nilai | worldbank-AG.LND.AGRI.ZS | 2026-12-16` lalu 12 assertion: `KG_COUNT n=50`; query Indonesia 5 baris + `2023:28.91`; Nigeria `2019:75.11`; United Kingdom 5 baris; `JSONL_EXPORT facts=50`; ekspor deterministik (`cmp`); sha256 ekspor `f4a66550…5d6e`; `JSONL_IMPORT facts=50 added=50 existed=0`; impor ulang `added=0 existed=50`; `kg verify` round-trip `KG_VERIFY_OK facts=50`. Keluaran `BENCH_REALDATA3 <nama> OK`, `REALDATA3_RINGKASAN: 12 lulus, 0 gagal`, `REALDATA3_OK facts=50`; dijalankan `scripts/verify.sh` dan `tests/accept.sh`. Detail: [BENCHMARK_REALDATA3_V1.md](BENCHMARK_REALDATA3_V1.md).

## 22. Benchmark data nyata #4 (`scripts/benchmark_realdata_birthrate.sh`)

Benchmark data nyata keempat memakai indikator World Bank **SP.DYN.CBRT.IN** (*Birth rate, crude (per 1,000 people)*, 2019–2023, 1 desimal, `lastupdated 2026-12-16`, 50/50 nilai terisi): `fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt` (10 negara × 5 tahun = 50 baris, FAKTA — salinan identik dataset red-bean-1). Skrip meng-ingest 50 fakta `negara | crude_birth_rate_1dp | tahun:nilai | worldbank-SP.DYN.CBRT.IN | 2026-12-16` lalu 12 assertion: `KG_COUNT n=50`; query Indonesia 5 baris + `2023:15.9`; Nigeria `2019:34.7`; United Kingdom 5 baris; `JSONL_EXPORT facts=50`; ekspor deterministik (`cmp`); sha256 ekspor `2637661a…0c4f`; `JSONL_IMPORT facts=50 added=50 existed=0`; impor ulang `added=0 existed=50`; `kg verify` round-trip `KG_VERIFY_OK facts=50`. Keluaran `BENCH_REALDATA4 <nama> OK`, `REALDATA4_RINGKASAN: 12 lulus, 0 gagal`, `REALDATA4_OK facts=50`; dijalankan `scripts/verify.sh` dan `tests/accept.sh`. Detail: [BENCHMARK_REALDATA4_V1.md](BENCHMARK_REALDATA4_V1.md).

## 23. `kg digest` — sidik KG deterministik (`crates/cstlr-core/src/kg.rs`, `crates/cstlr/src/main.rs`)

`cstlr kg digest <db.sqlite> [--expect <sha256>]` menghitung SHA-256 atas baris kanonik fakta
(`Fact::canonical_line()`, termasuk `evidence_hash`) yang diurutkan leksikografis lalu digabung
dengan newline. Karena diurutkan, sidik tidak bergantung urutan penyisipan; perubahan field atau
`evidence_hash` mengubah sidik. Keluaran: `KG_DIGEST sha256=<hex> facts=N`; dengan `--expect`,
`KG_DIGEST_COCOK` (exit 0) atau `KG_DIGEST_BEDA expected=<hex>` (exit 1). KG kosong menghasilkan
`sha256("") = e3b0c442…` dengan `facts=0`. Diuji unit test Rust (urutan-independen, tamper, kosong),
`scripts/benchmark_digest.sh` (11 assertion termasuk fixture 50 fakta `SP.DYN.CBRT.IN` dengan sidik
`0b050639…17a8`), `tests/accept.sh` (9 cek baru), dan `scripts/verify.sh`.
