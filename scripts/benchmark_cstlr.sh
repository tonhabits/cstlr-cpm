#!/usr/bin/env bash
# Benchmark deterministik CSTLR-CPM: 12 tugas tetap, keluaran harus sama persis lintas-run.
# Pemakaian: bash scripts/benchmark_cstlr.sh [path-ke-binary]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${1:-$ROOT/target/release/cstlr}"
if [ ! -x "$BIN" ]; then
  echo "GAGAL: binary tidak ditemukan: $BIN"
  exit 1
fi
BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")"

TMP="$(mktemp -d "${TMPDIR:-/tmp}/cstlr-bench.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
cd "$ROOT"

PASS=0
FAIL=0
expect() {
  local name="$1" needle="$2" haystack="$3"
  if grep -qF -- "$needle" <<<"$haystack"; then
    PASS=$((PASS + 1))
    echo "BENCH $name OK"
  else
    FAIL=$((FAIL + 1))
    echo "GAGAL BENCH $name (tidak memuat: $needle)"
  fi
}

OUT="$("$BIN" cs solve fixtures/csp_campaign.csp)"
expect "cs_campaign" "CS_OPTIMAL objective=20 nodes=89 backtracks=88" "$OUT"
OUT="$("$BIN" cs solve fixtures/csp_bench.csp)"
expect "cs_bench" "CS_OPTIMAL objective=30 nodes=314 backtracks=313" "$OUT"
expect "cs_bench_assignment" "a = 3" "$OUT"
OUT="$("$BIN" cs solve fixtures/csp_unsat.csp)"
expect "cs_unsat" "CS_UNSAT core=c1,c2 nodes=1 backtracks=0" "$OUT"
OUT="$("$BIN" datalog fixtures/datalog_sample.dl)"
expect "datalog" "DATALOG_OK facts=26 derived=19 strata=2" "$OUT"
OUT="$("$BIN" cfg derive fixtures/grammar_campaign.cfg --start CAPTION --seed 7)"
expect "cfg_derive" "CFG_DERIVED steps=5 leaves=4 seed=7 start=CAPTION text_sha256=bd73b03c8d7af7d09e299f833e6537921ecf7a140e9d7fac94424c37da57fdce" "$OUT"
OUT="$("$BIN" cfg derive-kg "$TMP/cfg.sqlite" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --source cstlr-bench --time 2027-01-01T00:00:00Z)"
expect "cfg_derive_kg" "CFG_KG facts=10 added=10 existed=0" "$OUT"
OUT="$("$BIN" av synth fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/av.wav")"
expect "av_synth" "AV_SYNTH tokens=4 samples=6400 rate=8000 token_ms=200 duration_ms=800 wav_sha256=63bf740849e72637ea01455ed3f1ed03091e730e18f2f5ba7c5c863f77b7b24c" "$OUT"
expect "av_written" "AV_WRITTEN path=$TMP/av.wav bytes=12844" "$OUT"
OUT="$("$BIN" tlr kg-load fixtures/tlr_sample.tsv "$TMP/tlr.sqlite" --source cstlr-bench --time 2027-01-01T00:00:00Z)"
expect "tlr_kg_load" "TLR_KG_LOAD facts=45 added=45 existed=0" "$OUT"
"$BIN" tlr analyze-kg "$TMP/tlr.sqlite" > "$TMP/akg.jsonl"
AKG_SHA="$(sha256sum "$TMP/akg.jsonl" | cut -d' ' -f1)"
if [ "$AKG_SHA" = "39b37d79d301a40999e90fd652f25c28dabf71d70c6cb6ba7c840999d4fd0913" ]; then
  PASS=$((PASS + 1))
  echo "BENCH tlr_analyze_kg OK"
else
  FAIL=$((FAIL + 1))
  echo "GAGAL BENCH tlr_analyze_kg (sha=$AKG_SHA)"
fi
"$BIN" tlr to-kg fixtures/tlr_sample.tsv "$TMP/t2.sqlite" --source cstlr-bench --time 2027-01-01T00:00:00Z >/dev/null
"$BIN" jsonl export "$TMP/t2.sqlite" --out "$TMP/f.jsonl" >/dev/null
OUT="$("$BIN" jsonl import "$TMP/t3.sqlite" "$TMP/f.jsonl")"
expect "jsonl_roundtrip" "JSONL_IMPORT facts=18 added=18 existed=0" "$OUT"

"$BIN" kg init "$TMP/ground.db" >/dev/null
"$BIN" kg import "$TMP/ground.db" fixtures/grounding_facts.txt >/dev/null
OUT="$("$BIN" cfg derive-grounded "$TMP/ground.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7)"
expect "cfg_grounded" "CFG_GROUNDED facts=13 terminals=14 alternatives=14" "$OUT"
expect "cfg_grounded_text" "CFG_DERIVED steps=5 leaves=4 seed=7 start=CAPTION text_sha256=bd73b03c8d7af7d09e299f833e6537921ecf7a140e9d7fac94424c37da57fdce" "$OUT"
OUT="$("$BIN" av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/frame.pgm")"
expect "av_frame" "AV_FRAME width=64 height=64 pixels=4096 cell=8 seed=7 noise_seed=13651448669608277975 text_sha256=bd73b03c8d7af7d09e299f833e6537921ecf7a140e9d7fac94424c37da57fdce pgm_sha256=0d2ca968194444e66f98c801a2fb4ae82b776aa6392737c32135f02e7c76f64a" "$OUT"
expect "av_frame_written" "AV_WRITTEN path=$TMP/frame.pgm bytes=4109" "$OUT"

echo "BENCH_RINGKASAN: $PASS lulus, $FAIL gagal"
if [ "$FAIL" -ne 0 ]; then
  exit 1
fi
echo "BENCH_OK tasks=12"
