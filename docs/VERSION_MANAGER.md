# Version Manager & Launcher `cstlr-manager`

`cstlr-manager` memasang, memilih, berpindah, dan memasang ulang versi `cstlr` dari GitHub
Release (atau arsip lokal), dengan verifikasi SHA256 dan smoke test `cstlr version`.
**Data pengguna tidak pernah disentuh** oleh `use`/`switch`/`reinstall`/`remove`.

## Tata letak

```
$CSTLR_VM_HOME/                     (default: ~/.local/share/cstlr)
├── versions/<versi>/               biner cstlr + fixtures + manifest.txt (sha256, waktu, sumber)
├── current -> versions/<versi>     symlink versi aktif (atomik saat switch)
└── data/                           DATA PENGGUNA (aman): KG .sqlite, fixtures kustom, catatan
```

## Perintah

| Perintah | Fungsi |
| --- | --- |
| `cstlr-manager list` | daftar versi terpasang (`*` = aktif) + sha256 singkat |
| `cstlr-manager install <ver>` | unduh `cstlr-v<ver>-linux-x86_64.tar.gz` + `.sha256` dari GitHub Release, verifikasi, ekstrak, smoke |
| `cstlr-manager use <ver>` (alias `switch`) | pindahkan versi aktif (symlink `current`) |
| `cstlr-manager reinstall <ver>` | pasang ulang versi; data aman; jika versi aktif, `current` tetap menunjuk ke sana |
| `cstlr-manager remove <ver>` | hapus versi non-aktif; data aman; versi aktif ditolak |
| `cstlr-manager current` | cetak versi aktif |
| `cstlr-manager run -- <args>` | jalankan `cstlr` versi aktif (launcher) |
| `cstlr-manager path` | path biner versi aktif |
| `cstlr-manager remote` | daftar tag rilis dari GitHub API |
| `cstlr-manager doctor` | ringkasan home, versi aktif, jumlah versi, jumlah berkas data + checksum data |

## Variabel lingkungan

- `CSTLR_VM_HOME` — root manager (default `${XDG_DATA_HOME:-$HOME/.local/share}/cstlr`).
- `CSTLR_VM_SOURCE` — direktori arsip rilis lokal (`cstlr-v<ver>-linux-x86_64.tar.gz` + `.sha256`) untuk pemakaian offline/tes.
- `CSTLR_VM_REPO` — repo GitHub (default `tonhabits/cstlr-cpm`).

## Keamanan & kejujuran

- Setiap arsip diverifikasi SHA256 terhadap berkas `.sha256` rilis sebelum diekstrak; checksum
  rusak → `GAGAL: checksum SHA256 tidak cocok` dan versi lama tidak diubah.
- Ekstraksi ke direktori staging lalu `mv` atomik; `current` diganti dengan `ln -sfn`.
- `data/` hanya dibuat (`mkdir -p`) dan tidak pernah dihapus/ditimpa oleh operasi versi.
- Tes: bagian Q13 di `tests/accept.sh` (install, switch, reinstall, remove, data aman, checksum
  rusak ditolak, doctor, run version, logo, `.desktop`, workflow).
- Bukti nyata jaringan: `cstlr-manager install 0.7.0` dari GitHub Release v0.7.0 → sha256
  `40ef85fb…` (lihat `docs/RELEASE_NOTES_v0.7.0.md`), `run -- version` → `cstlr 0.7.0`, `doctor=OK`.

## Launcher desktop

`packaging/cstlr.desktop` (`Name=CSTLR-CPM`, `Icon=cstlr`, `Exec=cstlr-manager run -- version`)
disalin ke arsip rilis di `share/applications/cstlr.desktop` bersama ikon
`share/icons/cstlr.png` + `cstlr.ico`. `cstlr` adalah CLI/HTTP (bukan aplikasi GUI), sehingga
entri `.desktop` berjalan di terminal.
