"""Assembles the frames of readme-gif.mjs into a GIF (Pillow).

Usage: uv run --no-project --with pillow python -I measure/make-gif.py <frame dir> <out.gif> [width]
"""

import json
import sys
from pathlib import Path

from PIL import Image

src, out = Path(sys.argv[1]), sys.argv[2]
width = int(sys.argv[3]) if len(sys.argv) > 3 else 900
frames = json.loads((src / "frames.json").read_text())
images = []
for name, _ in frames:
    im = Image.open(src / name).convert("RGB")
    images.append(im.resize((width, round(im.height * width / im.width)), Image.LANCZOS))
# One palette for all frames (from every fourth frame), so colors do not flicker. Octree keeps the saturated
# state colors; median cut spends the palette on the dark background and washes them out.
picks = images[::4] + [images[-1]]
sample = Image.new("RGB", (width, images[0].height * len(picks)))
for k, im in enumerate(picks):
    sample.paste(im, (0, k * im.height))
palette = sample.quantize(colors=256, method=Image.Quantize.FASTOCTREE)
quantized = [im.quantize(palette=palette, dither=Image.Dither.FLOYDSTEINBERG) for im in images]
durations = [max(20, round(ms / 10) * 10) for _, ms in frames]
quantized[0].save(out, save_all=True, append_images=quantized[1:], duration=durations, loop=0, optimize=True, disposal=1)
print(f"{out}: {len(quantized)} frames, {sum(durations) / 1000:.1f} s, {Path(out).stat().st_size / 1e6:.2f} MB")
