# Arsitektur CSTLR-CPM (Sprint 0)

CSTLR-CPM adalah lapisan deterministik nol-LLM untuk klaster red-bean. Sprint 0 membangun fondasi yang dapat diverifikasi ulang: bukti langkah (proof trace), penyimpanan fakta (knowledge graph), dan validasi sinyal tren (TLR). Tidak ada perubahan pada arsitektur `red-bean-1` atau `red-bean-3`.

## Peta crate

| Crate | Tanggung jawab | Dependensi |
|---|---|---|
| `cstlr-core` | SHA-256, proof-trace hash chain, KG SQLite (FFI) | std + `libsqlite3` sistem |
| `cstlr-tlr` | Kleinberg burst, z-score lintas sumber, Shannon entropy + TTR anti-slop, pipeline `analyze` | `cstlr-core` |
| `cstlr` | CLI tunggal | `cstlr-core`, `cstlr-tlr` |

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
| `version` | `cstlr 0.1.0` |
| `hash <teks>` | hex SHA-256 |
| `hash-file <berkas>` | hex SHA-256 |
| `trace-demo [--out <f>]` | JSONL atau `TRACE_WRITTEN steps=N head=<hash> path=<f>` |
| `verify-trace <f> [--head <h>]` | `TRACE_OK steps=N head=<hash>` |
| `kg init <db>` | `KG_OK db=<path> schema=1 facts=N` |
| `kg add ...` | `FACT_ADDED <baris>` / `FACT_EXISTS <baris>` |
| `kg import <db> <f>` | `KG_IMPORT added=N existed=M` |
| `kg query <db> [opsi]` | baris fakta + `KG_QUERY rows=N` |
| `kg count <db>` | `KG_COUNT n=N` |
| `tlr analyze <f.tsv> [opsi]` | JSON kanonik per keyword |

Kode keluar: 0 sukses, 1 galat runtime/verifikasi, 2 galat pemakaian. Galat runtime ke stderr dengan prefiks `CSTLR ERROR:` (atau `TRACE_INVALID:` untuk verifikasi trace).

## 6. Determinisme & keamanan

- Tanpa jam, RNG, jaringan, atau filesystem di luar berkas yang disebut eksplisit.
- Semua koleksi keluaran diurutkan (BTreeMap/BTreeSet atau sort eksplisit).
- Tidak ada secret dalam repo; LTC gate wajib sebelum commit; `freepi` dilarang permanen untuk klaster red-bean.

## 7. Roadmap singkat

- Sprint 0 (selesai): fondasi core, TLR, CLI, tes deterministik, LTC gate + CI.
- Sprint berikutnya: sintesis konten berbasis template + proof trace, integrasi KG ke TLR (fakta sebagai evidence), rilis biner Linux/Windows, dan perluasan fixture.
