#!/usr/bin/env bash
# Benchmark deterministik fitur `kg digest`: sidik SHA-256 KG yang tidak bergantung urutan
# penyisipan, berubah bila fakta diubah, dan mendukung --expect untuk verifikasi lintas sumber.
# Pemakaian: bash scripts/benchmark_digest.sh [path-ke-binary]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${1:-$ROOT/target/release/cstlr}"
if [ ! -x "$BIN" ]; then
  echo "GAGAL: binary tidak ditemukan: $BIN"
  exit 1
fi
BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")"

TMP="$(mktemp -d "${TMPDIR:-/tmp}/cstlr-digest.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
cd "$ROOT"

PASS=0
FAIL=0
expect() {
  local name="$1" needle="$2" haystack="$3"
  if grep -qF -- "$needle" <<<"$haystack"; then
    PASS=$((PASS + 1))
    echo "BENCH_DIGEST $name OK"
  else
    FAIL=$((FAIL + 1))
    echo "GAGAL BENCH_DIGEST $name (tidak memuat: $needle)"
  fi
}
expect_eq() {
  local name="$1" expected="$2" actual="$3"
  if [ "$expected" = "$actual" ]; then
    PASS=$((PASS + 1))
    echo "BENCH_DIGEST $name OK"
  else
    FAIL=$((FAIL + 1))
    echo "GAGAL BENCH_DIGEST $name (harap=$expected dapat=$actual)"
  fi
}

# 1) KG kosong: sha256("") = e3b0c442...
"$BIN" kg init "$TMP/empty.sqlite" >/dev/null
OUT="$("$BIN" kg digest "$TMP/empty.sqlite")"
expect "kosong_digest" "KG_DIGEST sha256=e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 facts=0" "$OUT"

# 2) Dua KG dengan fakta sama, urutan penyisipan berbeda -> digest identik.
"$BIN" kg init "$TMP/a.sqlite" >/dev/null
"$BIN" kg add "$TMP/a.sqlite" harga_beras naik 10 --source s --time t >/dev/null
"$BIN" kg add "$TMP/a.sqlite" harga_beras turun 5 --source s --time t >/dev/null
"$BIN" kg init "$TMP/b.sqlite" >/dev/null
"$BIN" kg add "$TMP/b.sqlite" harga_beras turun 5 --source s --time t >/dev/null
"$BIN" kg add "$TMP/b.sqlite" harga_beras naik 10 --source s --time t >/dev/null
OUTA="$("$BIN" kg digest "$TMP/a.sqlite")"
OUTB="$("$BIN" kg digest "$TMP/b.sqlite")"
expect "dua_fakta_digest" "KG_DIGEST sha256=0eaac0034797c3c063f8df2d85c1897421986adf38bc91a4fe322ac2390f9734 facts=2" "$OUTA"
expect_eq "urutan_independen" "$OUTA" "$OUTB"

# 3) --expect cocok / beda.
OUT="$("$BIN" kg digest "$TMP/a.sqlite" --expect 0eaac0034797c3c063f8df2d85c1897421986adf38bc91a4fe322ac2390f9734)"
expect "expect_cocok" "KG_DIGEST_COCOK" "$OUT"
set +e
OUT="$("$BIN" kg digest "$TMP/a.sqlite" --expect 0000000000000000000000000000000000000000000000000000000000000000 2>&1)"
RC=$?
set -e
expect "expect_beda_pesan" "KG_DIGEST_BEDA expected=0000000000000000000000000000000000000000000000000000000000000000" "$OUT"
expect_eq "expect_beda_exit" "1" "$RC"

# 4) Tamper evidence_hash mengubah digest.
cp "$TMP/a.sqlite" "$TMP/tamper.sqlite"
python3 - "$TMP/tamper.sqlite" <<'PY'
import sqlite3, sys
conn = sqlite3.connect(sys.argv[1])
conn.execute("UPDATE facts SET evidence_hash='0' WHERE subject='harga_beras' AND object='10'")
conn.commit()
conn.close()
PY
OUTT="$("$BIN" kg digest "$TMP/tamper.sqlite")"
if [ "$OUTT" = "$OUTA" ]; then
  FAIL=$((FAIL + 1)); echo "GAGAL BENCH_DIGEST tamper_ubah_digest (digest sama)"
else
  PASS=$((PASS + 1)); echo "BENCH_DIGEST tamper_ubah_digest OK"
fi

# 5) Fixture data nyata 50 fakta (World Bank SP.DYN.CBRT.IN), urutan normal vs terbalik.
"$BIN" kg init "$TMP/f1.sqlite" >/dev/null
"$BIN" kg init "$TMP/f2.sqlite" >/dev/null
ROWS=0
while IFS='|' read -r country year value; do
  [[ -z "${country// }" || "$country" == \#* ]] && continue
  country="$(printf '%s' "$country" | sed 's/^ *//; s/ *$//')"
  year="$(printf '%s' "$year" | sed 's/^ *//; s/ *$//')"
  value="$(printf '%s' "$value" | sed 's/^ *//; s/ *$//')"
  "$BIN" kg add "$TMP/f1.sqlite" "$country" crude_birth_rate_1dp "$year:$value" --source worldbank-SP.DYN.CBRT.IN --time 2026-12-16 >/dev/null
  ROWS=$((ROWS + 1))
done < fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt
while IFS='|' read -r country year value; do
  [[ -z "${country// }" || "$country" == \#* ]] && continue
  country="$(printf '%s' "$country" | sed 's/^ *//; s/ *$//')"
  year="$(printf '%s' "$year" | sed 's/^ *//; s/ *$//')"
  value="$(printf '%s' "$value" | sed 's/^ *//; s/ *$//')"
  "$BIN" kg add "$TMP/f2.sqlite" "$country" crude_birth_rate_1dp "$year:$value" --source worldbank-SP.DYN.CBRT.IN --time 2026-12-16 >/dev/null
done < <(grep -v '^#' fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt | tac)
expect_eq "fixture_50_baris" "50" "$ROWS"
OUTF="$("$BIN" kg digest "$TMP/f1.sqlite")"
OUTR="$("$BIN" kg digest "$TMP/f2.sqlite")"
expect "fixture_digest" "KG_DIGEST sha256=0b0506390216ad999b20776ab64e1db505944063b766d050a66acec2e7cb17a8 facts=50" "$OUTF"
expect_eq "fixture_urutan_terbalik" "$OUTF" "$OUTR"
OUT="$("$BIN" kg digest "$TMP/f1.sqlite" --expect 0b0506390216ad999b20776ab64e1db505944063b766d050a66acec2e7cb17a8)"
expect "fixture_expect_cocok" "KG_DIGEST_COCOK" "$OUT"

echo "DIGEST_RINGKASAN: $PASS lulus, $FAIL gagal"
if [ "$FAIL" -ne 0 ]; then
  exit 1
fi
echo "DIGEST_BENCH_OK checks=$PASS"
