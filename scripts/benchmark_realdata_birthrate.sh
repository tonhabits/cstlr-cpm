#!/usr/bin/env bash
# Benchmark data nyata CSTLR-CPM #4: tingkat kelahiran kasar (per 1.000 penduduk) 2019-2023 (1 desimal),
# sumber World Bank API indikator SP.DYN.CBRT.IN (lastupdated 2026-12-16). FAKTA, bukan simulasi.
# Pemakaian: bash scripts/benchmark_realdata_birthrate.sh [path-ke-binary]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${1:-$ROOT/target/release/cstlr}"
if [ ! -x "$BIN" ]; then
  echo "GAGAL: binary tidak ditemukan: $BIN"
  exit 1
fi
BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")"

TMP="$(mktemp -d "${TMPDIR:-/tmp}/cstlr-realdata4.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
cd "$ROOT"

PASS=0
FAIL=0
expect() {
  local name="$1" needle="$2" haystack="$3"
  if grep -qF -- "$needle" <<<"$haystack"; then
    PASS=$((PASS + 1))
    echo "BENCH_REALDATA4 $name OK"
  else
    FAIL=$((FAIL + 1))
    echo "GAGAL BENCH_REALDATA4 $name (tidak memuat: $needle)"
  fi
}

DB="$TMP/realdata.sqlite"
"$BIN" kg init "$DB" >/dev/null
ROWS=0
while IFS='|' read -r country year value; do
  [[ -z "${country// }" || "$country" == \#* ]] && continue
  country="$(printf '%s' "$country" | sed 's/^ *//; s/ *$//')"
  year="$(printf '%s' "$year" | sed 's/^ *//; s/ *$//')"
  value="$(printf '%s' "$value" | sed 's/^ *//; s/ *$//')"
  "$BIN" kg add "$DB" "$country" crude_birth_rate_1dp "$year:$value" --source worldbank-SP.DYN.CBRT.IN --time 2026-12-16 >/dev/null
  ROWS=$((ROWS + 1))
done < fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt

if [ "$ROWS" = "50" ]; then
  PASS=$((PASS + 1))
  echo "BENCH_REALDATA4 dataset_50_baris OK"
else
  FAIL=$((FAIL + 1))
  echo "GAGAL BENCH_REALDATA4 dataset_50_baris (dapat $ROWS)"
fi

OUT="$("$BIN" kg count "$DB")"
expect "kg_count_50" "KG_COUNT n=50" "$OUT"

OUT="$("$BIN" kg query "$DB" --predicate crude_birth_rate_1dp --subject Indonesia)"
expect "query_indonesia_5" "KG_QUERY rows=5" "$OUT"
expect "fakta_indonesia_2023" "Indonesia | crude_birth_rate_1dp | 2023:15.9 | worldbank-SP.DYN.CBRT.IN | 2026-12-16 |" "$OUT"

OUT="$("$BIN" kg query "$DB" --subject Nigeria)"
expect "fakta_nigeria_2019" "Nigeria | crude_birth_rate_1dp | 2019:34.7 | worldbank-SP.DYN.CBRT.IN | 2026-12-16 |" "$OUT"

OUT="$("$BIN" kg query "$DB" --predicate crude_birth_rate_1dp --subject "United Kingdom")"
expect "query_uk_5" "KG_QUERY rows=5" "$OUT"

OUT="$("$BIN" jsonl export "$DB" --out "$TMP/a.jsonl")"
expect "jsonl_export_50" "JSONL_EXPORT facts=50" "$OUT"
"$BIN" jsonl export "$DB" --out "$TMP/b.jsonl" >/dev/null
if cmp -s "$TMP/a.jsonl" "$TMP/b.jsonl"; then
  PASS=$((PASS + 1))
  echo "BENCH_REALDATA4 jsonl_ekspor_deterministik OK"
else
  FAIL=$((FAIL + 1))
  echo "GAGAL BENCH_REALDATA4 jsonl_ekspor_deterministik"
fi
EXPORT_SHA="$(sha256sum "$TMP/a.jsonl" | cut -d' ' -f1)"
if [ "$EXPORT_SHA" = "2637661a73b46dc6243ad7b5cb447de6fd28c17b4021419d5d1c495dd2610c4f" ]; then
  PASS=$((PASS + 1))
  echo "BENCH_REALDATA4 jsonl_sha256 OK"
else
  FAIL=$((FAIL + 1))
  echo "GAGAL BENCH_REALDATA4 jsonl_sha256 (sha=$EXPORT_SHA)"
fi

OUT="$("$BIN" jsonl import "$TMP/roundtrip.sqlite" "$TMP/a.jsonl")"
expect "jsonl_import_50" "JSONL_IMPORT facts=50 added=50 existed=0" "$OUT"
OUT="$("$BIN" jsonl import "$TMP/roundtrip.sqlite" "$TMP/a.jsonl")"
expect "jsonl_import_idempoten" "JSONL_IMPORT facts=50 added=0 existed=50" "$OUT"

OUT="$("$BIN" kg verify "$TMP/roundtrip.sqlite")"
expect "kg_verify_roundtrip" "KG_VERIFY_OK facts=50" "$OUT"

echo "REALDATA4_RINGKASAN: $PASS lulus, $FAIL gagal"
if [ "$FAIL" -ne 0 ]; then
  exit 1
fi
echo "REALDATA4_OK facts=50"
