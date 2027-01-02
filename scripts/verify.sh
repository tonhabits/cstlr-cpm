#!/usr/bin/env bash
# Verifikasi penuh CSTLR-CPM: build, unit test, acceptance CLI, determinisme, LTC gate CLI.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT"

echo "== CSTLR-CPM verify =="
echo "-- build release (std-only, tanpa crate eksternal)"
cargo build --release --locked

echo "-- unit test workspace"
cargo test --workspace --locked

echo "-- acceptance CLI"
bash tests/accept.sh target/release/cstlr

echo "-- benchmark deterministik"
bash scripts/benchmark_cstlr.sh target/release/cstlr

echo "-- benchmark data nyata (World Bank IT.NET.BBND.P2)"
bash scripts/benchmark_realdata.sh target/release/cstlr

echo "-- benchmark data nyata #2 (World Bank IT.NET.USER.ZS)"
bash scripts/benchmark_realdata_internet.sh target/release/cstlr

echo "-- benchmark data nyata #3 (World Bank AG.LND.AGRI.ZS)"
bash scripts/benchmark_realdata_agriland.sh target/release/cstlr

echo "-- benchmark data nyata #4 (World Bank SP.DYN.CBRT.IN)"
bash scripts/benchmark_realdata_birthrate.sh target/release/cstlr

echo "-- benchmark kg digest (sidik KG deterministik)"
bash scripts/benchmark_digest.sh target/release/cstlr

echo "-- determinisme lintas-run"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/cstlr-verify.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
./target/release/cstlr trace-demo > "$TMP/trace_a.jsonl"
./target/release/cstlr trace-demo > "$TMP/trace_b.jsonl"
cmp "$TMP/trace_a.jsonl" "$TMP/trace_b.jsonl"
./target/release/cstlr tlr analyze fixtures/tlr_sample.tsv > "$TMP/tlr_a.jsonl"
./target/release/cstlr tlr analyze fixtures/tlr_sample.tsv > "$TMP/tlr_b.jsonl"
cmp "$TMP/tlr_a.jsonl" "$TMP/tlr_b.jsonl"
./target/release/cstlr datalog fixtures/datalog_sample.dl > "$TMP/datalog_a.txt"
./target/release/cstlr datalog fixtures/datalog_sample.dl > "$TMP/datalog_b.txt"
cmp "$TMP/datalog_a.txt" "$TMP/datalog_b.txt"
./target/release/cstlr cs solve fixtures/csp_campaign.csp > "$TMP/cs_a.txt"
./target/release/cstlr cs solve fixtures/csp_campaign.csp > "$TMP/cs_b.txt"
cmp "$TMP/cs_a.txt" "$TMP/cs_b.txt"
./target/release/cstlr cfg derive fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --tree > "$TMP/cfg_a.txt"
./target/release/cstlr cfg derive fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --tree > "$TMP/cfg_b.txt"
cmp "$TMP/cfg_a.txt" "$TMP/cfg_b.txt"
./target/release/cstlr cfg derive-kg "$TMP/kg_a.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --source cstlr-cpm --time 2027-01-01T00:00:00Z --tree > "$TMP/cfgkg_a.txt"
./target/release/cstlr cfg derive-kg "$TMP/kg_b.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --source cstlr-cpm --time 2027-01-01T00:00:00Z --tree > "$TMP/cfgkg_b.txt"
cmp "$TMP/cfgkg_a.txt" "$TMP/cfgkg_b.txt"
./target/release/cstlr jsonl export "$TMP/kg_a.db" --out "$TMP/kg_a.jsonl" >/dev/null
./target/release/cstlr jsonl export "$TMP/kg_b.db" --out "$TMP/kg_b.jsonl" >/dev/null
cmp "$TMP/kg_a.jsonl" "$TMP/kg_b.jsonl"
./target/release/cstlr kg init "$TMP/ground_a.db" >/dev/null
./target/release/cstlr kg import "$TMP/ground_a.db" fixtures/grounding_facts.txt >/dev/null
./target/release/cstlr cfg derive-grounded "$TMP/ground_a.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --tree > "$TMP/grd_a.txt"
./target/release/cstlr cfg derive-grounded "$TMP/ground_a.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --tree > "$TMP/grd_b.txt"
cmp "$TMP/grd_a.txt" "$TMP/grd_b.txt"
./target/release/cstlr tlr kg-load fixtures/tlr_sample.tsv "$TMP/tlrkg_a.db" --source cstlr-verify --time 2027-01-01T00:00:00Z > "$TMP/tlrkg_load_a.txt"
./target/release/cstlr tlr kg-load fixtures/tlr_sample.tsv "$TMP/tlrkg_b.db" --source cstlr-verify --time 2027-01-01T00:00:00Z > "$TMP/tlrkg_load_b.txt"
cmp "$TMP/tlrkg_load_a.txt" "$TMP/tlrkg_load_b.txt"
./target/release/cstlr tlr analyze-kg "$TMP/tlrkg_a.db" > "$TMP/tlrkg_a.jsonl"
./target/release/cstlr tlr analyze-kg "$TMP/tlrkg_b.db" > "$TMP/tlrkg_b.jsonl"
cmp "$TMP/tlrkg_a.jsonl" "$TMP/tlrkg_b.jsonl"
./target/release/cstlr tlr analyze fixtures/tlr_sample.tsv > "$TMP/tlr_tsv.jsonl"
cmp "$TMP/tlr_tsv.jsonl" "$TMP/tlrkg_a.jsonl"
./target/release/cstlr av synth fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/av_a.wav" > "$TMP/av_a.txt"
./target/release/cstlr av synth fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/av_b.wav" > "$TMP/av_b.txt"
cmp "$TMP/av_a.wav" "$TMP/av_b.wav"
cmp <(head -2 "$TMP/av_a.txt") <(head -2 "$TMP/av_b.txt")
echo "DETERMINISME_OK trace=$(sha256sum "$TMP/trace_a.jsonl" | cut -d' ' -f1) tlr=$(sha256sum "$TMP/tlr_a.jsonl" | cut -d' ' -f1) datalog=$(sha256sum "$TMP/datalog_a.txt" | cut -d' ' -f1) cs=$(sha256sum "$TMP/cs_a.txt" | cut -d' ' -f1) cfg=$(sha256sum "$TMP/cfg_a.txt" | cut -d' ' -f1) cfgkg=$(sha256sum "$TMP/cfgkg_a.txt" | cut -d' ' -f1) av=$(sha256sum "$TMP/av_a.wav" | cut -d' ' -f1) tlrkg=$(sha256sum "$TMP/tlrkg_a.jsonl" | cut -d' ' -f1) grd=$(sha256sum "$TMP/grd_a.txt" | cut -d' ' -f1)"

echo "-- LTC gate CLI tersedia"
python3 scripts/ltc_gate.py --help >/dev/null
echo "LTC_GATE_CLI_OK"

echo "VERIFIKASI LULUS (CSTLR-CPM v0.8.0)"
