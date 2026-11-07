#!/usr/bin/env python3

# 100% vibe coded.

"""Render a TTF font as pixel art: glyphs of a fixed pixel height, no
antialiasing."""

import argparse
import math
import string
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

DEFAULT_TEXT = "\n".join([
    string.ascii_uppercase,
    string.ascii_lowercase,
    string.digits + " " + string.punctuation,
])


def find_font_size(font_path: str, target_px: int, ref: str) -> ImageFont.FreeTypeFont:
    # TTF size is in em units, not visible glyph height. Search for the size where
    # the reference glyphs are exactly target_px tall when rendered without AA.
    best = None
    for size in range(1, target_px * 4):
        font = ImageFont.truetype(font_path, size)
        _, top, _, bottom = font.getbbox(ref, mode="1")
        if bottom - top > target_px:
            break
        best = font
    if best is None:
        raise SystemExit(f"Cannot fit '{ref}' into {target_px}px")
    return best


def render_line(font: ImageFont.FreeTypeFont, line: str, slant: float) -> Image.Image:
    ascent, descent = font.getmetrics()
    height = ascent + descent
    width = max(1, font.getbbox(line, mode="1")[2] if line else 1)
    # Ink is 1 on 0 so getbbox() can later find the content for cropping.
    img = Image.new("1", (width, height), 0)
    draw = ImageDraw.Draw(img)
    # fontmode "1" disables antialiasing, so every pixel is on or off.
    draw.fontmode = "1"
    draw.text((0, 0), line, font=font, fill=1, anchor="la")
    if slant == 0:
        return img
    # Shear the 1-bit bitmap instead of the outline: rows shift in whole pixels,
    # which gives the stair-step look of hand-made pixel italics. Pivot on the
    # baseline so glyphs keep their position; descenders lean left of it.
    margin = math.ceil(slant * descent)
    out_width = width + math.ceil(slant * height)
    return img.transform(
        (out_width, height),
        Image.AFFINE,
        (1, slant, -margin - slant * ascent, 0, 1, 0),
        resample=Image.NEAREST,
        fillcolor=0,
    )


def render(font: ImageFont.FreeTypeFont, text: str, spacing: int, padding: int, italic_deg: float) -> Image.Image:
    slant = math.tan(math.radians(italic_deg))
    # Render line by line so every line is sheared around its own baseline;
    # shearing the whole block would shift each line sideways by a different amount.
    lines = [render_line(font, line, slant) for line in text.split("\n")]
    pitch = lines[0].height + spacing
    sheet = Image.new("1", (max(l.width for l in lines), pitch * len(lines)), 0)
    for i, line_img in enumerate(lines):
        sheet.paste(line_img, (0, i * pitch))
    return add_border(sheet.crop(sheet.getbbox()), padding)


def add_border(ink: Image.Image, padding: int) -> Image.Image:
    img = Image.new("1", (ink.width + 2 * padding, ink.height + 2 * padding), 1)
    img.paste(0, (padding, padding), mask=ink)
    return img


# Same range as embedded_graphics::mono_font::mapping::ASCII ("\0\u{20}\u{7f}"), so
# glyph index = code - 0x20 and the Rust side can use that mapping as is.
# 0x7F (DEL) is in the range, so it gets an empty cell.
MONO_FIRST, MONO_LAST = 0x20, 0x7F
MONO_COLUMNS = 16


def render_monofont(font: ImageFont.FreeTypeFont, italic_deg: float, ref: str) -> tuple[Image.Image, dict[str, int]]:
    """Return the glyph sheet (ink = 1) and the MonoFont metrics."""
    slant = math.tan(math.radians(italic_deg))
    chars = [chr(c) for c in range(MONO_FIRST, MONO_LAST + 1)]
    # Fonts draw a "missing glyph" box for DEL, so keep its cell empty.
    glyphs = [render_line(font, ch if ch.isprintable() else "", slant) for ch in chars]
    boxes = [img.getbbox() for img in glyphs]
    for ch, box in zip(chars, boxes):
        if box is None and ch.isprintable() and not ch.isspace():
            print(f"warning: {ch!r} has no glyph in this font, its cell is empty")
    inked = [box for box in boxes if box]
    # One cell size for all glyphs: tall enough for the highest and lowest ink,
    # wide enough for the widest glyph. A narrower cell would clip "W" or "@".
    top = min(box[1] for box in inked)
    bottom = max(box[3] for box in inked)
    cell_w = max(box[2] - box[0] for box in inked)
    cell_h = bottom - top
    rows = math.ceil(len(chars) / MONO_COLUMNS)
    sheet = Image.new("1", (MONO_COLUMNS * cell_w, rows * cell_h), 0)
    for i, (img, box) in enumerate(zip(glyphs, boxes)):
        if box is None:
            continue
        ink = img.crop((box[0], top, box[2], bottom))
        # Center each glyph: the source font is proportional, so narrow glyphs
        # like "i" would otherwise stick to the left edge of their cell.
        x = (i % MONO_COLUMNS) * cell_w + (cell_w - ink.width) // 2
        sheet.paste(ink, (x, (i // MONO_COLUMNS) * cell_h))
    ascent = font.getmetrics()[0]
    # embedded-graphics defines baseline as the last ink row of "A" (see its
    # test_baseline()), which is one row above where the pen baseline is.
    baseline = ascent - top - 1
    ref_top = font.getbbox(ref, mode="1", anchor="la")[1] - top
    metrics = {
        "width": cell_w,
        "height": cell_h,
        "baseline": baseline,
        "underline": min(baseline + 2, cell_h - 1),
        "strikethrough": (ref_top + baseline) // 2,
    }
    return sheet, metrics


def monofont_rust(name: str, raw_file: str, sheet_width: int, m: dict[str, int]) -> str:
    return f"""// Generated by pixelate_font.py. Glyphs 0x20..=0x7F, {MONO_COLUMNS} per row.
use embedded_graphics::{{
    geometry::Size,
    image::ImageRaw,
    mono_font::{{mapping, DecorationDimensions, MonoFont}},
}};

pub const {name}: MonoFont = MonoFont {{
    image: ImageRaw::new(include_bytes!("{raw_file}"), {sheet_width}),
    glyph_mapping: &mapping::ASCII,
    character_size: Size::new({m["width"]}, {m["height"]}),
    character_spacing: 1,
    baseline: {m["baseline"]},
    underline: DecorationDimensions::new({m["underline"]}, 1),
    strikethrough: DecorationDimensions::new({m["strikethrough"]}, 1),
}};
"""


def main() -> None:
    # -h is taken by --height, so turn off argparse's own -h/--help and add --help back.
    p = argparse.ArgumentParser(
        add_help=False,
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=(
            "examples:\n"
            '  %(prog)s -f font.ttf -h 16 -s 4                     full alphabet, 16 px, 4x zoom\n'
            '  %(prog)s -f font.ttf -h 10 -t "12:34" -o clock.png  custom text, true pixel size\n'
            '  %(prog)s -f font.ttf -h 10 -t "MON\\nTUE" -i 8       two lines, 8 degree italic\n'
            '  %(prog)s -f font.ttf -h 12 -r "Hgy"                 12 px including descenders\n'
            '  %(prog)s -f font.ttf -h 10 -M -o clock_font         embedded-graphics MonoFont'
        ),
    )
    p.add_argument("--help", action="help", help="show this help message and exit")
    p.add_argument("-f", "--font", required=True, metavar="FILE",
                   help="path to the .ttf/.otf font file (required)")
    p.add_argument("-h", "--height", type=int, required=True, metavar="PX",
                   help="target glyph height in pixels, measured on the --ref glyphs (required)")
    p.add_argument("-t", "--text", metavar="TEXT",
                   help="text to render; use \\n for a new line (default: A-Z, a-z, digits, punctuation)")
    p.add_argument("-o", "--output", metavar="PATH",
                   help="output image file; with -M, path without extension for the 3 output "
                        "files (default: out.png or out.bmp, or font with -M)")
    p.add_argument("--bmp", action="store_true",
                   help="save 1-bit BMP instead of PNG; with a FILE in -o, its extension is "
                        "replaced by .bmp")
    p.add_argument("-M", "--monofont", action="store_true",
                   help="build an embedded-graphics MonoFont from printable ASCII (0x20-0x7E; 0x7F "
                        "is an empty cell). Glyphs sit on one grid, 16 per row, in cells of one "
                        "size: height and width come from the tallest and widest glyph. Writes "
                        "PATH.bmp (1-bit, white = ink), PATH.raw (ImageRaw data, 1 = ink) and "
                        "PATH.rs (MonoFont const). Ignores --text, --bmp, --scale, --padding, "
                        "--spacing")
    p.add_argument("-r", "--ref", default="H0", metavar="GLYPHS",
                   help="glyphs whose ink must be exactly --height px tall; 'H0' = cap/digit height, "
                        "add e.g. 'gy' to include descenders (default: H0)")
    p.add_argument("-s", "--scale", type=int, default=1, metavar="N",
                   help="enlarge output N times with square pixels, for viewing only (default: 1)")
    p.add_argument("--spacing", type=int, default=2, metavar="PX",
                   help="extra pixels between lines (default: 2)")
    p.add_argument("--padding", type=int, default=2, metavar="PX",
                   help="white border around the text in pixels, before --scale (default: 2)")
    p.add_argument("-i", "--italic", type=float, nargs="?", const=12.0, default=0.0, metavar="DEG",
                   help="slant glyphs right by DEG degrees; '-i' alone uses 12 (default: off)")
    args = p.parse_args()

    text = args.text.replace("\\n", "\n") if args.text else DEFAULT_TEXT
    font = find_font_size(args.font, args.height, args.ref)
    print(f"font size {font.size}pt -> '{args.ref}' {args.height}px")

    ext = ".bmp" if args.bmp else ".png"
    if args.monofont:
        stem = Path(args.output or "font").with_suffix("")
        stem.parent.mkdir(parents=True, exist_ok=True)
        sheet, m = render_monofont(font, args.italic, args.ref)
        # PIL packs mode "1" rows MSB first, padded to whole bytes, with set
        # pixel = 1. This is the layout ImageRaw<BinaryColor> reads, ink = On.
        stem.with_suffix(".raw").write_bytes(sheet.tobytes())
        # Same polarity as the .raw data: white (1) = ink, black (0) = background.
        sheet.save(stem.with_suffix(".bmp"))
        const_name = "".join(c if c.isalnum() else "_" for c in stem.name).upper()
        stem.with_suffix(".rs").write_text(
            monofont_rust(const_name, stem.with_suffix(".raw").name, sheet.width, m)
        )
        print(f"cell {m['width']}x{m['height']}, baseline {m['baseline']}, sheet {sheet.width}x{sheet.height}")
        print(f"saved {stem}.bmp, {stem}.raw, {stem}.rs")
        return

    output = Path(args.output or "out.png").with_suffix(ext)
    img = upscale(render(font, text, args.spacing, args.padding, args.italic), args.scale)
    img.save(output)
    print(f"saved {output} ({img.width}x{img.height})")


def upscale(img: Image.Image, scale: int) -> Image.Image:
    if scale <= 1:
        return img
    return img.resize((img.width * scale, img.height * scale), Image.NEAREST)


if __name__ == "__main__":
    main()
