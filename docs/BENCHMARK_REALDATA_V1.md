# Benchmark Data Nyata CSTLR-CPM v1 — Broadband Tetap World Bank (IT.NET.BBND.P2)

Tanggal: 2027-01-01
Skrip: `scripts/benchmark_realdata.sh [path-ke-binary]` (dijalankan juga oleh `scripts/verify.sh`)

## Sumber data (FAKTA, bukan simulasi)

- **Indikator**: World Bank API `IT.NET.BBND.P2` — *Fixed broadband subscriptions (per 100 people)*.
- **URL API**: `https://api.worldbank.org/v2/country/IDN;USA;IND;CHN;JPN;BRA;NGA;DEU;GBR;FRA/indicator/IT.NET.BBND.P2?date=2019:2023&format=json`
- **Respons API**: `lastupdated 2026-12-16`; nilai dibulatkan 2 desimal (ROUND_HALF_UP) untuk masukan fixed-point.
- **Fixture**: `fixtures/worldbank_broadband_2019_2023_2dp.txt` — 10 negara × 5 tahun (2019–2023) = 50 baris data, format `negara | tahun | nilai`, salinan identik dari dataset red-bean-1 (`data/worldbank_broadband_2019_2023_2dp.txt`) agar klaster memakai sumber yang sama.
- **Contoh nilai**: Indonesia 2023 = 4.82; Nigeria 2019 = 0.04 (terkecil, tetap > 0); Prancis 2023 = 48.67.

## Apa yang diuji

Benchmark ini menguji jalur data nyata CSTLR-CPM: ingest 50 baris ke KG SQLite ber-provenance, query, ekspor JSONL kanonik, determinisme ekspor, dan round-trip impor.

| # | Tugas | Perintah | Keluaran kunci deterministik |
|---|---|---|---|
| 1 | Jumlah baris dataset | baca fixture | 50 baris data |
| 2 | Ingest KG | `cstlr kg add <db> <negara> broadband_pct_2dp <tahun>:<nilai> --source worldbank-IT.NET.BBND.P2 --time 2026-12-16` (×50) | `KG_COUNT n=50` |
| 3 | Query Indonesia | `cstlr kg query <db> --predicate broadband_pct_2dp --subject Indonesia` | `KG_QUERY rows=5` |
| 4 | Nilai Indonesia 2023 | idem | `Indonesia \| broadband_pct_2dp \| 2023:4.82 \| worldbank-IT.NET.BBND.P2 \| 2026-12-16 \| …` |
| 5 | Nilai Nigeria 2019 | `cstlr kg query <db> --subject Nigeria` | `Nigeria \| broadband_pct_2dp \| 2019:0.04 \| …` |
| 6 | Query United Kingdom | `--subject "United Kingdom"` | `KG_QUERY rows=5` |
| 7 | Ekspor JSONL | `cstlr jsonl export <db> --out a.jsonl` | `JSONL_EXPORT facts=50` |
| 8 | Determinisme ekspor | dua ekspor `cmp` | byte-identik |
| 9 | Sidik ekspor | `sha256sum a.jsonl` | `643f706b3b5080fe38a7712092c6c1fe48b95392b8c22ee58255e26a65b424a3` |
| 10 | Impor round-trip | `cstlr jsonl import roundtrip.sqlite a.jsonl` | `JSONL_IMPORT facts=50 added=50 existed=0` |
| 11 | Impor ulang idempoten | idem | `JSONL_IMPORT facts=50 added=0 existed=50` |
| 12 | Integritas hasil round-trip | `cstlr kg verify roundtrip.sqlite` | `KG_VERIFY_OK facts=50` |

Keluaran akhir: `REALDATA_RINGKASAN: 12 lulus, 0 gagal` dan `REALDATA_OK facts=50`.

## Interpretasi

- Semua nilai dalam fixture adalah data nyata World Bank (dibulatkan 2 desimal sesuai dataset klaster); tidak ada angka sintetis.
- `sha256` ekspor JSONL mengikat seluruh 50 fakta (subject, predicate, object, source, time, evidence_hash); perubahan satu nilai atau satu field provenance akan mengubah hash dan menggagalkan benchmark.
- Benchmark tidak memakai jam, RNG, atau jaringan; ingest 50 fakta + query + ekspor + impor selesai < 1 dtk pada mesin pengembangan.
