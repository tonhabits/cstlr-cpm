#!/usr/bin/env bash
# Tes acceptance CLI CSTLR-CPM. Pemakaian: bash tests/accept.sh [path-ke-binary]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${1:-$ROOT/target/release/cstlr}"
if [ ! -x "$BIN" ]; then
  echo "GAGAL: binary tidak ditemukan: $BIN"
  exit 1
fi
BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")"

TMP="$(mktemp -d "${TMPDIR:-/tmp}/cstlr-accept.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

PASS=0
FAIL=0

ok() { PASS=$((PASS + 1)); echo "LULUS: $1"; }
bad() { FAIL=$((FAIL + 1)); echo "GAGAL: $1"; }

check_eq() {
  local name="$1" expected="$2" actual="$3"
  if [ "$expected" = "$actual" ]; then ok "$name"; else bad "$name (harap=$expected dapat=$actual)"; fi
}

check_contains() {
  local name="$1" needle="$2" haystack="$3"
  if grep -qF -- "$needle" <<<"$haystack"; then ok "$name"; else bad "$name (tidak memuat: $needle)"; fi
}

check_exit() {
  local name="$1" expected="$2" actual="$3"
  if [ "$expected" = "$actual" ]; then ok "$name"; else bad "$name (exit harap=$expected dapat=$actual)"; fi
}

cd "$ROOT"

# 1. version & help
OUT="$("$BIN" version)"
check_eq "version" "cstlr 0.9.0" "$OUT"
OUT="$("$BIN" --help)"
check_contains "help memuat pemakaian" "Pemakaian:" "$OUT"

# 2. sha256 vektor NIST
check_eq "hash abc" "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" "$("$BIN" hash abc)"
check_eq "hash kosong" "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855" "$("$BIN" hash "")"
printf 'abc' > "$TMP/abc.bin"
check_eq "hash-file" "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad" "$("$BIN" hash-file "$TMP/abc.bin")"

# 3. proof trace deterministik + verifikasi + tamper
"$BIN" trace-demo > "$TMP/demo1.jsonl"
"$BIN" trace-demo > "$TMP/demo2.jsonl"
check_eq "trace-demo deterministik" "$(sha256sum "$TMP/demo1.jsonl" | cut -d' ' -f1)" "$(sha256sum "$TMP/demo2.jsonl" | cut -d' ' -f1)"
check_eq "trace-demo 6 langkah" "6" "$(wc -l < "$TMP/demo1.jsonl" | tr -d ' ')"
OUT="$("$BIN" verify-trace "$TMP/demo1.jsonl")"
check_contains "verify-trace OK" "TRACE_OK steps=6 head=" "$OUT"
OUT="$("$BIN" trace-demo --out "$TMP/out.jsonl")"
check_contains "trace-demo --out" "TRACE_WRITTEN steps=6 head=" "$OUT"
check_eq "trace-demo --out identik stdout" "$(sha256sum "$TMP/demo1.jsonl" | cut -d' ' -f1)" "$(sha256sum "$TMP/out.jsonl" | cut -d' ' -f1)"
sed 's/fakta: harga beras/fakta: harga beras palsu/' "$TMP/demo1.jsonl" > "$TMP/tamper.jsonl"
set +e
OUT="$("$BIN" verify-trace "$TMP/tamper.jsonl" 2>&1)"
RC=$?
set -e
check_exit "verify-trace tolak tamper" "1" "$RC"
check_contains "verify-trace pesan tamper" "TRACE_INVALID:" "$OUT"
HEAD_FULL="$("$BIN" verify-trace "$TMP/demo1.jsonl" | sed -n 's/^TRACE_OK steps=6 head=//p')"
check_eq "verify-trace --head cocok" "TRACE_OK steps=6 head=$HEAD_FULL" "$("$BIN" verify-trace "$TMP/demo1.jsonl" --head "$HEAD_FULL")"
head -n 3 "$TMP/demo1.jsonl" > "$TMP/trunc.jsonl"
set +e
OUT="$("$BIN" verify-trace "$TMP/trunc.jsonl" --head "$HEAD_FULL" 2>&1)"
RC=$?
set -e
check_exit "verify-trace tolak rantai terpotong (head mismatch)" "1" "$RC"
check_contains "verify-trace pesan head mismatch" "TRACE_INVALID: head " "$OUT"
sed 's/"seq":1,/"seq":1x/' "$TMP/demo1.jsonl" > "$TMP/rusak.jsonl"
set +e
"$BIN" verify-trace "$TMP/rusak.jsonl" >/dev/null 2>&1
RC=$?
set -e
check_exit "verify-trace tolak JSONL rusak" "1" "$RC"

# 4. knowledge graph SQLite
DB="$TMP/kg.sqlite"
OUT="$("$BIN" kg init "$DB")"
check_eq "kg init" "KG_OK db=$DB schema=1 facts=0" "$OUT"
OUT="$("$BIN" kg add "$DB" hujan menyebabkan permukaan_basah --source bmkg --time 2026-12-31)"
check_contains "kg add FACT_ADDED" "FACT_ADDED hujan | menyebabkan | permukaan_basah | bmkg | 2026-12-31 | " "$OUT"
HASH_ADDED="$(printf '%s' "$OUT" | awk -F' \\| ' '{print $6}')"
check_eq "kg evidence_hash 64 hex" "64" "${#HASH_ADDED}"
OUT="$("$BIN" kg add "$DB" hujan menyebabkan permukaan_basah --source bmkg --time 2026-12-31)"
check_contains "kg add duplikat FACT_EXISTS" "FACT_EXISTS" "$OUT"
check_eq "kg count setelah add" "KG_COUNT n=1" "$("$BIN" kg count "$DB")"
OUT="$("$BIN" kg import "$DB" fixtures/facts_sample.txt)"
check_eq "kg import" "KG_IMPORT added=5 existed=0" "$OUT"
OUT="$("$BIN" kg import "$DB" fixtures/facts_sample.txt)"
check_eq "kg import ulang idempoten" "KG_IMPORT added=0 existed=5" "$OUT"
check_eq "kg count total" "KG_COUNT n=6" "$("$BIN" kg count "$DB")"
OUT="$("$BIN" kg query "$DB" --subject harga_beras)"
check_contains "kg query subject" "KG_QUERY rows=4" "$OUT"
OUT="$("$BIN" kg query "$DB" --predicate naik)"
check_contains "kg query predicate" "KG_QUERY rows=3" "$OUT"
OUT="$("$BIN" kg query "$DB")"
check_contains "kg query semua" "KG_QUERY rows=6" "$OUT"
"$BIN" kg query "$DB" > "$TMP/q1.txt"
"$BIN" kg query "$DB" > "$TMP/q2.txt"
check_eq "kg query deterministik" "$(sha256sum "$TMP/q1.txt" | cut -d' ' -f1)" "$(sha256sum "$TMP/q2.txt" | cut -d' ' -f1)"
printf 'a | b | c\n' > "$TMP/bad_facts.txt"
set +e
"$BIN" kg import "$DB" "$TMP/bad_facts.txt" >/dev/null 2>&1
RC=$?
set -e
check_exit "kg import tolak baris invalid" "1" "$RC"
check_eq "kg tetap 6 setelah import gagal" "KG_COUNT n=6" "$("$BIN" kg count "$DB")"

# 5. TLR analyze deterministik
"$BIN" tlr analyze fixtures/tlr_sample.tsv > "$TMP/tlr1.jsonl"
"$BIN" tlr analyze fixtures/tlr_sample.tsv > "$TMP/tlr2.jsonl"
check_eq "tlr deterministik" "$(sha256sum "$TMP/tlr1.jsonl" | cut -d' ' -f1)" "$(sha256sum "$TMP/tlr2.jsonl" | cut -d' ' -f1)"
check_eq "tlr 3 keyword" "3" "$(wc -l < "$TMP/tlr1.jsonl" | tr -d ' ')"
LINE_BERAS="$(grep '"keyword":"beras"' "$TMP/tlr1.jsonl")"
check_contains "tlr beras validated" '"validated":true' "$LINE_BERAS"
check_contains "tlr beras burst jendela 5..8" '"burst_levels":"000001111000"' "$LINE_BERAS"
check_contains "tlr beras accepted" '"accepted":true' "$LINE_BERAS"
check_contains "tlr beras sumber" '"sources":["a","b"]' "$LINE_BERAS"
LINE_SLOPPY="$(grep '"keyword":"sloppy"' "$TMP/tlr1.jsonl")"
check_contains "tlr sloppy ditolak anti-slop" '"accepted":false' "$LINE_SLOPPY"
check_contains "tlr sloppy alasan ttr" 'ttr rendah' "$LINE_SLOPPY"
LINE_SEPI="$(grep '"keyword":"sepi"' "$TMP/tlr1.jsonl")"
check_contains "tlr sepi tidak tervalidasi" '"validated":false' "$LINE_SEPI"
OUT="$("$BIN" tlr analyze fixtures/tlr_sample.tsv --z-min 0.9)"
LINE_BERAS2="$(printf '%s\n' "$OUT" | grep '"keyword":"beras"')"
check_contains "tlr z-min ketat menolak beras" '"validated":false' "$LINE_BERAS2"
set +e
"$BIN" tlr analyze "$TMP/tidak-ada.tsv" >/dev/null 2>&1
RC=$?
set -e
check_exit "tlr berkas hilang exit 1" "1" "$RC"
set +e
"$BIN" perintah-tidak-ada >/dev/null 2>&1
RC=$?
set -e
check_exit "perintah tidak dikenal exit 2" "2" "$RC"

# 6. Datalog semi-naive + negasi terstratifikasi
"$BIN" datalog fixtures/datalog_sample.dl > "$TMP/dl1.txt"
"$BIN" datalog fixtures/datalog_sample.dl > "$TMP/dl2.txt"
check_eq "datalog deterministik" "$(sha256sum "$TMP/dl1.txt" | cut -d' ' -f1)" "$(sha256sum "$TMP/dl2.txt" | cut -d' ' -f1)"
check_eq "datalog 26 fakta + ringkasan" "27" "$(wc -l < "$TMP/dl1.txt" | tr -d ' ')"
check_contains "datalog ringkasan" "DATALOG_OK facts=26 derived=19 strata=2" "$(cat "$TMP/dl1.txt")"
check_contains "datalog reachable(a, d)" "reachable(a, d)." "$(cat "$TMP/dl1.txt")"
check_contains "datalog root(b)" "root(b)." "$(cat "$TMP/dl1.txt")"
check_contains "datalog unreachable(a, a)" "unreachable(a, a)." "$(cat "$TMP/dl1.txt")"
check_contains "datalog unreachable(d, a)" "unreachable(d, a)." "$(cat "$TMP/dl1.txt")"
if grep -qF "unreachable(a, d)." "$TMP/dl1.txt"; then bad "datalog reachable tidak boleh unreachable"; else ok "datalog reachable tidak unreachable"; fi
OUT="$("$BIN" datalog fixtures/datalog_sample.dl --derived)"
check_contains "datalog --derived memuat turunan" "unreachable(d, d)." "$OUT"
if grep -qF "edge(a, b)." <<<"$OUT"; then bad "datalog --derived tanpa fakta EDB"; else ok "datalog --derived tanpa fakta EDB"; fi
set +e
OUT="$("$BIN" datalog fixtures/datalog_unstratified.dl 2>&1)"
RC=$?
set -e
check_exit "datalog tolak program tidak terstratifikasi" "2" "$RC"
check_contains "datalog pesan tidak terstratifikasi" "DATALOG_INVALID: program tidak terstratifikasi" "$OUT"
printf 'p(a).\nq(X, Y) :- p(X).\n' > "$TMP/unsafe.dl"
set +e
OUT="$("$BIN" datalog "$TMP/unsafe.dl" 2>&1)"
RC=$?
set -e
check_exit "datalog tolak variabel head tidak terikat" "2" "$RC"
check_contains "datalog pesan variabel tidak terikat" "tidak terikat" "$OUT"
set +e
"$BIN" datalog "$TMP/tidak-ada.dl" >/dev/null 2>&1
RC=$?
set -e
check_exit "datalog berkas hilang exit 1" "1" "$RC"

# 7. Aturan TLR -> KG
TLRDB="$TMP/tlr_kg.sqlite"
OUT="$("$BIN" tlr to-kg fixtures/tlr_sample.tsv "$TLRDB" --source tlr --time 2026-12-31)"
check_eq "tlr to-kg impor" "TLR_KG facts=18 added=18 existed=0" "$OUT"
OUT="$("$BIN" tlr to-kg fixtures/tlr_sample.tsv "$TLRDB" --source tlr --time 2026-12-31)"
check_eq "tlr to-kg idempoten" "TLR_KG facts=18 added=0 existed=18" "$OUT"
check_eq "tlr to-kg kg count" "KG_COUNT n=18" "$("$BIN" kg count "$TLRDB")"
OUT="$("$BIN" kg query "$TLRDB" --subject beras)"
check_contains "tlr to-kg beras 6 fakta" "KG_QUERY rows=6" "$OUT"
check_contains "tlr to-kg beras accepted" "beras | trend_accepted | true | tlr | 2026-12-31 | " "$OUT"
check_contains "tlr to-kg beras burst" "beras | trend_burst | 000001111000 | tlr | 2026-12-31 | " "$OUT"
check_contains "tlr to-kg beras evidence" "beras | trend_evidence | b9794bb3b555d4c1e644777cf086ad9b3048137476936663d3a4e56800a26f1a | " "$OUT"
OUT="$("$BIN" kg query "$TLRDB" --predicate trend_accepted)"
check_contains "tlr to-kg trend_accepted 3 baris" "KG_QUERY rows=3" "$OUT"
check_contains "tlr to-kg sloppy ditolak" "sloppy | trend_accepted | false | tlr | 2026-12-31 | " "$OUT"
OUT="$("$BIN" kg query "$TLRDB" --predicate trend_max_z)"
check_contains "tlr to-kg max_z beras" "beras | trend_max_z | 0.8429 | tlr | 2026-12-31 | " "$OUT"
set +e
OUT="$("$BIN" tlr to-kg fixtures/tlr_sample.tsv "$TMP/tlr2.sqlite" 2>&1)"
RC=$?
set -e
check_exit "tlr to-kg tanpa --source exit 2" "2" "$RC"
check_contains "tlr to-kg pesan --source" "wajib --source" "$OUT"
set +e
OUT="$("$BIN" tlr to-kg fixtures/tlr_sample.tsv "$TMP/tlr3.sqlite" --source 'bad|src' --time t0 2>&1)"
RC=$?
set -e
check_exit "tlr to-kg tolak source invalid" "1" "$RC"
check_contains "tlr to-kg pesan source invalid" "terlarang" "$OUT"
check_eq "tlr to-kg db tetap 18" "KG_COUNT n=18" "$("$BIN" kg count "$TLRDB")"

# 8. Ekspor/impor JSONL (cstlr + jembatan red-bean-1/red-bean-3)
JSONL="$TMP/facts.jsonl"
OUT="$("$BIN" jsonl export "$TLRDB" --out "$JSONL")"
check_contains "jsonl export --out ringkasan" "JSONL_EXPORT facts=18 path=$JSONL" "$OUT"
check_eq "jsonl export 18 baris" "18" "$(wc -l < "$JSONL" | tr -d ' ')"
check_contains "jsonl export baris kanonik" '{"subject":"beras","predicate":"trend_accepted","object":"true","source":"tlr","time":"2026-12-31","evidence_hash":"e9920124e4604d746c25e7497cac60f25009411e6ceed34eee65a9f391638787"}' "$(head -n 1 "$JSONL")"
"$BIN" jsonl export "$TLRDB" 2>/dev/null > "$TMP/stdout.jsonl"
check_eq "jsonl export stdout identik berkas" "$(sha256sum "$JSONL" | cut -d' ' -f1)" "$(sha256sum "$TMP/stdout.jsonl" | cut -d' ' -f1)"
"$BIN" jsonl export "$TLRDB" --predicate trend_accepted 2>/dev/null > "$TMP/acc.jsonl"
check_eq "jsonl export filter predicate 3 baris" "3" "$(wc -l < "$TMP/acc.jsonl" | tr -d ' ')"
check_contains "jsonl export filter beras" '"subject":"beras","predicate":"trend_accepted","object":"true"' "$(cat "$TMP/acc.jsonl")"
IMPDB="$TMP/jsonl_import.sqlite"
OUT="$("$BIN" jsonl import "$IMPDB" "$JSONL")"
check_eq "jsonl import baru" "JSONL_IMPORT facts=18 added=18 existed=0" "$OUT"
OUT="$("$BIN" jsonl import "$IMPDB" "$JSONL")"
check_eq "jsonl import ulang idempoten" "JSONL_IMPORT facts=18 added=0 existed=18" "$OUT"
check_eq "jsonl import kg count" "KG_COUNT n=18" "$("$BIN" kg count "$IMPDB")"
check_contains "jsonl import query beras" "KG_QUERY rows=6" "$("$BIN" kg query "$IMPDB" --subject beras)"
sed 's/"evidence_hash":"[0-9a-f]*"/"evidence_hash":"0000000000000000000000000000000000000000000000000000000000000000"/' "$JSONL" > "$TMP/bad_hash.jsonl"
set +e
OUT="$("$BIN" jsonl import "$TMP/jsonl_bad.sqlite" "$TMP/bad_hash.jsonl" 2>&1)"
RC=$?
set -e
check_exit "jsonl import tolak evidence_hash palsu" "2" "$RC"
check_contains "jsonl import pesan hash" "JSONL_INVALID: baris 1: evidence_hash tidak cocok" "$OUT"
OUT="$("$BIN" jsonl import "$IMPDB" fixtures/rb1_facts.jsonl --format rb1 --source rb1 --time t0)"
check_eq "jsonl import rb1" "JSONL_IMPORT facts=3 added=3 existed=0" "$OUT"
OUT="$("$BIN" kg query "$IMPDB" --predicate rb1_fact)"
check_contains "jsonl rb1 query 3" "KG_QUERY rows=3" "$OUT"
check_contains "jsonl rb1 fakta jumlahkan" "jumlahkan | rb1_fact | 2 3 4 | rb1 | t0 | " "$OUT"
OUT="$("$BIN" jsonl import "$IMPDB" fixtures/rb3_knowledge.jsonl --format rb3 --source rb3 --time t0)"
check_eq "jsonl import rb3" "JSONL_IMPORT facts=3 added=3 existed=0" "$OUT"
OUT="$("$BIN" kg query "$IMPDB" --predicate rb3_rule)"
check_contains "jsonl rb3 rule" "logic:can-fly | rb3_rule | biology:bird,logic:has-wings | rb3 | t0 | " "$OUT"
check_contains "jsonl rb3 fact 2" "KG_QUERY rows=2" "$("$BIN" kg query "$IMPDB" --predicate rb3_fact)"
set +e
OUT="$("$BIN" jsonl import "$TMP/jsonl_x.sqlite" fixtures/rb1_facts.jsonl --format rb1 2>&1)"
RC=$?
set -e
check_exit "jsonl import rb1 tanpa source/time exit 2" "2" "$RC"
check_contains "jsonl import pesan source/time" "wajib --source dan --time" "$OUT"

# 9. CSP solver deterministik (cs solve)
OUT="$("$BIN" cs solve fixtures/csp_campaign.csp)"
check_contains "cs campaign optimal" "CS_OPTIMAL objective=20 nodes=89 backtracks=88" "$OUT"
check_contains "cs campaign topik" "topik = 3" "$OUT"
check_contains "cs campaign format" "format = 1" "$OUT"
check_contains "cs campaign kanal" "kanal = 3" "$OUT"
check_contains "cs campaign jadwal" "jadwal = 5" "$OUT"
check_contains "cs campaign anggaran" "anggaran = 1" "$OUT"
OUT="$("$BIN" cs solve fixtures/csp_unsat.csp)"
check_contains "cs unsat core minimal" "CS_UNSAT core=c1,c2 nodes=1 backtracks=0" "$OUT"
printf 'var x = 2, 4\nvar y = 1..3\nconstraint lin x + y == 5\nobjective min x + y\n' > "$TMP/min.csp"
OUT="$("$BIN" cs solve "$TMP/min.csp")"
check_contains "cs min optimal" "CS_OPTIMAL objective=5 " "$OUT"
check_contains "cs min x" "x = 2" "$OUT"
check_contains "cs min y" "y = 3" "$OUT"
printf 'var x = 2, 4\nvar y = 1..3\nconstraint lin x + y == 5\n' > "$TMP/sat.csp"
OUT="$("$BIN" cs solve "$TMP/sat.csp")"
check_contains "cs sat tanpa objective" "CS_SAT nodes=" "$OUT"
printf 'var x = 1..3\nconstraint neq x y\n' > "$TMP/bad.csp"
set +e
OUT="$("$BIN" cs solve "$TMP/bad.csp" 2>&1)"
RC=$?
set -e
check_exit "cs invalid exit 2" "2" "$RC"
check_contains "cs invalid pesan" "CS_INVALID: variabel tidak terdefinisi: y" "$OUT"
set +e
OUT="$("$BIN" cs solve "$TMP/tidak-ada.csp" 2>&1)"
RC=$?
set -e
check_exit "cs berkas hilang exit 1" "1" "$RC"
set +e
OUT="$("$BIN" cs 2>&1)"
RC=$?
set -e
check_exit "cs tanpa subperintah exit 2" "2" "$RC"
check_contains "cs pesan subperintah" "cs butuh subperintah" "$OUT"

# 10. CFG engine deterministik (cfg derive)
OUT="$("$BIN" cfg derive fixtures/grammar_campaign.cfg --start HEADLINE --seed 1 --tree)"
check_contains "cfg tree root" "HEADLINE [alt 2]" "$OUT"
check_contains "cfg seed1 text" "CFG_TEXT digital terbaru" "$OUT"
check_contains "cfg seed1 summary" "CFG_DERIVED steps=3 leaves=2 seed=1 start=HEADLINE text_sha256=a2b84e16e81cf711afb99a22edad2293a9f295fba1ba4e20555df1b22780339a" "$OUT"
OUT="$("$BIN" cfg derive fixtures/grammar_campaign.cfg --start CAPTION --seed 7)"
check_contains "cfg caption seed7" "CFG_TEXT kesehatan naik baca selengkapnya" "$OUT"
check_contains "cfg caption summary" "CFG_DERIVED steps=5 leaves=4 seed=7 start=CAPTION text_sha256=bd73b03c8d7af7d09e299f833e6537921ecf7a140e9d7fac94424c37da57fdce" "$OUT"
OUT="$("$BIN" cfg derive fixtures/grammar_campaign.cfg --start HEADLINE --seed 2)"
check_contains "cfg seed2 beda" "CFG_TEXT kesehatan naik" "$OUT"
printf 'A -> A A | A\n' > "$TMP/recur.cfg"
set +e
OUT="$("$BIN" cfg derive "$TMP/recur.cfg" --start A --seed 0 --max-depth 8 2>&1)"
RC=$?
set -e
check_exit "cfg rekursi exit 2" "2" "$RC"
check_contains "cfg rekursi pesan" "CFG_INVALID:" "$OUT"
set +e
OUT="$("$BIN" cfg derive fixtures/grammar_campaign.cfg --start TIDAK_ADA 2>&1)"
RC=$?
set -e
check_exit "cfg start invalid exit 2" "2" "$RC"
check_contains "cfg start pesan" "start symbol tidak terdefinisi" "$OUT"
printf 'A -> B\n' > "$TMP/undef.cfg"
set +e
OUT="$("$BIN" cfg derive "$TMP/undef.cfg" 2>&1)"
RC=$?
set -e
check_exit "cfg nonterminal undef exit 2" "2" "$RC"
check_contains "cfg nonterminal pesan" "nonterminal tidak terdefinisi: B" "$OUT"
set +e
OUT="$("$BIN" cfg derive "$TMP/tidak-ada.cfg" 2>&1)"
RC=$?
set -e
check_exit "cfg berkas hilang exit 1" "1" "$RC"
set +e
OUT="$("$BIN" cfg 2>&1)"
RC=$?
set -e
check_exit "cfg tanpa subperintah exit 2" "2" "$RC"

# 11. Integrasi KG -> CFG (provenance)
"$BIN" kg init "$TMP/cfgkg.db" >/dev/null
OUT="$("$BIN" cfg derive-kg "$TMP/cfgkg.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --source cstlr-cpm --time 2027-01-01T00:00:00Z --tree)"
check_contains "cfgkg tree root" "CAPTION [alt 1]" "$OUT"
check_contains "cfgkg text" "CFG_TEXT kesehatan naik baca selengkapnya" "$OUT"
check_contains "cfgkg summary" "CFG_KG facts=10 added=10 existed=0" "$OUT"
OUT="$("$BIN" cfg derive-kg "$TMP/cfgkg.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --source cstlr-cpm --time 2027-01-01T00:00:00Z)"
check_contains "cfgkg idempoten" "CFG_KG facts=10 added=0 existed=10" "$OUT"
check_eq "cfgkg count" "KG_COUNT n=10" "$("$BIN" kg count "$TMP/cfgkg.db")"
OUT="$("$BIN" kg query "$TMP/cfgkg.db" --predicate cpm_node)"
check_contains "cfgkg node root" "bd73b03c8d7af7d09e299f833e6537921ecf7a140e9d7fac94424c37da57fdce | cpm_node | 1:CAPTION:alt1:d0 | cstlr-cpm | 2027-01-01T00:00:00Z |" "$OUT"
check_contains "cfgkg node topik" "| cpm_node | 3:TOPIK:alt3:d2 |" "$OUT"
check_contains "cfgkg 5 node" "KG_QUERY rows=5" "$OUT"
OUT="$("$BIN" kg query "$TMP/cfgkg.db" --predicate cpm_text)"
check_contains "cfgkg text fact" "| cpm_text | kesehatan naik baca selengkapnya | cstlr-cpm | 2027-01-01T00:00:00Z |" "$OUT"
OUT="$("$BIN" kg query "$TMP/cfgkg.db" --predicate cpm_seed)"
check_contains "cfgkg seed fact" "| cpm_seed | 7 |" "$OUT"
OUT="$("$BIN" cfg derive-kg "$TMP/cfgkg.db" fixtures/grammar_campaign.cfg --start HEADLINE --seed 1 --source cstlr-cpm --time 2027-01-01T00:00:00Z)"
check_contains "cfgkg seed1" "CFG_KG facts=8 added=8 existed=0" "$OUT"
check_eq "cfgkg count dua turunan" "KG_COUNT n=18" "$("$BIN" kg count "$TMP/cfgkg.db")"
"$BIN" jsonl export "$TMP/cfgkg.db" --out "$TMP/cfgkg.jsonl" >/dev/null
check_eq "cfgkg jsonl 18 baris" "18" "$(wc -l < "$TMP/cfgkg.jsonl" | tr -d ' ')"
set +e
OUT="$("$BIN" cfg derive-kg "$TMP/cfgkg.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --time 2027-01-01T00:00:00Z 2>&1)"
RC=$?
set -e
check_exit "cfgkg tanpa source exit 2" "2" "$RC"
check_contains "cfgkg tanpa source pesan" "wajib --source" "$OUT"
set +e
OUT="$("$BIN" cfg derive-kg "$TMP/cfgkg.db" "$TMP/undef.cfg" --source s --time t 2>&1)"
RC=$?
set -e
check_exit "cfgkg cfg invalid exit 2" "2" "$RC"
check_contains "cfgkg cfg invalid pesan" "CFG_INVALID:" "$OUT"
set +e
OUT="$("$BIN" cfg derive-kg "$TMP/cfgkg.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --source ' ' --time t 2>&1)"
RC=$?
set -e
check_exit "cfgkg source kosong exit 2" "2" "$RC"
check_contains "cfgkg source kosong pesan" "source kosong" "$OUT"

# 12. Sintesis AV prosedural (av synth)
OUT="$("$BIN" av synth fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/av.wav")"
check_contains "av text" "AV_TEXT kesehatan naik baca selengkapnya" "$OUT"
check_contains "av summary" "AV_SYNTH tokens=4 samples=6400 rate=8000 token_ms=200 duration_ms=800 wav_sha256=63bf740849e72637ea01455ed3f1ed03091e730e18f2f5ba7c5c863f77b7b24c" "$OUT"
check_contains "av written" "AV_WRITTEN path=$TMP/av.wav bytes=12844" "$OUT"
check_eq "av ukuran berkas" "12844" "$(wc -c < "$TMP/av.wav" | tr -d ' ')"
check_eq "av header RIFF" "RIFF" "$(head -c 4 "$TMP/av.wav")"
check_eq "av header WAVE" "WAVE" "$(dd if="$TMP/av.wav" bs=1 skip=8 count=4 2>/dev/null)"
check_eq "av sha256 berkas" "63bf740849e72637ea01455ed3f1ed03091e730e18f2f5ba7c5c863f77b7b24c" "$(sha256sum "$TMP/av.wav" | cut -d' ' -f1)"
OUT="$("$BIN" av synth fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/av2.wav")"
cmp "$TMP/av.wav" "$TMP/av2.wav"
ok "av determinisme lintas-run"
OUT="$("$BIN" av synth fixtures/grammar_campaign.cfg --start HEADLINE --seed 1)"
check_contains "av seed1 ringkas" "AV_SYNTH tokens=2 samples=3200 rate=8000 token_ms=200 duration_ms=400" "$OUT"
if grep -qF "AV_WRITTEN" <<<"$OUT"; then bad "av tanpa --out tidak menulis"; else ok "av tanpa --out tidak menulis"; fi
OUT="$("$BIN" av synth fixtures/grammar_campaign.cfg --start HEADLINE --seed 1 --sample-rate 16000 --token-ms 100)"
check_contains "av rate 16000" "AV_SYNTH tokens=2 samples=3200 rate=16000 token_ms=100 duration_ms=200" "$OUT"
set +e
OUT="$("$BIN" av synth fixtures/grammar_campaign.cfg --start HEADLINE --seed 1 --sample-rate 0 2>&1)"
RC=$?
set -e
check_exit "av rate 0 exit 2" "2" "$RC"
set +e
OUT="$("$BIN" av synth fixtures/grammar_campaign.cfg --start HEADLINE --seed 1 --token-ms 0 2>&1)"
RC=$?
set -e
check_exit "av token-ms 0 exit 2" "2" "$RC"
set +e
OUT="$("$BIN" av synth "$TMP/undef.cfg" 2>&1)"
RC=$?
set -e
check_exit "av cfg invalid exit 2" "2" "$RC"
check_contains "av cfg invalid pesan" "CFG_INVALID:" "$OUT"
set +e
OUT="$("$BIN" av synth "$TMP/tidak-ada.cfg" 2>&1)"
RC=$?
set -e
check_exit "av berkas hilang exit 1" "1" "$RC"
set +e
OUT="$("$BIN" av 2>&1)"
RC=$?
set -e
check_exit "av tanpa subperintah exit 2" "2" "$RC"
check_contains "av pesan subperintah" "av butuh subperintah" "$OUT"

# 13. Integrasi KG -> TLR (tlr kg-load + analyze-kg)
"$BIN" kg init "$TMP/tlrkg.db" >/dev/null
OUT="$("$BIN" tlr kg-load fixtures/tlr_sample.tsv "$TMP/tlrkg.db" --source cstlr-fixture --time 2027-01-01T00:00:00Z)"
check_contains "tlr kg-load" "TLR_KG_LOAD facts=45 added=45 existed=0" "$OUT"
OUT="$("$BIN" tlr kg-load fixtures/tlr_sample.tsv "$TMP/tlrkg.db" --source cstlr-fixture --time 2027-01-01T00:00:00Z)"
check_contains "tlr kg-load idempoten" "TLR_KG_LOAD facts=45 added=0 existed=45" "$OUT"
check_eq "tlr kg-load count" "KG_COUNT n=45" "$("$BIN" kg count "$TMP/tlrkg.db")"
OUT="$("$BIN" kg query "$TMP/tlrkg.db" --predicate tlr_text)"
check_contains "tlr kg-load 3 teks" "KG_QUERY rows=3" "$OUT"
OUT="$("$BIN" kg query "$TMP/tlrkg.db" --predicate tlr_sample --subject beras)"
check_contains "tlr kg-load sample beras" "beras | tlr_sample | 5;a;9;10 | cstlr-fixture | 2027-01-01T00:00:00Z |" "$OUT"
"$BIN" tlr analyze fixtures/tlr_sample.tsv > "$TMP/tlr_tsv.jsonl"
"$BIN" tlr analyze-kg "$TMP/tlrkg.db" > "$TMP/tlr_kg.jsonl"
cmp "$TMP/tlr_tsv.jsonl" "$TMP/tlr_kg.jsonl"
ok "tlr analyze-kg identik dengan analyze TSV"
OUT="$(cat "$TMP/tlr_kg.jsonl")"
check_contains "tlr analyze-kg beras diterima" '"keyword":"beras"' "$OUT"
check_contains "tlr analyze-kg beras accepted" '"accepted":true' "$OUT"
"$BIN" tlr analyze fixtures/tlr_sample.tsv --k 1 --z-min 0.1 > "$TMP/tlr_tsv_k1.jsonl"
"$BIN" tlr analyze-kg "$TMP/tlrkg.db" --k 1 --z-min 0.1 > "$TMP/tlr_kg_k1.jsonl"
cmp "$TMP/tlr_tsv_k1.jsonl" "$TMP/tlr_kg_k1.jsonl"
ok "tlr analyze-kg menghormati opsi ambang"
"$BIN" kg add "$TMP/tlrkg_bad.db" x tlr_sample '0;a;1' --source s --time t >/dev/null
set +e
OUT="$("$BIN" tlr analyze-kg "$TMP/tlrkg_bad.db" 2>&1)"
RC=$?
set -e
check_exit "tlr analyze-kg fakta rusak exit 2" "2" "$RC"
check_contains "tlr analyze-kg fakta rusak pesan" "TLR_KG_INVALID:" "$OUT"
set +e
OUT="$("$BIN" tlr analyze-kg "$TMP/tlrkg_kosong.db" 2>&1)"
RC=$?
set -e
check_exit "tlr analyze-kg kosong exit 2" "2" "$RC"
check_contains "tlr analyze-kg kosong pesan" "tidak ada fakta tlr_sample" "$OUT"
set +e
OUT="$("$BIN" tlr kg-load fixtures/tlr_sample.tsv "$TMP/tlrkg2.db" --time t 2>&1)"
RC=$?
set -e
check_exit "tlr kg-load tanpa source exit 2" "2" "$RC"
check_contains "tlr kg-load tanpa source pesan" "wajib --source" "$OUT"
set +e
OUT="$("$BIN" tlr kg-load "$TMP/tidak-ada.tsv" "$TMP/tlrkg2.db" --source s --time t 2>&1)"
RC=$?
set -e
check_exit "tlr kg-load berkas hilang exit 1" "1" "$RC"

# 14. HTTP lokal (serve)
"$BIN" kg init "$TMP/serve.db" >/dev/null
"$BIN" tlr kg-load fixtures/tlr_sample.tsv "$TMP/serve.db" --source cstlr-fixture --time 2027-01-01T00:00:00Z >/dev/null
"$BIN" serve "$TMP/serve.db" --bind 127.0.0.1:0 --max-requests 7 > "$TMP/serve.out" 2> "$TMP/serve.err" &
SRV_PID=$!
for _ in $(seq 1 100); do
  if grep -q '^SERVE_LISTEN addr=' "$TMP/serve.out" 2>/dev/null; then break; fi
  sleep 0.05
done
ADDR="$(sed -n 's/^SERVE_LISTEN addr=\([^ ]*\).*/\1/p' "$TMP/serve.out")"
SERVE_HOST="${ADDR%:*}"
SERVE_PORT="${ADDR#*:}"
if [ -n "$ADDR" ] && [ "$SERVE_HOST" != "$ADDR" ]; then ok "serve listen addr"; else bad "serve listen addr (addr=$ADDR)"; fi
http_get() {
  local path="$1"
  exec 3<>"/dev/tcp/$SERVE_HOST/$SERVE_PORT" || return 1
  printf 'GET %s HTTP/1.1\r\nHost: %s\r\nConnection: close\r\n\r\n' "$path" "$ADDR" >&3
  cat <&3
  exec 3<&- 3>&-
}
OUT="$(http_get /health 2>&1 || true)"
check_contains "serve health status" "HTTP/1.1 200 OK" "$OUT"
check_contains "serve health body" '{"status":"ok","service":"cstlr","version":"0.9.0"}' "$OUT"
OUT="$(http_get /kg/count 2>&1 || true)"
check_contains "serve kg count" '{"facts":45}' "$OUT"
OUT="$(http_get "/kg/query?predicate=tlr_text&subject=beras" 2>&1 || true)"
check_contains "serve query count" '"count":1' "$OUT"
check_contains "serve query object" '"object":"harga beras naik di pasar tradisional jakarta' "$OUT"
OUT="$(http_get "/kg/query?predicate=tlr_text" 2>&1 || true)"
check_contains "serve query 3 teks" '"count":3' "$OUT"
OUT="$(http_get "/kg/query?bad=1" 2>&1 || true)"
check_contains "serve param asing 400" "HTTP/1.1 400 Bad Request" "$OUT"
check_contains "serve param asing pesan" "parameter tidak dikenal: bad" "$OUT"
OUT="$(http_get /nope 2>&1 || true)"
check_contains "serve 404" "HTTP/1.1 404 Not Found" "$OUT"
check_contains "serve 404 body" '{"error":"not found"}' "$OUT"
OUT="$(http_get /tlr/analyze 2>&1 || true)"
check_contains "serve tlr analyze status" "HTTP/1.1 200 OK" "$OUT"
check_contains "serve tlr analyze count" '"count":3,"results":[' "$OUT"
check_contains "serve tlr analyze beras" '"keyword":"beras"' "$OUT"
check_contains "serve tlr analyze accepted" '"accepted":true' "$OUT"
wait "$SRV_PID" 2>/dev/null || true
OUT="$(cat "$TMP/serve.out")"
check_contains "serve selesai 7 request" "SERVE_DONE requests=7" "$OUT"
check_contains "serve log request" "SERVE_REQ 200 GET /health HTTP/1.1" "$OUT"
set +e
OUT="$("$BIN" serve 2>&1)"
RC=$?
set -e
check_exit "serve tanpa db exit 2" "2" "$RC"
set +e
OUT="$("$BIN" serve "$TMP/serve.db" --max-requests 0 2>&1)"
RC=$?
set -e
check_exit "serve max-requests 0 exit 2" "2" "$RC"

# 15. CFG ber-grounding KG (cfg derive-grounded)
"$BIN" kg init "$TMP/ground.db" >/dev/null
OUT="$("$BIN" kg import "$TMP/ground.db" fixtures/grounding_facts.txt)"
check_contains "ground import" "KG_IMPORT added=13 existed=0" "$OUT"
OUT="$("$BIN" cfg derive-grounded "$TMP/ground.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --tree)"
check_contains "ground tree root" "CAPTION [alt 1]" "$OUT"
check_contains "ground text" "CFG_TEXT kesehatan naik baca selengkapnya" "$OUT"
check_contains "ground derived" "CFG_DERIVED steps=5 leaves=4 seed=7 start=CAPTION text_sha256=bd73b03c8d7af7d09e299f833e6537921ecf7a140e9d7fac94424c37da57fdce" "$OUT"
check_contains "ground summary" "CFG_GROUNDED facts=13 terminals=14 alternatives=14" "$OUT"
OUT="$("$BIN" cfg derive fixtures/grammar_campaign.cfg --start CAPTION --seed 7)"
check_contains "ground sama dengan plain" "CFG_TEXT kesehatan naik baca selengkapnya" "$OUT"
"$BIN" kg init "$TMP/ground_r.db" >/dev/null
"$BIN" kg add "$TMP/ground_r.db" beras kata tersedia --source s --time t >/dev/null
"$BIN" kg add "$TMP/ground_r.db" naik kata tersedia --source s --time t >/dev/null
OUT="$("$BIN" cfg derive-grounded "$TMP/ground_r.db" fixtures/grammar_campaign.cfg --start HEADLINE --seed 0)"
check_contains "ground terbatas teks" "CFG_TEXT beras naik" "$OUT"
check_contains "ground terbatas summary" "CFG_GROUNDED facts=2 terminals=3 alternatives=3" "$OUT"
set +e
OUT="$("$BIN" cfg derive-grounded "$TMP/ground_r.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 0 2>&1)"
RC=$?
set -e
check_exit "ground tidak layak exit 2" "2" "$RC"
check_contains "ground tidak layak pesan" "CFG_GROUNDED_INVALID: tidak ada turunan ber-grounding untuk CAPTION" "$OUT"
set +e
OUT="$("$BIN" cfg derive-grounded "$TMP/ground.db" "$TMP/undef.cfg" --start A 2>&1)"
RC=$?
set -e
check_exit "ground cfg invalid exit 2" "2" "$RC"
check_contains "ground cfg invalid pesan" "CFG_INVALID:" "$OUT"
set +e
OUT="$("$BIN" cfg derive-grounded "$TMP/ground.db" 2>&1)"
RC=$?
set -e
check_exit "ground tanpa cfg exit 2" "2" "$RC"

# 16. Sintesis frame prosedural (av frame, value-noise PGM)
OUT="$("$BIN" av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/frame.pgm")"
check_contains "frame summary" "AV_FRAME width=64 height=64 pixels=4096 cell=8 seed=7 noise_seed=13651448669608277975 text_sha256=bd73b03c8d7af7d09e299f833e6537921ecf7a140e9d7fac94424c37da57fdce pgm_sha256=0d2ca968194444e66f98c801a2fb4ae82b776aa6392737c32135f02e7c76f64a" "$OUT"
check_contains "frame written" "AV_WRITTEN path=$TMP/frame.pgm bytes=4109" "$OUT"
check_eq "frame ukuran berkas" "4109" "$(wc -c < "$TMP/frame.pgm" | tr -d ' ')"
check_eq "frame header PGM" "P5
64 64
255" "$(head -c 12 "$TMP/frame.pgm")"
check_eq "frame sha256 berkas" "0d2ca968194444e66f98c801a2fb4ae82b776aa6392737c32135f02e7c76f64a" "$(sha256sum "$TMP/frame.pgm" | cut -d' ' -f1)"
OUT="$("$BIN" av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/frame2.pgm")"
cmp "$TMP/frame.pgm" "$TMP/frame2.pgm"
ok "frame determinisme lintas-run"
OUT="$("$BIN" av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --width 32 --height 16 --cell 4)"
check_contains "frame 32x16" "AV_FRAME width=32 height=16 pixels=512 cell=4 seed=7 noise_seed=13651448669608277975" "$OUT"
check_contains "frame 32x16 sha" "pgm_sha256=e16ab718a6c51a5012a280b062c101eef942e529a41f9b1fb2c2d903b1388946" "$OUT"
OUT="$("$BIN" av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 8 --width 32 --height 16 --cell 4)"
if grep -qF "pgm_sha256=e16ab718a6c51a5012a280b062c101eef942e529a41f9b1fb2c2d903b1388946" <<<"$OUT"; then bad "frame seed beda mengubah pgm"; else ok "frame seed beda mengubah pgm"; fi
set +e
OUT="$("$BIN" av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --width 0 2>&1)"
RC=$?
set -e
check_exit "frame width 0 exit 2" "2" "$RC"
set +e
OUT="$("$BIN" av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --cell 0 2>&1)"
RC=$?
set -e
check_exit "frame cell 0 exit 2" "2" "$RC"
set +e
OUT="$("$BIN" av frame "$TMP/undef.cfg" 2>&1)"
RC=$?
set -e
check_exit "frame cfg invalid exit 2" "2" "$RC"
check_contains "frame cfg invalid pesan" "CFG_INVALID:" "$OUT"
set +e
OUT="$("$BIN" av frame "$TMP/tidak-ada.cfg" 2>&1)"
RC=$?
set -e
check_exit "frame berkas hilang exit 1" "1" "$RC"

# 17. Verifikasi integritas KG (kg verify)
OUT="$("$BIN" kg verify "$TMP/tlrkg.db")"
check_contains "kg verify bersih" "KG_VERIFY_OK facts=45" "$OUT"
"$BIN" kg init "$TMP/verify_empty.db" >/dev/null
OUT="$("$BIN" kg verify "$TMP/verify_empty.db")"
check_contains "kg verify kosong" "KG_VERIFY_OK facts=0" "$OUT"
cp "$TMP/tlrkg.db" "$TMP/verify_tamper_obj.db"
python3 - "$TMP/verify_tamper_obj.db" <<'PY'
import sqlite3, sys
conn = sqlite3.connect(sys.argv[1])
conn.execute("UPDATE facts SET object='diubah' WHERE subject='beras' AND predicate='tlr_text'")
conn.commit()
conn.close()
PY
set +e
OUT="$("$BIN" kg verify "$TMP/verify_tamper_obj.db" 2>&1)"
RC=$?
set -e
check_exit "kg verify tamper objek exit 1" "1" "$RC"
check_contains "kg verify tamper objek baris" "KG_TAMPERED subject=beras predicate=tlr_text object=diubah stored=" "$OUT"
check_contains "kg verify tamper objek ringkasan" "KG_VERIFY_FAIL facts=45 tampered=1" "$OUT"
cp "$TMP/tlrkg.db" "$TMP/verify_tamper_hash.db"
python3 - "$TMP/verify_tamper_hash.db" <<'PY'
import sqlite3, sys
conn = sqlite3.connect(sys.argv[1])
conn.execute("UPDATE facts SET evidence_hash=replace(hex(zeroblob(32)),'','') WHERE subject='sepi' AND predicate='tlr_text'")
conn.commit()
conn.close()
PY
set +e
OUT="$("$BIN" kg verify "$TMP/verify_tamper_hash.db" 2>&1)"
RC=$?
set -e
check_exit "kg verify tamper hash exit 1" "1" "$RC"
check_contains "kg verify tamper hash ringkasan" "KG_VERIFY_FAIL facts=45 tampered=1" "$OUT"
set +e
OUT="$("$BIN" kg verify 2>&1)"
RC=$?
set -e
check_exit "kg verify tanpa db exit 2" "2" "$RC"

# --- Sprint 6: benchmark realdata #2 (World Bank IT.NET.USER.ZS) ---
rows2=$(grep -vc '^#' fixtures/worldbank_internet_users_2019_2023_2dp.txt || true)
check_contains "realdata2 fixture 50 baris" "50" "$rows2"
check_contains "realdata2 header indikator" "IT.NET.USER.ZS" "$(head -1 fixtures/worldbank_internet_users_2019_2023_2dp.txt)"
check_contains "realdata2 indonesia 2023" "Indonesia | 2023 | 69.21" "$(cat fixtures/worldbank_internet_users_2019_2023_2dp.txt)"
check_contains "realdata2 nigeria 2019" "Nigeria | 2019 | 29.74" "$(cat fixtures/worldbank_internet_users_2019_2023_2dp.txt)"
set +e
OUT2="$(bash scripts/benchmark_realdata_internet.sh "$BIN" 2>&1)"
RC2=$?
set -e
check_exit "benchmark realdata2 exit 0" "0" "$RC2"
check_contains "benchmark realdata2 ringkasan" "REALDATA2_RINGKASAN: 12 lulus, 0 gagal" "$OUT2"
check_contains "benchmark realdata2 ok" "REALDATA2_OK facts=50" "$OUT2"
check_contains "benchmark realdata2 kg verify roundtrip" "BENCH_REALDATA2 kg_verify_roundtrip OK" "$OUT2"
set +e
OUT1="$(bash scripts/benchmark_realdata.sh "$BIN" 2>&1)"
RC1=$?
set -e
check_exit "benchmark realdata1 exit 0" "0" "$RC1"
check_contains "benchmark realdata1 ringkasan" "REALDATA_RINGKASAN: 12 lulus, 0 gagal" "$OUT1"
check_contains "benchmark realdata1 kg verify roundtrip" "BENCH_REALDATA kg_verify_roundtrip OK" "$OUT1"

# --- Sprint 7: benchmark realdata #3 (World Bank AG.LND.AGRI.ZS) ---
rows3=$(grep -vc '^#' fixtures/worldbank_agri_land_2019_2023_2dp.txt || true)
check_contains "realdata3 fixture 50 baris" "50" "$rows3"
check_contains "realdata3 header indikator" "AG.LND.AGRI.ZS" "$(head -1 fixtures/worldbank_agri_land_2019_2023_2dp.txt)"
check_contains "realdata3 indonesia 2023" "Indonesia | 2023 | 28.91" "$(cat fixtures/worldbank_agri_land_2019_2023_2dp.txt)"
check_contains "realdata3 nigeria 2019" "Nigeria | 2019 | 75.11" "$(cat fixtures/worldbank_agri_land_2019_2023_2dp.txt)"
set +e
OUT3="$(bash scripts/benchmark_realdata_agriland.sh "$BIN" 2>&1)"
RC3=$?
set -e
check_exit "benchmark realdata3 exit 0" "0" "$RC3"
check_contains "benchmark realdata3 ringkasan" "REALDATA3_RINGKASAN: 12 lulus, 0 gagal" "$OUT3"
check_contains "benchmark realdata3 ok" "REALDATA3_OK facts=50" "$OUT3"
check_contains "benchmark realdata3 kg verify roundtrip" "BENCH_REALDATA3 kg_verify_roundtrip OK" "$OUT3"

# --- Sprint 8: benchmark realdata #4 (World Bank SP.DYN.CBRT.IN) ---
rows4=$(grep -vc '^#' fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt || true)
check_contains "realdata4 fixture 50 baris" "50" "$rows4"
check_contains "realdata4 header indikator" "SP.DYN.CBRT.IN" "$(head -1 fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt)"
check_contains "realdata4 indonesia 2023" "Indonesia | 2023 | 15.9" "$(cat fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt)"
check_contains "realdata4 nigeria 2019" "Nigeria | 2019 | 34.7" "$(cat fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt)"
set +e
OUT4="$(bash scripts/benchmark_realdata_birthrate.sh "$BIN" 2>&1)"
RC4=$?
set -e
check_exit "benchmark realdata4 exit 0" "0" "$RC4"
check_contains "benchmark realdata4 ringkasan" "REALDATA4_RINGKASAN: 12 lulus, 0 gagal" "$OUT4"
check_contains "benchmark realdata4 ok" "REALDATA4_OK facts=50" "$OUT4"
check_contains "benchmark realdata4 kg verify roundtrip" "BENCH_REALDATA4 kg_verify_roundtrip OK" "$OUT4"

# --- Sprint 8: kg digest (sidik KG deterministik, urutan-independen, --expect) ---
"$BIN" kg init "$TMP/dig_empty.sqlite" >/dev/null
OUT=$("$BIN" kg digest "$TMP/dig_empty.sqlite")
check_contains "digest kosong sha256" "KG_DIGEST sha256=e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 facts=0" "$OUT"
"$BIN" kg init "$TMP/dig_a.sqlite" >/dev/null
"$BIN" kg add "$TMP/dig_a.sqlite" harga_beras naik 10 --source s --time t >/dev/null
"$BIN" kg add "$TMP/dig_a.sqlite" harga_beras turun 5 --source s --time t >/dev/null
OUTA=$("$BIN" kg digest "$TMP/dig_a.sqlite")
check_contains "digest dua fakta" "KG_DIGEST sha256=0eaac0034797c3c063f8df2d85c1897421986adf38bc91a4fe322ac2390f9734 facts=2" "$OUTA"
"$BIN" kg init "$TMP/dig_b.sqlite" >/dev/null
"$BIN" kg add "$TMP/dig_b.sqlite" harga_beras turun 5 --source s --time t >/dev/null
"$BIN" kg add "$TMP/dig_b.sqlite" harga_beras naik 10 --source s --time t >/dev/null
OUTB=$("$BIN" kg digest "$TMP/dig_b.sqlite")
check_eq "digest urutan independen" "$OUTA" "$OUTB"
OUT=$("$BIN" kg digest "$TMP/dig_a.sqlite" --expect 0eaac0034797c3c063f8df2d85c1897421986adf38bc91a4fe322ac2390f9734)
check_contains "digest expect cocok" "KG_DIGEST_COCOK" "$OUT"
set +e
OUT=$("$BIN" kg digest "$TMP/dig_a.sqlite" --expect 0000000000000000000000000000000000000000000000000000000000000000 2>&1)
RCD=$?
set -e
check_exit "digest expect beda exit 1" "1" "$RCD"
cp "$TMP/dig_a.sqlite" "$TMP/dig_tamper.sqlite"
python3 - "$TMP/dig_tamper.sqlite" <<'PY'
import sqlite3, sys
conn = sqlite3.connect(sys.argv[1])
conn.execute("UPDATE facts SET evidence_hash='0' WHERE object='10'")
conn.commit()
conn.close()
PY
OUTT=$("$BIN" kg digest "$TMP/dig_tamper.sqlite")
if [ "$OUTT" = "$OUTA" ]; then bad "digest tamper mengubah sidik"; else ok "digest tamper mengubah sidik"; fi
"$BIN" kg init "$TMP/dig_f.sqlite" >/dev/null
while IFS='|' read -r c y v; do
  [[ -z "${c// }" || "$c" == \#* ]] && continue
  c="$(printf '%s' "$c" | sed 's/^ *//; s/ *$//')"; y="$(printf '%s' "$y" | sed 's/^ *//; s/ *$//')"; v="$(printf '%s' "$v" | sed 's/^ *//; s/ *$//')"
  "$BIN" kg add "$TMP/dig_f.sqlite" "$c" crude_birth_rate_1dp "$y:$v" --source worldbank-SP.DYN.CBRT.IN --time 2026-12-16 >/dev/null
done < fixtures/worldbank_crude_birth_rate_2019_2023_1dp.txt
OUTF=$("$BIN" kg digest "$TMP/dig_f.sqlite")
check_contains "digest fixture 50 fakta" "KG_DIGEST sha256=0b0506390216ad999b20776ab64e1db505944063b766d050a66acec2e7cb17a8 facts=50" "$OUTF"
set +e
OUTD="$(bash scripts/benchmark_digest.sh "$BIN" 2>&1)"
RCD2=$?
set -e
check_exit "benchmark digest exit 0" "0" "$RCD2"
check_contains "benchmark digest ringkasan" "DIGEST_RINGKASAN: 11 lulus, 0 gagal" "$OUTD"

# --- Q13: cstlr-manager (version manager/launcher) + ikon + .desktop ---
SRC="$TMP/vm_src"; mkdir -p "$SRC"
for ver in 0.7.0 0.7.1; do
  stage="$TMP/vm_stage-$ver/cstlr-v$ver-linux-x86_64"
  mkdir -p "$stage/fixtures"
  cp "$BIN" "$stage/cstlr"
  cp fixtures/facts_sample.txt "$stage/fixtures/"
  tar -czf "$SRC/cstlr-v$ver-linux-x86_64.tar.gz" -C "$TMP/vm_stage-$ver" "cstlr-v$ver-linux-x86_64"
  (cd "$SRC" && sha256sum "cstlr-v$ver-linux-x86_64.tar.gz" > "cstlr-v$ver-linux-x86_64.tar.gz.sha256")
  rm -rf "$TMP/vm_stage-$ver"
done
export CSTLR_VM_HOME="$TMP/vm_home" CSTLR_VM_SOURCE="$SRC"
MGR="scripts/cstlr-manager.sh"
OUT="$(bash "$MGR" install 0.7.0 2>&1)"
check_contains "manager install 0.7.0" "terpasang v0.7.0" "$OUT"
check_eq "manager current 0.7.0" "0.7.0" "$(bash "$MGR" current)"
mkdir -p "$CSTLR_VM_HOME/data/kg"
printf 'data-penting\n' > "$CSTLR_VM_HOME/data/kg/fakta.sqlite"
OUT="$(bash "$MGR" install 0.7.1 2>&1)"
check_eq "manager install kedua tidak ubah aktif" "0.7.0" "$(bash "$MGR" current)"
OUT="$(bash "$MGR" use 0.7.1 2>&1)"
check_eq "manager use 0.7.1" "0.7.1" "$(bash "$MGR" current)"
check_eq "manager data utuh setelah switch" "data-penting" "$(cat "$CSTLR_VM_HOME/data/kg/fakta.sqlite")"
OUT="$(bash "$MGR" list)"
check_contains "manager list tandai aktif" "* 0.7.1" "$OUT"
OUT="$(bash "$MGR" reinstall 0.7.1 2>&1)"
check_contains "manager reinstall 0.7.1" "reinstall v0.7.1 selesai" "$OUT"
check_eq "manager data utuh setelah reinstall" "data-penting" "$(cat "$CSTLR_VM_HOME/data/kg/fakta.sqlite")"
set +e
OUT="$(bash "$MGR" remove 0.7.1 2>&1)"; RC=$?
set -e
check_exit "manager remove aktif ditolak" "1" "$RC"
OUT="$(bash "$MGR" remove 0.7.0 2>&1)"
check_eq "manager remove non-aktif ok" "data-penting" "$(cat "$CSTLR_VM_HOME/data/kg/fakta.sqlite")"
printf 'rusak' >> "$SRC/cstlr-v0.7.1-linux-x86_64.tar.gz"
set +e
OUT="$(bash "$MGR" reinstall 0.7.1 2>&1)"; RC=$?
set -e
check_contains "manager checksum rusak ditolak" "checksum SHA256 tidak cocok" "$OUT"
OUT="$(bash "$MGR" run -- version)"
check_contains "manager run version" "cstlr 0.9.0" "$OUT"
OUT="$(bash "$MGR" doctor)"
check_contains "manager doctor OK" "doctor=OK" "$OUT"
check_contains "manager doctor versi aktif" "versi_aktif=0.7.1" "$OUT"
[ -f docs/assets/logo.png ] && [ -f docs/assets/logo.ico ] && [ -f docs/assets/logo-160.png ] && ok "logo PNG/ICO ada" || bad "logo PNG/ICO tidak ada"
check_contains "desktop Exec manager" "Exec=cstlr-manager" "$(cat packaging/cstlr.desktop)"
check_contains "desktop Icon cstlr" "Icon=cstlr" "$(cat packaging/cstlr.desktop)"
check_contains "workflow salin manager" "cstlr-manager.sh" "$(cat .github/workflows/release-binaries.yml)"
check_contains "workflow salin desktop" "packaging/cstlr.desktop" "$(cat .github/workflows/release-binaries.yml)"
check_contains "workflow salin ikon" "share/icons/cstlr.png" "$(cat .github/workflows/release-binaries.yml)"

echo "RINGKASAN: $PASS lulus, $FAIL gagal"
if [ "$FAIL" -ne 0 ]; then
  exit 1
fi
