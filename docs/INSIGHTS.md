# INSIGHTS — CSTLR-CPM (riset domain & pemakaian nyata)

Catatan "menonton domain": sumber nyata yang dibaca untuk memutuskan fitur. Semua sumber di
bawah diambil HTTP 200 pada 2027-01-01 dan dikutip apa adanya; FAKTA = isi sumber, SIMULASI =
tidak ada.

## Sumber yang diamati (siklus 1, 2027-01-01)

| Sumber | Apa yang diamati (FAKTA) | Implikasi untuk CSTLR-CPM |
| --- | --- | --- |
| World Bank API `https://api.worldbank.org/v2/indicator/IT.NET.BBND.P2?format=json` (HTTP 200) | Indikator `IT.NET.BBND.P2` = "Fixed broadband subscriptions (per 100 people)", sumber "World Development Indicators", catatan: "Fixed broadband subscriptions refers to fixed subscriptions to high-speed access to the public Internet (a TCP/IP connection), at downstream speeds equal to, or greater than, 256 kbit/s", organisasi "World Telecommunication/ICT Indicators Database, International Telecommunication Union (ITU)", topik "Infrastructure". | Fixture `fixtures/worldbank_broadband_2019_2023_2dp.txt` (50 baris, 2 desimal, `lastupdated 2026-12-16`) adalah data nyata yang definisinya terdokumentasi; benchmark `REALDATA_OK facts=50` bisa diaudit terhadap definisi resmi indikator. Kandidat indikator berikutnya: `IT.NET.USER.ZS` (pengguna internet % populasi) dengan pola yang sama. |
| World Bank API `https://api.worldbank.org/v2/indicator/IT.NET.USER.ZS?format=json` (HTTP 200) + data `.../country/IDN;USA;IND;CHN;JPN;BRA;NGA;DEU;GBR;FRA/indicator/IT.NET.USER.ZS?date=2019:2023&format=json` (HTTP 200) | Indikator `IT.NET.USER.ZS` = "Individuals using the Internet (% of population)", sumber "World Development Indicators", organisasi "World Telecommunication/ICT Indicators Database, International Telecommunication Union (ITU), uri: https://datahub.itu.int/", `lastupdated 2026-12-16`, 50/50 nilai terisi (10 negara × 5 tahun). | Direalisasikan sebagai benchmark realdata #2 `scripts/benchmark_realdata_internet.sh` + fixture `fixtures/worldbank_internet_users_2019_2023_2dp.txt` (12 assertion, `REALDATA2_OK facts=50`) — dua indikator dengan distribusi nilai berbeda kini diuji dengan jalur yang sama. |
| SQLite PRAGMA docs `https://www.sqlite.org/pragma.html` (HTTP 200) | Dokumen menyatakan PRAGMA adalah ekstensi SQL SQLite untuk mengubah operasi library atau meminta data internal; "No error messages are generated if an unknown pragma is issued. Unknown pragmas are simply ignored."; PRAGMA table-valued functions hanya ada untuk PRAGMA yang "return results and that have no side-effects". | Validasi integritas KG tidak boleh bergantung pada perilaku diam-diam; `cstlr kg verify` menghitung ulang `evidence_hash` per fakta dan gagal eksplisit (`KG_VERIFY_FAIL`, exit 1) — deterministik dan dapat diuji tanpa pragma implisit. |
| W3C PROV-O `https://www.w3.org/TR/prov-o/` (HTTP 200, W3C Recommendation 30 April 2013) | PROV-O "expresses the PROV Data Model using the OWL2 Web Ontology Language"; ontology ini "can be specialized to create new classes and properties to model provenance information for different applications and domains". | Desain provenance KG (`evidence_hash` per fakta, sumber + tanggal di objek fakta, `kg verify`) sejalan dengan praktik provenance standar: asal-usul dapat dilacak dan diverifikasi ulang, meski format internal CSTLR-CPM tetap JSONL/SQLite ringan tanpa dependensi RDF. |

## Keputusan fitur berdasarkan riset

1. **Realdata v0.6.0 (sudah terwujud)**: benchmark World Bank `IT.NET.BBND.P2` 50 fakta / 11
   assertion, fixture disalin apa adanya dengan 2 desimal; `kg verify` untuk integritas.
   Bukti: `docs/BENCHMARK_REALDATA_V1.md`, `scripts/benchmark_realdata.sh`, smoke arsip v0.6.0.
2. **Transparansi status & versi**: pengguna CLI/HTTP perlu tahu versi dan kesehatan layanan
   tanpa membaca kode → `/health` memuat `version`, `cstlr version` konsisten dengan arsip rilis.
3. **Sprint 6 (terwujud)**: benchmark realdata kedua World Bank `IT.NET.USER.ZS` 50 fakta /
   12 assertion (`REALDATA2_OK facts=50`), termasuk `kg verify` pada hasil round-trip ekspor/impor
   JSONL (`KG_VERIFY_OK facts=50`) di kedua benchmark realdata. Sisa: rilis v0.7.0; versi
   manager/launcher + ikon (arahan owner 15:38 UTC) sebagai item sekunder.

## Sumber yang diamati (siklus 2, 2027-01-02)

| Sumber | Apa yang diamati (FAKTA) | Implikasi untuk CSTLR-CPM |
| --- | --- | --- |
| World Bank API `https://api.worldbank.org/v2/indicator/AG.LND.AGRI.ZS?format=json` (HTTP 200) | Indikator `AG.LND.AGRI.ZS` = "Agricultural land (% of land area)", sumber "World Development Indicators", catatan: "Agricultural land refers to the share of land area that is arable, under permanent crops, and under permanent pastures."; organisasi "FAO electronic files and web site, Food and Agriculture Organization of the United Nations (FAO)"; topik Agriculture & Rural Development / Climate Change / Environment. | Fixture `fixtures/worldbank_agri_land_2019_2023_2dp.txt` (50 baris, 2 desimal, `lastupdated 2026-12-16`) adalah data nyata dengan definisi resmi FAO; benchmark realdata #3 `REALDATA3_OK facts=50` bisa diaudit terhadap definisi tersebut. |
| World Bank API data `https://api.worldbank.org/v2/country/IDN;USA;IND;CHN;JPN;BRA;NGA;DEU;GBR;FRA/indicator/AG.LND.AGRI.ZS?date=2019:2023&format=json` (HTTP 200) | `lastupdated 2026-12-16`, 50/50 nilai terisi, rentang 12,64 (Japan 2023) – 77,08 (Nigeria 2023); Indonesia 28,75 (2019) → 28,91 (2023); Nigeria 75,11 (2019) → 77,08 (2023). | Direalisasikan sebagai benchmark realdata #3 `scripts/benchmark_realdata_agriland.sh` + 8 cek acceptance baru (`REALDATA3_RINGKASAN: 12 lulus, 0 gagal`, `REALDATA3_OK facts=50`, `kg verify` round-trip `KG_VERIFY_OK facts=50`) — tiga indikator dengan distribusi dan sumber berbeda kini diuji dengan jalur yang sama. |
| World Bank Data page `https://data.worldbank.org/indicator/AG.LND.AGRI.ZS` (HTTP 200) | Halaman resmi: sumber "FAO electronic files and web site, Food and Agriculture Organization of the United Nations ( FAO )", lisensi "CC BY-4.0", rentang data "1961 - 2024"; nilai terbaru 2024 antara lain Indonesia 28.93, Japan 12.57, Brazil 28.37. | Lisensi CC BY-4.0 dan rentang panjang (1961–2024) membenarkan pemakaian data sebagai fixture FAKTA dengan atribusi; nilai 2024 tidak dipakai agar jendela 2019–2023 konsisten dengan red-bean-1. |

## Keputusan fitur berdasarkan riset (siklus 2)

4. **Sprint 7 (terwujud, main)**: benchmark realdata #3 `AG.LND.AGRI.ZS` 50 fakta / 12 assertion
   (`REALDATA3_OK facts=50`, `REALDATA3_RINGKASAN: 12 lulus, 0 gagal`, `kg verify` round-trip
   `KG_VERIFY_OK facts=50`) + fixture `fixtures/worldbank_agri_land_2019_2023_2dp.txt` (salinan
   identik dataset red-bean-1) + `docs/BENCHMARK_REALDATA3_V1.md` + `scripts/verify.sh` +
   8 cek acceptance baru. Bukti: `docs/BENCHMARK_REALDATA3_V1.md`, ARCHITECTURE §21, QUALITY Q10.

## Sumber yang diamati (siklus 3, 2027-01-02)

| Sumber | Apa yang diamati (FAKTA) | Implikasi untuk CSTLR-CPM |
| --- | --- | --- |
| World Bank API `https://api.worldbank.org/v2/indicator/SP.DYN.CBRT.IN?format=json` (HTTP 200) | Indikator `SP.DYN.CBRT.IN` = "Birth rate, crude (per 1,000 people)", sumber "World Development Indicators", catatan: "Crude birth rate indicates the number of live births occurring during the year, per 1,000 population estimated at midyear. Subtracting the crude death rate from the crude birth rate provides the rate of natural increase, which is equal to the rate of population change in the absence of migration."; organisasi sumber "World Population Prospects, United Nations (UN), publisher: UN Population Division; Statistical databases and publications from national statistical offices, National Statistical Offices (NSOs); Demographic Statistics, Eurostat (ESTAT); Population and Vital Statistics Report (various years), United Nations (UN), publisher: UN Statistical Division". | Fixture `fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt` (50 baris, 1 desimal, `lastupdated 2026-12-16`) adalah data nyata dengan definisi resmi UN Population Division; benchmark realdata #4 `REALDATA4_OK facts=50` bisa diaudit terhadap definisi tersebut. |
| World Bank API data `https://api.worldbank.org/v2/country/IDN;USA;IND;CHN;JPN;BRA;NGA;DEU;GBR;FRA/indicator/SP.DYN.CBRT.IN?date=2019:2023&format=json` (HTTP 200) | `lastupdated 2026-12-16`, 50/50 nilai terisi, rentang 6,0 (Japan 2023) – 34,685 (Nigeria 2019); setelah pembulatan 1 desimal (ROUND_HALF_UP): 6,0–34,7; Indonesia 16,909 (2019) → 15,941 (2023); India 17,368 → 16,146; Nigeria 34,685 → 32,954; Japan 7,0 → 6,0. | Direalisasikan sebagai benchmark realdata #4 `scripts/benchmark_realdata_birthrate.sh` + 8 cek acceptance baru (`REALDATA4_RINGKASAN: 12 lulus, 0 gagal`, `REALDATA4_OK facts=50`, `kg verify` round-trip `KG_VERIFY_OK facts=50`) — empat indikator dengan distribusi dan sumber berbeda kini diuji dengan jalur yang sama. |
| World Bank Data page `https://data.worldbank.org/indicator/SP.DYN.CBRT.IN` (HTTP 200) | Halaman resmi: sumber "World Population Prospects, United Nations (UN), publisher: UN Population Division; Statistical databases and publications from national statistical offices, National Statistical Offices (NSOs); Demographic Statistics, Eurostat (ESTAT); Population and Vital Statistics Report (various years), United Nations (UN), publisher: UN Statistical Division"; lisensi "CC BY-4.0"; rentang data "1960 - 2024". | Lisensi CC BY-4.0 dan rentang panjang (1960–2024) membenarkan pemakaian data sebagai fixture FAKTA dengan atribusi; jendela 2019–2023 dipilih agar konsisten dengan red-bean-1. |
| UN DESA World Population Prospects 2024 `https://population.un.org/wpp/` (HTTP 200) | "The 2024 Revision of World Population Prospects is the twenty-eighth edition of official United Nations population estimates and projections ... presents population estimates from 1950 to the present for 237 countries or areas ... considers the results of 1,910 national population censuses conducted between 1950 and 2023 ... and from 3,189 nationally representative sample surveys ... presents population projections to the year 2100". | Sumber dasar indikator kelahiran kasar adalah estimasi/proyeksi resmi UN; fixture memakai nilai observasi 2019–2023 apa adanya (FAKTA), bukan proyeksi. |

## Keputusan fitur berdasarkan riset (siklus 3)

5. **Sprint 8 (terwujud, main)**: benchmark realdata #4 `SP.DYN.CBRT.IN` 50 fakta / 12 assertion
   (`REALDATA4_OK facts=50`, `REALDATA4_RINGKASAN: 12 lulus, 0 gagal`, `kg verify` round-trip
   `KG_VERIFY_OK facts=50`) + fixture `fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt`
   (salinan identik dataset red-bean-1) + `docs/BENCHMARK_REALDATA4_V1.md` + `scripts/verify.sh` +
   8 cek acceptance baru (total 276). Bukti: `docs/BENCHMARK_REALDATA4_V1.md`, ARCHITECTURE §22,
   QUALITY Q10.

## Sumber yang diamati (siklus 4, 2027-01-02)

| Sumber | Apa yang diamati (FAKTA) | Implikasi untuk CSTLR-CPM |
| --- | --- | --- |
| RFC 8785 — JSON Canonicalization Scheme (JCS), Juni 2020 (https://www.rfc-editor.org/rfc/rfc8785) | Abstrak: "Cryptographic operations like hashing and signing need the data to be expressed in an invariant format so that the operations are reliably repeatable. One way to address this is to create a canonical representation of the data." Spesifikasi "defines how to create a canonical representation of JSON data by building on the strict serialization methods for JSON primitives defined by ECMAScript, constraining JSON data to the Internet JSON (I-JSON) subset, and by using deterministic property sorting." | Sidik KG `cstlr kg digest` memakai prinsip yang sama: baris kanonik fakta diurutkan deterministik sebelum di-hash, sehingga hash dapat diulang lintas-run dan lintas-sumber tanpa bergantung urutan penyisipan. |
| RFC 9162 — Certificate Transparency Version 2.0, Desember 2021 (https://www.rfc-editor.org/rfc/rfc9162) | Abstrak: protokol "publicly logging the existence of Transport Layer Security (TLS) server certificates as they are issued or observed, in a manner that allows anyone to audit certificate authority (CA) activity and notice the issuance of suspect certificates as well as to audit the certificate logs themselves." | Menegaskan nilai audit publik atas log/komitmen kriptografis: `kg digest` + `kg verify` memberi dua lapis bukti (sidik keseluruhan KG dan hash per fakta) yang bisa dibandingkan pihak lain tanpa mempercayai penyimpanan. |
| W3C PROV-O (https://www.w3.org/TR/prov-o/) | PROV-O "expresses the PROV Data Model using the OWL2 Web Ontology Language"; ontology dapat dispesialisasi untuk provenance aplikasi/domain. | Sidik KG mencakup `source`, `time`, dan `evidence_hash` per fakta, sehingga perubahan provenance mengubah sidik — sejalan dengan pelacakan asal-usul. |

## Keputusan fitur berdasarkan riset (siklus 4)

6. **Sprint 8 (terwujud, main)**: fitur `cstlr kg digest <db.sqlite> [--expect <sha256>]` — sidik
   SHA-256 deterministik atas baris kanonik fakta terurut (urutan-independen), `KG_DIGEST
   sha256=… facts=N`, `--expect` → `KG_DIGEST_COCOK`/`KG_DIGEST_BEDA`; unit test Rust + 9 cek
   acceptance baru (total 285) + `scripts/benchmark_digest.sh` 11 assertion (`DIGEST_BENCH_OK
   checks=11`) di `scripts/verify.sh`. Bukti: ARCHITECTURE §23, QUALITY Q14.

## Siklus berikutnya

- Tambah sumber nyata baru (mis. dokumentasi HTTP/1.1 RFC 9110 untuk kepatuhan endpoint, atau
  indikator World Bank kelima) sebelum memutuskan fitur berikutnya; catat di tabel atas.
- Kandidat material berikutnya: rilis v0.9.0 yang mengumpulkan realdata #3 + realdata #4 +
  `kg digest` (3 item material; hindari churn rilis).
