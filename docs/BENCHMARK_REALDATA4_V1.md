# Benchmark Data Nyata CSTLR-CPM v3 — Lahan Pertanian World Bank (SP.DYN.CBRT.IN)

Tanggal: 2027-01-02
Skrip: `scripts/benchmark_realdata_agriland.sh [path-ke-binary]` (dijalankan juga oleh `scripts/verify.sh`)

## Sumber data (FAKTA, bukan simulasi)

- **Indikator**: World Bank API `SP.DYN.CBRT.IN` — *Agricultural land (% of land area)*.
- **URL API**: `https://api.worldbank.org/v2/country/IDN;USA;IND;CHN;JPN;BRA;NGA;DEU;GBR;FRA/indicator/SP.DYN.CBRT.IN?date=2019:2023&format=json`
- **Respons API**: `lastupdated 2026-12-16`; 50 dari 50 nilai terisi (tanpa nilai kosong); nilai dibulatkan 1 desimal (ROUND_HALF_UP) untuk masukan fixed-point; rentang 12,64 (Japan 2023) – 77,08 (Nigeria 2023).
- **Metadata indikator** (`https://api.worldbank.org/v2/indicator/SP.DYN.CBRT.IN?format=json`): sumber *World Development Indicators*, organisasi *UN Population Division / World Bank WDI electronic files and web site, Food and Agriculture Organization of the United Nations (UN Population Division / World Bank WDI)*, topik Agriculture & Rural Development / Climate Change / Environment.
- **Fixture**: `fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt` — 10 negara × 5 tahun (2019–2023) = 50 baris data, format `negara | tahun | nilai` (salinan identik dataset red-bean-1).
- **Contoh nilai**: Indonesia 2023 = 15.9; Nigeria 2019 = 34.7; Brasil 2019 = 34.7.

## Apa yang diuji

Benchmark ketiga untuk jalur data nyata CSTLR-CPM: ingest 50 baris ke KG SQLite ber-provenance, query, ekspor JSONL kanonik, determinisme ekspor, dan round-trip impor.

| # | Tugas | Perintah | Keluaran kunci deterministik |
|---|---|---|---|
| 1 | Jumlah baris dataset | baca fixture | 50 baris data |
| 2 | Ingest KG | `cstlr kg add <db> <negara> crude_birth_rate_1dp <tahun>:<nilai> --source worldbank-SP.DYN.CBRT.IN --time 2026-12-16` (×50) | `KG_COUNT n=50` |
| 3 | Query Indonesia | `cstlr kg query <db> --predicate crude_birth_rate_1dp --subject Indonesia` | `KG_QUERY rows=5` |
| 4 | Nilai Indonesia 2023 | idem | `Indonesia \| crude_birth_rate_1dp \| 2023:15.9 \| worldbank-SP.DYN.CBRT.IN \| 2026-12-16 \| …` |
| 5 | Nilai Nigeria 2019 | `cstlr kg query <db> --subject Nigeria` | `Nigeria \| crude_birth_rate_1dp \| 2019:34.7 \| …` |
| 6 | Query United Kingdom | `--subject "United Kingdom"` | `KG_QUERY rows=5` |
| 7 | Ekspor JSONL | `cstlr jsonl export <db> --out a.jsonl` | `JSONL_EXPORT facts=50` |
| 8 | Determinisme ekspor | dua ekspor `cmp` | byte-identik |
| 9 | Sidik ekspor | `sha256sum a.jsonl` | `2637661a73b46dc6243ad7b5cb447de6fd28c17b4021419d5d1c495dd2610c4f` |
| 10 | Impor round-trip | `cstlr jsonl import roundtrip.sqlite a.jsonl` | `JSONL_IMPORT facts=50 added=50 existed=0` |
| 11 | Impor ulang idempoten | idem | `JSONL_IMPORT facts=50 added=0 existed=50` |
| 12 | Integritas hasil round-trip | `cstlr kg verify roundtrip.sqlite` | `KG_VERIFY_OK facts=50` |

Keluaran akhir: `REALDATA4_RINGKASAN: 12 lulus, 0 gagal` dan `REALDATA4_OK facts=50`.

## Interpretasi

- Semua nilai adalah data nyata World Bank (dibulatkan 1 desimal); tidak ada angka sintetis.
- `sha256` ekspor JSONL mengikat 50 fakta + provenance (`worldbank-SP.DYN.CBRT.IN`, `2026-12-16`) + `evidence_hash`; satu perubahan field akan mengubah hash dan menggagalkan benchmark.
- Indikator berbeda dari v1 (`IT.NET.BBND.P2` broadband tetap, 0.04–48.67), v2 (`IT.NET.USER.ZS` pengguna internet, 29.74–95.xx), dan v3 (`AG.LND.AGRI.ZS` lahan pertanian, 12.64–77.08): lahan pertanian 12.64–77.08 dengan predicate `crude_birth_rate_1dp` dan source `worldbank-SP.DYN.CBRT.IN`, sehingga tiga distribusi nyata berbeda diuji dengan jalur yang sama.
- Benchmark tidak memakai jam, RNG, atau jaringan.
