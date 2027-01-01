#!/usr/bin/env python3
"""Membuat ikon projek CSTLR-CPM: docs/assets/logo.png (512x512), logo.ico (16..256), logo-160.png.
Motif: rantai bukti (3 blok hash terhubung) + node verifikasi hijau + aksen amber di latar gelap.
Butuh python3 + PIL. Pemakaian: python3 scripts/make_logo.py"""
import os
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "docs", "assets")


def make_logo(size=512):
    s = size * 4
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)
    d.rounded_rectangle([s*0.03, s*0.03, s*0.97, s*0.97], radius=int(s*0.20), fill=(13, 17, 23, 255), outline=(48, 54, 61, 255), width=max(2, s//128))
    # tiga blok bukti (hash chain) di sepanjang diagonal
    bw, bh = s * 0.24, s * 0.24
    blocks = [(s*0.20, s*0.52), (s*0.38, s*0.30), (s*0.56, s*0.52)]
    centers = []
    for i, (x, y) in enumerate(blocks):
        centers.append((x + bw/2, y + bh/2))
    # garis rantai
    for i in range(len(centers) - 1):
        d.line([centers[i], centers[i+1]], fill=(126, 231, 135, 255), width=max(4, s//70))
    for i, (x, y) in enumerate(blocks):
        fill = (22, 27, 34, 255)
        outline = (126, 231, 135, 255) if i < 2 else (255, 196, 61, 255)
        d.rounded_rectangle([x, y, x + bw, y + bh], radius=int(s*0.035), fill=fill, outline=outline, width=max(4, s//90))
        # simbol hash di tiap blok (grid 2x2 titik)
        cx, cy = x + bw/2, y + bh/2
        r = s * 0.026
        for dx in (-1, 1):
            for dy in (-1, 1):
                d.ellipse([cx + dx*r*1.4 - r, cy + dy*r*1.4 - r, cx + dx*r*1.4 + r, cy + dy*r*1.4 + r], fill=(230, 237, 243, 255))
    # node verifikasi hijau (centang) di kanan bawah
    vx, vy, vr = s*0.72, s*0.72, s*0.11
    d.ellipse([vx - vr, vy - vr, vx + vr, vy + vr], fill=(126, 231, 135, 255), outline=(13, 17, 23, 255), width=max(3, s//120))
    d.line([(vx - vr*0.45, vy + vr*0.02), (vx - vr*0.10, vy + vr*0.38), (vx + vr*0.48, vy - vr*0.34)], fill=(13, 17, 23, 255), width=max(4, s//80), joint="curve")
    # aksen amber kecil (proof trace) kiri bawah
    ax, ay, ar = s*0.25, s*0.76, s*0.045
    d.ellipse([ax - ar, ay - ar, ax + ar, ay + ar], fill=(255, 196, 61, 255))
    return img.resize((size, size), Image.LANCZOS)


def main():
    os.makedirs(OUT, exist_ok=True)
    logo = make_logo(512)
    logo.save(os.path.join(OUT, "logo.png"), optimize=True)
    logo.save(os.path.join(OUT, "logo.ico"), sizes=[(16, 16), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)])
    logo.resize((160, 160), Image.LANCZOS).save(os.path.join(OUT, "logo-160.png"), optimize=True)
    print("LOGO_OK", os.path.join(OUT, "logo.png"))


if __name__ == "__main__":
    main()
