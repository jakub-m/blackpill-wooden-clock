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


def glyph_file_name(ch: str) -> str:
    # macOS filesystems are case-insensitive, so "A.png" would overwrite "a.png".
    if ch.isascii() and ch.isalnum():
        return f"{ch}_upper" if ch.isupper() else ch
    # Punctuation like "/" or ":" is not safe in file names.
    return f"U+{ord(ch):04X}"


def render_letters(
    font: ImageFont.FreeTypeFont, text: str, padding: int, italic_deg: float
) -> tuple[dict[str, Image.Image], int]:
    """Return glyph images and the baseline row, shared by all of them."""
    slant = math.tan(math.radians(italic_deg))
    chars = list(dict.fromkeys(ch for ch in text if not ch.isspace()))
    glyphs = {ch: render_line(font, ch, slant) for ch in chars}
    boxes = {ch: img.getbbox() for ch, img in glyphs.items()}
    for ch in [ch for ch, box in boxes.items() if box is None]:
        print(f"warning: '{ch}' has no glyph in this font, skipped")
        del glyphs[ch], boxes[ch]
    # Crop all glyphs to one shared vertical band, so every PNG has the same
    # height and the baseline sits on the same row. Then letters line up when
    # placed side by side. Width stays tight to each glyph's ink.
    top = min(box[1] for box in boxes.values())
    bottom = max(box[3] for box in boxes.values())
    images = {
        ch: add_border(glyphs[ch].crop((boxes[ch][0], top, boxes[ch][2], bottom)), padding)
        for ch in glyphs
    }
    # render_line() puts the baseline at row `ascent`; follow it through the crop and border.
    baseline = font.getmetrics()[0] - top + padding
    return images, baseline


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
            '  %(prog)s -f font.ttf -h 10 -t "0123456789:" -L -o digits/   one PNG per glyph'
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
                   help="output image file; with -L, output directory "
                        "(default: out.png or out.bmp, or . with -L)")
    p.add_argument("--bmp", action="store_true",
                   help="save 1-bit BMP instead of PNG; with a FILE in -o, its extension is "
                        "replaced by .bmp")
    p.add_argument("-L", "--letters", action="store_true",
                   help="write one PNG per unique non-space character instead of one image; "
                        "all share the same height and baseline. Names: a.png, A_upper.png, "
                        "0.png, U+003A.png for ':'. Also writes letters.tsv with columns letter, file, "
                        "baseline (row index of the baseline from the top of the PNG: the ink of "
                        "'H' ends on row baseline-1)")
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
    if args.letters:
        out_dir = Path(args.output or ".")
        out_dir.mkdir(parents=True, exist_ok=True)
        images, baseline = render_letters(font, text, args.padding, args.italic)
        rows = ["letter\tfile\tbaseline"]
        for ch, img in images.items():
            file_name = f"{glyph_file_name(ch)}{ext}"
            img = upscale(img, args.scale)
            img.save(out_dir / file_name)
            # Whitespace is skipped, so no tab or newline can break the TSV.
            rows.append(f"{ch}\t{file_name}\t{baseline * args.scale}")
            print(f"saved {out_dir / file_name} ({img.width}x{img.height})")
        tsv_path = out_dir / "letters.tsv"
        tsv_path.write_text("\n".join(rows) + "\n")
        print(f"saved {tsv_path}")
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
