"""Generates the Showspot brand icon (multi-size .ico, raw RGBA for egui, site favicon)."""
import os
from PIL import Image, ImageDraw

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ICON_DIR = os.path.join(ROOT, "assets", "icon")
DOCS_DIR = os.path.join(ROOT, "docs", "assets")

TOP = (247, 210, 110)
BOTTOM = (239, 106, 75)
WHITE = (255, 255, 255, 255)


def build(size=256):
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    grad = Image.new("RGBA", (size, size))
    gd = ImageDraw.Draw(grad)
    for y in range(size):
        t = y / (size - 1)
        c = tuple(int(round(a + (b - a) * t)) for a, b in zip(TOP, BOTTOM))
        gd.line([(0, y), (size, y)], fill=c + (255,))
    mask = Image.new("L", (size, size), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, size - 1, size - 1], radius=int(size * 0.225), fill=255)
    img.paste(grad, (0, 0), mask)
    d = ImageDraw.Draw(img)

    def ring(cx, cy, outer, thick):
        x0, y0, x1, y1 = cx - outer / 2, cy - outer / 2, cx + outer / 2, cy + outer / 2
        d.rounded_rectangle([x0, y0, x1, y1], radius=outer * 0.24, outline=WHITE, width=max(2, int(round(thick))))
        inner = outer - 2 * thick - outer * 0.30
        d.rounded_rectangle(
            [cx - inner / 2, cy - inner / 2, cx + inner / 2, cy + inner / 2],
            radius=inner * 0.24,
            fill=WHITE,
        )

    # three QR-style finder patterns
    o = size * 0.255
    th = size * 0.046
    ring(size * 0.265, size * 0.265, o, th)
    ring(size * 0.735, size * 0.265, o, th)
    ring(size * 0.265, size * 0.735, o, th)

    # bottom-right data-dot cluster
    cx0, cy0 = size * 0.615, size * 0.615
    step = size * 0.083
    r = size * 0.032
    for gy in range(3):
        for gx in range(3):
            if (gx + gy) % 2 == 1 and (gx == 1 and gy == 1):
                continue
            cx = cx0 + gx * step
            cy = cy0 + gy * step
            d.ellipse([cx - r, cy - r, cx + r, cy + r], fill=WHITE)
    return img


def main():
    os.makedirs(ICON_DIR, exist_ok=True)
    os.makedirs(DOCS_DIR, exist_ok=True)
    docs_root = os.path.dirname(DOCS_DIR)  # docs/
    big = build(256)
    ico = os.path.join(ICON_DIR, "showspot.ico")
    ico_sizes = [(16, 16), (24, 24), (32, 32), (48, 48), (64, 64), (128, 128), (256, 256)]
    big.save(ico, format="ICO", sizes=ico_sizes)
    with open(os.path.join(ICON_DIR, "icon_256.rgba"), "wb") as fh:
        fh.write(big.tobytes())
    big.resize((64, 64), Image.LANCZOS).save(os.path.join(DOCS_DIR, "favicon.png"))
    big.save(os.path.join(docs_root, "favicon.ico"), format="ICO", sizes=ico_sizes)
    big.resize((180, 180), Image.LANCZOS).save(os.path.join(docs_root, "apple-touch-icon.png"))
    big.resize((512, 512), Image.LANCZOS).save(os.path.join(docs_root, "icon-512.png"))
    big.save(os.path.join(ICON_DIR, "icon_256.png"))
    print("wrote", ico)
    print("wrote icon_256.rgba", len(big.tobytes()), "bytes")
    print("wrote docs/assets/favicon.png + docs/favicon.ico, docs/apple-touch-icon.png, docs/icon-512.png")


if __name__ == "__main__":
    main()
