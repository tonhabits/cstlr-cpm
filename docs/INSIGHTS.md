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

## Siklus berikutnya

- Tambah sumber nyata baru (mis. dokumentasi HTTP/1.1 RFC 9110 untuk kepatuhan endpoint,
  halaman indikator World Bank kedua) sebelum memutuskan fitur berikutnya; catat di tabel atas.
