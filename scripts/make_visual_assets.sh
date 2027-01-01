#!/usr/bin/env bash
# Membuat aset visual README di docs/assets dari biner cstlr nyata:
# - screenshot-cli.png, screenshot-kg-serve.png (screenshot terminal)
# - demo.gif (animasi value-noise 10 seed), demo.webm (klip audiovisual: video + audio prosedural)
# Butuh: python3 + PIL, ffmpeg (libvpx-vp9, libopus), font DejaVu Sans Mono.
# Pemakaian: bash scripts/make_visual_assets.sh [path-ke-binary]
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BIN="${1:-$ROOT/target/release/cstlr}"
if [ ! -x "$BIN" ]; then
  echo "GAGAL: binary tidak ditemukan: $BIN"
  exit 1
fi
BIN="$(cd "$(dirname "$BIN")" && pwd)/$(basename "$BIN")"

TMP="$(mktemp -d "${TMPDIR:-/tmp}/cstlr-assets.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT
OUT="$ROOT/docs/assets"
mkdir -p "$OUT" "$TMP/seeds"
cd "$ROOT"

export CSTLR_BIN="$BIN" CSTLR_TMP="$TMP" CSTLR_OUT="$OUT"

# 1) Rekam keluaran nyata
"$BIN" version > "$TMP/version.txt"
"$BIN" cs solve fixtures/csp_campaign.csp > "$TMP/cs.txt"
"$BIN" cfg derive fixtures/grammar_campaign.cfg --start CAPTION --seed 7 > "$TMP/cfg.txt"
"$BIN" cfg derive-kg "$TMP/cfgkg.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --source cstlr-assets --time 2027-01-01T00:00:00Z > "$TMP/cfgkg.txt"
"$BIN" av synth fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/caption.wav" > "$TMP/av.txt"
"$BIN" av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out "$TMP/frame.pgm" > "$TMP/frame.txt"
"$BIN" kg import "$TMP/ground.db" fixtures/grounding_facts.txt > "$TMP/ground.txt"
"$BIN" cfg derive-grounded "$TMP/ground.db" fixtures/grammar_campaign.cfg --start CAPTION --seed 7 > "$TMP/grounded.txt"
"$BIN" kg init "$TMP/tlr.db" >/dev/null
"$BIN" tlr kg-load fixtures/tlr_sample.tsv "$TMP/tlr.db" --source cstlr-assets --time 2027-01-01T00:00:00Z > "$TMP/kgload.txt"
"$BIN" kg verify "$TMP/tlr.db" > "$TMP/kgverify.txt"
"$BIN" tlr analyze-kg "$TMP/tlr.db" > "$TMP/analyze.jsonl"
bash scripts/benchmark_cstlr.sh "$BIN" > "$TMP/bench.txt"
bash scripts/benchmark_realdata.sh "$BIN" > "$TMP/realdata.txt"

# 2) Frame + audio prosedural untuk 10 seed (CAPTION)
for s in 0 1 2 3 4 5 6 7 8 9; do
  "$BIN" av frame fixtures/grammar_campaign.cfg --start CAPTION --seed "$s" --width 64 --height 64 --cell 8 --out "$TMP/seeds/f_$s.pgm" >/dev/null
  "$BIN" av synth fixtures/grammar_campaign.cfg --start CAPTION --seed "$s" --out "$TMP/seeds/a_$s.wav" >/dev/null
done

# 3) Serve ephemeral untuk screenshot HTTP
python3 - "$BIN" "$TMP" "$OUT" <<'PY'
import os, subprocess, sys, urllib.request, json
from PIL import Image, ImageDraw, ImageFont

bin_path, tmp, out = sys.argv[1], sys.argv[2], sys.argv[3]
mono = "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"
try:
    font = ImageFont.truetype(mono, 15)
    font_b = ImageFont.truetype(mono, 15)
    small = ImageFont.truetype(mono, 13)
except Exception:
    font = font_b = small = ImageFont.load_default()

def read(name):
    with open(os.path.join(tmp, name), encoding="utf-8") as f:
        text = f.read().replace(tmp + "/", "")
    return text.rstrip("\n").splitlines()

def render_terminal(lines, title, width=1720):
    line_h = 21
    pad = 22
    title_h = 36
    height = title_h + pad * 2 + line_h * len(lines)
    img = Image.new("RGB", (width, height), "#0d1117")
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, width, title_h], fill="#161b22")
    d.ellipse([14, 11, 28, 25], fill="#ff5f56")
    d.ellipse([36, 11, 50, 25], fill="#ffbd2e")
    d.ellipse([58, 11, 72, 25], fill="#27c93f")
    d.text((90, 9), title, font=small, fill="#8b949e")
    wrapped = []
    for line in lines:
        while len(line) > 160:
            cut = line.rfind(" ", 0, 160)
            if cut <= 0:
                cut = 160
            wrapped.append(line[:cut])
            line = "    " + line[cut:].lstrip()
        wrapped.append(line)
    lines = wrapped
    height = title_h + pad * 2 + line_h * len(lines)
    img = Image.new("RGB", (width, height), "#0d1117")
    d = ImageDraw.Draw(img)
    d.rectangle([0, 0, width, title_h], fill="#161b22")
    d.ellipse([14, 11, 28, 25], fill="#ff5f56")
    d.ellipse([36, 11, 50, 25], fill="#ffbd2e")
    d.ellipse([58, 11, 72, 25], fill="#27c93f")
    d.text((90, 9), title, font=small, fill="#8b949e")
    y = title_h + pad
    for line in lines:
        if line.startswith("$ "):
            d.text((pad, y), "$", font=font_b, fill="#3fb950")
            d.text((pad + 18, y), line[2:], font=font_b, fill="#e6edf3")
        elif line.startswith("# ") or line.startswith("-- "):
            d.text((pad, y), line, font=font, fill="#8b949e")
        elif line.startswith("BENCH") or line.startswith("REALDATA") or line.startswith("KG_VERIFY") or line.startswith("CS_") or line.startswith("CFG_") or line.startswith("AV_") or line.startswith("TLR_") or line.startswith("SERVE_") or line.startswith("DETERMINISME") or line.startswith("VERIFIKASI"):
            d.text((pad, y), line, font=font, fill="#7ee787")
        else:
            d.text((pad, y), line, font=font, fill="#c9d1d9")
        y += line_h
    return img

# Screenshot 1: CLI engine
bench = [l for l in read("bench.txt") if l.startswith("BENCH_RINGKASAN") or l.startswith("BENCH_OK")]
lines1 = []
lines1 += ["$ cstlr version"] + read("version.txt")
lines1 += ["$ cstlr cs solve fixtures/csp_campaign.csp"] + read("cs.txt")
lines1 += ["$ cstlr cfg derive fixtures/grammar_campaign.cfg --start CAPTION --seed 7"] + read("cfg.txt")
lines1 += ["$ cstlr cfg derive-grounded ground.db fixtures/grammar_campaign.cfg --start CAPTION --seed 7"] + read("grounded.txt")
lines1 += ["$ cstlr av synth fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out caption.wav"] + read("av.txt")
lines1 += ["$ cstlr av frame fixtures/grammar_campaign.cfg --start CAPTION --seed 7 --out frame.pgm"] + read("frame.txt")
lines1 += ["$ bash scripts/benchmark_cstlr.sh"] + bench
render_terminal(lines1, "cstlr — mesin deterministik nol-LLM (CSTLR-CPM) — terminal").save(os.path.join(out, "screenshot-cli.png"), optimize=True)

# Serve ephemeral untuk merekam respons HTTP nyata
srv = subprocess.Popen([bin_path, "serve", os.path.join(tmp, "tlr.db"), "--bind", "127.0.0.1:0", "--max-requests", "3"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
listen = srv.stdout.readline().strip()
addr = listen.split("addr=")[1].split(" ")[0]
health = urllib.request.urlopen(f"http://{addr}/health", timeout=5).read().decode()
count = urllib.request.urlopen(f"http://{addr}/kg/count", timeout=5).read().decode()
analyze = urllib.request.urlopen(f"http://{addr}/tlr/analyze", timeout=5).read().decode()
rest = srv.stdout.read().strip().splitlines()
srv.wait(timeout=10)
analyze_short = analyze[:150] + ("…" if len(analyze) > 150 else "")
lines2 = []
lines2 += ["$ cstlr tlr kg-load fixtures/tlr_sample.tsv tlr.db --source cstlr-assets --time 2027-01-01T00:00:00Z"] + read("kgload.txt")
lines2 += ["$ cstlr kg verify tlr.db"] + read("kgverify.txt")
lines2 += ["$ cstlr serve tlr.db --bind 127.0.0.1:0 --max-requests 3", listen.split(" db=")[0] + " db=tlr.db"]
lines2 += ["$ curl -s http://" + addr + "/health", health]
lines2 += ["$ curl -s http://" + addr + "/kg/count", count]
lines2 += ["$ curl -s http://" + addr + "/tlr/analyze", analyze_short]
lines2 += [l for l in rest if l.startswith("SERVE_DONE")]
real = [l for l in read("realdata.txt") if l.startswith("REALDATA_RINGKASAN") or l.startswith("REALDATA_OK")]
lines2 += ["$ bash scripts/benchmark_realdata.sh  # data nyata World Bank IT.NET.BBND.P2"] + real
render_terminal(lines2, "cstlr serve + kg verify + benchmark data nyata — terminal").save(os.path.join(out, "screenshot-kg-serve.png"), optimize=True)

# Animasi GIF + frame untuk WebM dari value-noise engine (10 seed)
gif_frames = []
for s in range(10):
    im = Image.open(os.path.join(tmp, "seeds", f"f_{s}.pgm")).convert("RGB")
    big = im.resize((320, 320), Image.NEAREST)
    gif_frames.append(big)
gif_path = os.path.join(out, "demo.gif")
# 4 frame per seed (0,8 dtk per seed pada 5 fps -> 8 dtk total)
gif_out = []
for s, im in enumerate(gif_frames):
    for _ in range(4):
        gif_out.append(im)
gif_out[0].save(gif_path, save_all=True, append_images=gif_out[1:], duration=200, loop=0, optimize=True)
print("GIF", os.path.getsize(gif_path))

# Frame PNG 480x480 untuk WebM: 8 frame per seed (10 fps -> 0,8 dtk/seed, 8 dtk)
frames_dir = os.path.join(tmp, "webm_frames")
os.makedirs(frames_dir, exist_ok=True)
idx = 0
for s in range(10):
    im = Image.open(os.path.join(tmp, "seeds", f"f_{s}.pgm")).convert("RGB").resize((480, 480), Image.NEAREST)
    for _ in range(8):
        im.save(os.path.join(frames_dir, f"f_{idx:04d}.png"))
        idx += 1
print("FRAMES", idx)
PY

# 4) Audio prosedural: gabung 10 WAV seed (masing-masing 0,8 dtk -> 8 dtk)
python3 - "$TMP/seeds" "$TMP/audio.wav" <<'PY'
import os, sys, wave
seeds, out = sys.argv[1], sys.argv[2]
params = None
chunks = []
for s in range(10):
    with wave.open(os.path.join(seeds, f"a_{s}.wav"), "rb") as w:
        if params is None:
            params = w.getparams()
        chunks.append(w.readframes(w.getnframes()))
with wave.open(out, "wb") as w:
    w.setparams(params)
    for c in chunks:
        w.writeframes(c)
print("AUDIO", out, os.path.getsize(out))
PY

# 5) WebM (VP9 + Opus)
ffmpeg -hide_banner -loglevel error -y -framerate 10 -i "$TMP/webm_frames/f_%04d.png" -i "$TMP/audio.wav" \
  -c:v libvpx-vp9 -b:v 0 -crf 36 -pix_fmt yuv420p -c:a libopus -b:a 48k -shortest "$OUT/demo.webm"
echo "WEBM $(stat -c %s "$OUT/demo.webm")"

echo "ASET_SELESAI"
ls -l "$OUT"
