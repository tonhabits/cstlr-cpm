# Benchmark Data Nyata CSTLR-CPM v3 — Lahan Pertanian World Bank (AG.LND.AGRI.ZS)

Tanggal: 2027-01-02
Skrip: `scripts/benchmark_realdata_agriland.sh [path-ke-binary]` (dijalankan juga oleh `scripts/verify.sh`)

## Sumber data (FAKTA, bukan simulasi)

- **Indikator**: World Bank API `AG.LND.AGRI.ZS` — *Agricultural land (% of land area)*.
- **URL API**: `https://api.worldbank.org/v2/country/IDN;USA;IND;CHN;JPN;BRA;NGA;DEU;GBR;FRA/indicator/AG.LND.AGRI.ZS?date=2019:2023&format=json`
- **Respons API**: `lastupdated 2026-12-16`; 50 dari 50 nilai terisi (tanpa nilai kosong); nilai dibulatkan 2 desimal (ROUND_HALF_UP) untuk masukan fixed-point; rentang 12,64 (Japan 2023) – 77,08 (Nigeria 2023).
- **Metadata indikator** (`https://api.worldbank.org/v2/indicator/AG.LND.AGRI.ZS?format=json`): sumber *World Development Indicators*, organisasi *FAO electronic files and web site, Food and Agriculture Organization of the United Nations (FAO)*, topik Agriculture & Rural Development / Climate Change / Environment.
- **Fixture**: `fixtures/worldbank_agri_land_2019_2023_2dp.txt` — 10 negara × 5 tahun (2019–2023) = 50 baris data, format `negara | tahun | nilai` (salinan identik dataset red-bean-1).
- **Contoh nilai**: Indonesia 2023 = 28.91; Nigeria 2019 = 75.11; Brasil 2019 = 28.34.

## Apa yang diuji

Benchmark ketiga untuk jalur data nyata CSTLR-CPM: ingest 50 baris ke KG SQLite ber-provenance, query, ekspor JSONL kanonik, determinisme ekspor, dan round-trip impor.

| # | Tugas | Perintah | Keluaran kunci deterministik |
|---|---|---|---|
| 1 | Jumlah baris dataset | baca fixture | 50 baris data |
| 2 | Ingest KG | `cstlr kg add <db> <negara> agri_land_pct_2dp <tahun>:<nilai> --source worldbank-AG.LND.AGRI.ZS --time 2026-12-16` (×50) | `KG_COUNT n=50` |
| 3 | Query Indonesia | `cstlr kg query <db> --predicate agri_land_pct_2dp --subject Indonesia` | `KG_QUERY rows=5` |
| 4 | Nilai Indonesia 2023 | idem | `Indonesia \| agri_land_pct_2dp \| 2023:28.91 \| worldbank-AG.LND.AGRI.ZS \| 2026-12-16 \| …` |
| 5 | Nilai Nigeria 2019 | `cstlr kg query <db> --subject Nigeria` | `Nigeria \| agri_land_pct_2dp \| 2019:75.11 \| …` |
| 6 | Query United Kingdom | `--subject "United Kingdom"` | `KG_QUERY rows=5` |
| 7 | Ekspor JSONL | `cstlr jsonl export <db> --out a.jsonl` | `JSONL_EXPORT facts=50` |
| 8 | Determinisme ekspor | dua ekspor `cmp` | byte-identik |
| 9 | Sidik ekspor | `sha256sum a.jsonl` | `f4a66550d31e723a773a0974fd133d2aaf9581f7a6024beea9e8b81252f35d6e` |
| 10 | Impor round-trip | `cstlr jsonl import roundtrip.sqlite a.jsonl` | `JSONL_IMPORT facts=50 added=50 existed=0` |
| 11 | Impor ulang idempoten | idem | `JSONL_IMPORT facts=50 added=0 existed=50` |
| 12 | Integritas hasil round-trip | `cstlr kg verify roundtrip.sqlite` | `KG_VERIFY_OK facts=50` |

Keluaran akhir: `REALDATA3_RINGKASAN: 12 lulus, 0 gagal` dan `REALDATA3_OK facts=50`.

## Interpretasi

- Semua nilai adalah data nyata World Bank (dibulatkan 2 desimal); tidak ada angka sintetis.
- `sha256` ekspor JSONL mengikat 50 fakta + provenance (`worldbank-AG.LND.AGRI.ZS`, `2026-12-16`) + `evidence_hash`; satu perubahan field akan mengubah hash dan menggagalkan benchmark.
- Indikator berbeda dari v1 (`IT.NET.BBND.P2` broadband tetap, 0.04–48.67) dan v2 (`IT.NET.USER.ZS` pengguna internet, 29.74–95.xx): lahan pertanian 12.64–77.08 dengan predicate `agri_land_pct_2dp` dan source `worldbank-AG.LND.AGRI.ZS`, sehingga tiga distribusi nyata berbeda diuji dengan jalur yang sama.
- Benchmark tidak memakai jam, RNG, atau jaringan.
