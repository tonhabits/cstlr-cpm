# Benchmark Data Nyata CSTLR-CPM v2 — Pengguna Internet World Bank (IT.NET.USER.ZS)

Tanggal: 2027-01-01
Skrip: `scripts/benchmark_realdata_internet.sh [path-ke-binary]` (dijalankan juga oleh `scripts/verify.sh`)

## Sumber data (FAKTA, bukan simulasi)

- **Indikator**: World Bank API `IT.NET.USER.ZS` — *Individuals using the Internet (% of population)*.
- **URL API**: `https://api.worldbank.org/v2/country/IDN;USA;IND;CHN;JPN;BRA;NGA;DEU;GBR;FRA/indicator/IT.NET.USER.ZS?date=2019:2023&format=json`
- **Respons API**: `lastupdated 2026-12-16`; 50 dari 50 nilai terisi (tanpa nilai kosong); nilai dibulatkan 2 desimal (ROUND_HALF_UP) untuk masukan fixed-point.
- **Metadata indikator** (`https://api.worldbank.org/v2/indicator/IT.NET.USER.ZS?format=json`): sumber *World Development Indicators*, organisasi *World Telecommunication/ICT Indicators Database, International Telecommunication Union (ITU)*, topik Infrastructure.
- **Fixture**: `fixtures/worldbank_internet_users_2019_2023_2dp.txt` — 10 negara × 5 tahun (2019–2023) = 50 baris data, format `negara | tahun | nilai`.
- **Contoh nilai**: Indonesia 2023 = 69.21; Nigeria 2019 = 29.74; Brasil 2019 = 73.91.

## Apa yang diuji

Benchmark kedua untuk jalur data nyata CSTLR-CPM: ingest 50 baris ke KG SQLite ber-provenance, query, ekspor JSONL kanonik, determinisme ekspor, dan round-trip impor.

| # | Tugas | Perintah | Keluaran kunci deterministik |
|---|---|---|---|
| 1 | Jumlah baris dataset | baca fixture | 50 baris data |
| 2 | Ingest KG | `cstlr kg add <db> <negara> internet_users_pct_2dp <tahun>:<nilai> --source worldbank-IT.NET.USER.ZS --time 2026-12-16` (×50) | `KG_COUNT n=50` |
| 3 | Query Indonesia | `cstlr kg query <db> --predicate internet_users_pct_2dp --subject Indonesia` | `KG_QUERY rows=5` |
| 4 | Nilai Indonesia 2023 | idem | `Indonesia \| internet_users_pct_2dp \| 2023:69.21 \| worldbank-IT.NET.USER.ZS \| 2026-12-16 \| …` |
| 5 | Nilai Nigeria 2019 | `cstlr kg query <db> --subject Nigeria` | `Nigeria \| internet_users_pct_2dp \| 2019:29.74 \| …` |
| 6 | Query United Kingdom | `--subject "United Kingdom"` | `KG_QUERY rows=5` |
| 7 | Ekspor JSONL | `cstlr jsonl export <db> --out a.jsonl` | `JSONL_EXPORT facts=50` |
| 8 | Determinisme ekspor | dua ekspor `cmp` | byte-identik |
| 9 | Sidik ekspor | `sha256sum a.jsonl` | `eee1c49e1b7ea5079830665d14b30101c63f02bb76ea4e47d7e0414867d456e4` |
| 10 | Impor round-trip | `cstlr jsonl import roundtrip.sqlite a.jsonl` | `JSONL_IMPORT facts=50 added=50 existed=0` |
| 11 | Impor ulang idempoten | idem | `JSONL_IMPORT facts=50 added=0 existed=50` |
| 12 | Integritas hasil round-trip | `cstlr kg verify roundtrip.sqlite` | `KG_VERIFY_OK facts=50` |

Keluaran akhir: `REALDATA2_RINGKASAN: 12 lulus, 0 gagal` dan `REALDATA2_OK facts=50`.

## Interpretasi

- Semua nilai adalah data nyata World Bank (dibulatkan 2 desimal); tidak ada angka sintetis.
- `sha256` ekspor JSONL mengikat 50 fakta + provenance (`worldbank-IT.NET.USER.ZS`, `2026-12-16`) + `evidence_hash`; satu perubahan field akan mengubah hash dan menggagalkan benchmark.
- Indikator berbeda dari v1 (`IT.NET.BBND.P2` broadband tetap) sehingga dua benchmark realdata menguji dua distribusi nilai nyata yang berbeda (0.04–48.67 vs 29.74–95.xx) dengan predicate dan source berbeda.
- Benchmark tidak memakai jam, RNG, atau jaringan.
