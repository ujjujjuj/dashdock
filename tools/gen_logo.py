#!/usr/bin/env python3
"""Rasterize dashdock SVG logos to RGB565 binaries for ESP boot screens."""

from __future__ import annotations

import os
import platform
import struct
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
ASSETS = os.path.join(ROOT, "assets")
LOGOS = os.path.join(ROOT, "logos")

DISPLAY_W = 176
DISPLAY_H = 220

BG = (0x0B, 0x0F, 0x14)
# Chroma-key written for transparent pixels — must match src/ui/brand.rs LOGO_TRANSPARENT.
KEY_RGB = (1, 1, 1)
BG_TOLERANCE = 14
WHITE_TOLERANCE = 18


def is_key_pixel(r: int, g: int, b: int, a: int) -> bool:
    if a < 128:
        return True
    if (
        abs(r - BG[0]) <= BG_TOLERANCE
        and abs(g - BG[1]) <= BG_TOLERANCE
        and abs(b - BG[2]) <= BG_TOLERANCE
    ):
        return True
    return (
        r >= 255 - WHITE_TOLERANCE
        and g >= 255 - WHITE_TOLERANCE
        and b >= 255 - WHITE_TOLERANCE
    )


def rgb565_be_bytes(rgba_img) -> bytes:
    from PIL import Image

    img = rgba_img.convert("RGBA")
    key = ((KEY_RGB[0] & 0xF8) << 8) | ((KEY_RGB[1] & 0xFC) << 3) | (KEY_RGB[2] >> 3)
    out = bytearray()
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = img.getpixel((x, y))
            if is_key_pixel(r, g, b, a):
                px = key
            else:
                px = ((r & 0xF8) << 8) | ((g & 0xFC) << 3) | (b >> 3)
            out.extend(struct.pack(">H", px))
    return bytes(out)


def strip_brand_bg(img) -> None:
    """Make logo SVG background pixels transparent."""
    px = img.load()
    w, h = img.size
    for y in range(h):
        for x in range(w):
            r, g, b, a = px[x, y]
            if is_key_pixel(r, g, b, a):
                px[x, y] = (0, 0, 0, 0)


def render_svg_to_png(svg_path: str, png_path: str, width: int, height: int) -> None:
    """rsvg-convert → qlmanage (macOS, 10s cap) → cairosvg."""
    run_timeout = 10

    try:
        subprocess.run(
            [
                "rsvg-convert",
                "-w",
                str(width),
                "-h",
                str(height),
                "-o",
                png_path,
                svg_path,
            ],
            check=True,
            capture_output=True,
            timeout=run_timeout,
        )
        return
    except (FileNotFoundError, subprocess.CalledProcessError, subprocess.TimeoutExpired):
        pass

    if platform.system() == "Darwin":
        out_dir = os.path.dirname(png_path) or "."
        try:
            subprocess.run(
                ["qlmanage", "-t", "-s", str(max(width, height)), "-o", out_dir, svg_path],
                check=True,
                capture_output=True,
                timeout=run_timeout,
            )
        except subprocess.TimeoutExpired as exc:
            raise SystemExit("qlmanage timed out — install librsvg: brew install librsvg") from exc
        thumb = os.path.join(out_dir, os.path.basename(svg_path) + ".png")
        if os.path.isfile(thumb):
            os.replace(thumb, png_path)
            return

    try:
        import cairosvg

        cairosvg.svg2png(
            url=svg_path,
            write_to=png_path,
            output_width=width,
            output_height=height,
        )
        return
    except ImportError as exc:
        raise SystemExit(
            "Need rsvg-convert, macOS qlmanage, or: pip install cairosvg pillow"
        ) from exc


def fit_logo_on_display(svg_path: str, out_name: str, logo_scale: float = 0.72) -> None:
    from PIL import Image

    os.makedirs(ASSETS, exist_ok=True)

    tmp = os.path.join(ASSETS, f".{out_name}.png")
    render_size = int(DISPLAY_W * logo_scale)
    render_svg_to_png(svg_path, tmp, render_size, render_size)

    logo = Image.open(tmp).convert("RGBA")
    strip_brand_bg(logo)

    # Tight crop after background removal so centering uses visible ink only.
    bbox = logo.getbbox()
    if bbox:
        logo = logo.crop(bbox)

    canvas = Image.new("RGBA", (DISPLAY_W, DISPLAY_H), (0, 0, 0, 0))

    max_w = int(DISPLAY_W * logo_scale)
    max_h = int(DISPLAY_H * 0.55)
    logo.thumbnail((max_w, max_h), Image.Resampling.LANCZOS)
    x = (DISPLAY_W - logo.width) // 2
    y = 52
    canvas.paste(logo, (x, y), logo)

    bin_path = os.path.join(ASSETS, out_name)
    with open(bin_path, "wb") as f:
        f.write(rgb565_be_bytes(canvas))

    os.remove(tmp)
    print(f"wrote {bin_path} ({DISPLAY_W}x{DISPLAY_H} RGB565)")


def main() -> None:
    portrait = os.path.join(LOGOS, "Logo with text square.svg")
    out_bin = os.path.join(ASSETS, "logo_portrait.bin")
    if not os.path.isfile(portrait):
        print(f"missing {portrait}", file=sys.stderr)
        sys.exit(1)

    if os.path.isfile(out_bin) and os.path.getmtime(out_bin) >= os.path.getmtime(portrait):
        print(f"{out_bin} up to date — delete to force rebuild")
        return

    fit_logo_on_display(portrait, "logo_portrait.bin", logo_scale=0.88)


if __name__ == "__main__":
    main()
