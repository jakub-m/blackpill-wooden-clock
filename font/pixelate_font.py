#!/usr/bin/env python3

# 100% vibe coded.

"""Render a TTF font as pixel art: glyphs of a fixed pixel height, no
antialiasing."""

import argparse
import math
import string
from dataclasses import dataclass
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFont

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


# "|" spans from above the capitals to below the descenders in most fonts; the
# space keeps it from touching the first glyph of the line.
LINE_PREFIX = "| "


def _draw_text(font: ImageFont.FreeTypeFont, text: str, height: int, width: int = 0, x: float = 0) -> Image.Image:
    width = max(width, 1, math.ceil(x) + font.getbbox(text, mode="1", anchor="la")[2] + 1)
    # Ink is 1 on 0 so getbbox() can later find the content for cropping.
    img = Image.new("1", (width, height), 0)
    draw = ImageDraw.Draw(img)
    # fontmode "1" disables antialiasing, so every pixel is on or off.
    draw.fontmode = "1"
    draw.text((x, 0), text, font=font, fill=1, anchor="la")
    return img


def hollow(img: Image.Image) -> Image.Image:
    """Keep only the border of the ink: pixels with a background pixel (or the
    image edge) as a left/right/up/down neighbour. 4-neighbour erosion leaves
    an 8-connected outline 1 px thick, so diagonal strokes stay unbroken."""
    w, h = img.size
    padded = Image.new("1", (w + 2, h + 2), 0)
    padded.paste(img, (1, 1))
    inside = padded
    for dx, dy in ((1, 0), (-1, 0), (0, 1), (0, -1)):
        # offset() wraps around, which is harmless: the 1 px padding is empty.
        inside = ImageChops.logical_and(inside, ImageChops.offset(padded, dx, dy))
    return ImageChops.logical_and(padded, ImageChops.invert(inside)).crop((1, 1, w + 1, h + 1))


def render_line(font: ImageFont.FreeTypeFont, line: str, slant: float, style: str = "solid") -> Image.Image:
    img = _render_line_solid(font, line, slant)
    return hollow(img) if style == "hollow" else img


def _render_line_solid(font: ImageFont.FreeTypeFont, line: str, slant: float) -> Image.Image:
    ascent, descent = font.getmetrics()
    height = ascent + descent
    # Pillow places a text bitmap by rounding the string's outline box. For some
    # single glyphs ("m" in Gothic 821) that rounding puts the glyph 1 px above
    # the baseline, while the same glyph inside a longer string sits correctly.
    # So draw a fixed tall prefix in front of every line, then remove it: every
    # glyph is then placed the same way, as in normal text.
    prefix = LINE_PREFIX
    # Pillow draws at sub-pixel x positions, and a glyph drawn at x = 0.4 gets a
    # different pixel pattern than at x = 0. Shift the prefix so the line starts
    # on a whole pixel, as when the line is drawn alone.
    pen_x = math.ceil(font.getlength(prefix))
    shift = pen_x - font.getlength(prefix)
    full = _draw_text(font, prefix + line, height, x=shift)
    ink = ImageChops.logical_xor(full, _draw_text(font, prefix, height, full.width, x=shift))
    # Cut at a fixed x, not at the ink edge, so lines keep their left bearing
    # relative to each other. The 2 px margin keeps glyphs that start left of
    # their pen position. Callers crop the empty columns.
    x0 = max(0, pen_x - 2)
    img = ink.crop((x0, 0, max(x0 + 1, ink.width), height))
    width = img.width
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


def render(font: ImageFont.FreeTypeFont, text: str, spacing: int, padding: int, italic_deg: float,
           style: str = "solid") -> Image.Image:
    slant = math.tan(math.radians(italic_deg))
    # Render line by line so every line is sheared around its own baseline;
    # shearing the whole block would shift each line sideways by a different amount.
    lines = [render_line(font, line, slant, style) for line in text.split("\n")]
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


@dataclass
class GlyphSet:
    inks: dict[str, Image.Image]  # tight-width, shared-height ink (1 = ink); empty for space/DEL
    height: int
    baseline: int
    underline: int
    strikethrough: int


@dataclass
class MonoGroup:
    chars: list[str]  # in image order
    width: int
    is_full_ascii: bool


def render_glyphs(font: ImageFont.FreeTypeFont, italic_deg: float, ref: str, chars: list[str],
                  style: str = "solid") -> GlyphSet:
    slant = math.tan(math.radians(italic_deg))
    # Fonts draw a "missing glyph" box for DEL, so keep its cell empty.
    glyphs = {ch: render_line(font, ch if ch.isprintable() else "", slant, style) for ch in chars}
    boxes = {ch: img.getbbox() for ch, img in glyphs.items()}
    for ch, box in boxes.items():
        if box is None and ch.isprintable() and not ch.isspace():
            print(f"warning: {ch!r} has no glyph in this font, its cell is empty")
    # Height and baseline come from all chosen glyphs, even when they are split
    # into width groups. Then every group font has the same height and baseline,
    # and text drawn with different groups on one line lines up.
    top = min(box[1] for box in boxes.values() if box)
    bottom = max(box[3] for box in boxes.values() if box)
    inks = {
        ch: glyphs[ch].crop((box[0], top, box[2], bottom)) if box else Image.new("1", (0, bottom - top))
        for ch, box in boxes.items()
    }
    # embedded-graphics defines baseline as the last ink row of "A" (see its
    # test_baseline()), which is one row above where the pen baseline is.
    baseline = font.getmetrics()[0] - top - 1
    ref_top = font.getbbox(ref, mode="1", anchor="la")[1] - top
    return GlyphSet(
        inks=inks,
        height=bottom - top,
        baseline=baseline,
        underline=min(baseline + 2, bottom - top - 1),
        strikethrough=(ref_top + baseline) // 2,
    )


def split_by_width(gs: GlyphSet, n_groups: int, is_full_ascii: bool) -> list[MonoGroup]:
    if n_groups <= 1:
        width = max(img.width for img in gs.inks.values())
        return [MonoGroup(chars=list(gs.inks), width=width, is_full_ascii=is_full_ascii)]
    widths = {ch: img.width for ch, img in gs.inks.items() if img.width > 0}
    distinct = sorted(set(widths.values()))
    count = [sum(1 for w in widths.values() if w == d) for d in distinct]
    k = len(distinct)
    n_groups = min(n_groups, k)

    def waste(i: int, j: int) -> int:
        # Empty columns if widths distinct[i..j] share one cell of width distinct[j].
        return sum(count[t] * (distinct[j] - distinct[t]) for t in range(i, j + 1))

    # Split the sorted widths into n_groups ranges with the least total empty
    # space. Splits fall only between different widths, so each group has its
    # own cell width and every glyph lands in exactly one group.
    INF = float("inf")
    best = [[INF] * k for _ in range(n_groups + 1)]
    cut = [[0] * k for _ in range(n_groups + 1)]
    for j in range(k):
        best[1][j] = waste(0, j)
    for g in range(2, n_groups + 1):
        for j in range(g - 1, k):
            for i in range(g - 1, j + 1):
                cost = best[g - 1][i - 1] + waste(i, j)
                if cost < best[g][j]:
                    best[g][j], cut[g][j] = cost, i
    bounds, j = [], k - 1
    for g in range(n_groups, 0, -1):
        i = cut[g][j] if g > 1 else 0
        bounds.append((distinct[i], distinct[j]))
        j = i - 1
    groups = []
    for lo, hi in reversed(bounds):
        # Space goes into every group, so each font can draw spaces on its own.
        chars = [" "] + [ch for ch, w in widths.items() if lo <= w <= hi]
        groups.append(MonoGroup(chars=chars, width=hi, is_full_ascii=False))
    return groups


def build_sheet(gs: GlyphSet, group: MonoGroup) -> Image.Image:
    cols = min(MONO_COLUMNS, len(group.chars))
    rows = math.ceil(len(group.chars) / cols)
    sheet = Image.new("1", (cols * group.width, rows * gs.height), 0)
    for i, ch in enumerate(group.chars):
        ink = gs.inks[ch]
        if ink.width == 0:
            continue
        # Center each glyph: the source font is proportional, so narrow glyphs
        # like "i" would otherwise stick to the left edge of their cell.
        x = (i % cols) * group.width + (group.width - ink.width) // 2
        sheet.paste(ink, (x, (i // cols) * gs.height))
    return sheet


def rust_str(chars: list[str]) -> str:
    return "".join("\\" + ch if ch in '"\\' else ch for ch in chars)


def monofont_rust(name: str, raw_file: str, sheet_width: int, gs: GlyphSet, group: MonoGroup) -> str:
    if group.is_full_ascii:
        header = "Glyphs 0x20..=0x7F"
        mapping_expr = "&mapping::ASCII"
        imports = "mapping, DecorationDimensions, MonoFont"
    else:
        header = f"Glyphs: {''.join(group.chars)!r}"
        # Unknown chars draw "?" when this group has it, else a space (index 0).
        replacement = group.chars.index("?") if "?" in group.chars else 0
        mapping_expr = f'&StrGlyphMapping::new("{rust_str(group.chars)}", {replacement})'
        imports = "mapping::StrGlyphMapping, DecorationDimensions, MonoFont"
    cols = min(MONO_COLUMNS, len(group.chars))
    return f"""// Generated by pixelate_font.py. {header}, {cols} per row.
use embedded_graphics::{{
    geometry::Size,
    image::ImageRaw,
    mono_font::{{{imports}}},
}};

pub const {name}: MonoFont = MonoFont {{
    image: ImageRaw::new(include_bytes!("{raw_file}"), {sheet_width}),
    glyph_mapping: {mapping_expr},
    character_size: Size::new({group.width}, {gs.height}),
    character_spacing: 1,
    baseline: {gs.baseline},
    underline: DecorationDimensions::new({gs.underline}, 1),
    strikethrough: DecorationDimensions::new({gs.strikethrough}, 1),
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
            '  %(prog)s -f font.ttf -h 10 -M -o clock_font         embedded-graphics MonoFont\n'
            '  %(prog)s -f font.ttf -h 16 --style hollow -s 4      outline-only glyphs'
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
                   help="build an embedded-graphics MonoFont from the characters of --text, in "
                        "that order, plus space; without --text, from printable ASCII (0x20-0x7E; "
                        "0x7F is an empty cell). Glyphs sit on one grid, 16 per row, in cells of one "
                        "size: height and width come from the tallest and widest glyph. Writes "
                        "PATH.bmp (1-bit, white = ink), PATH.raw (ImageRaw data, 1 = ink) and "
                        "PATH.rs (MonoFont const). Ignores --bmp, --scale, --padding, --spacing")
    p.add_argument("-g", "--groups", type=int, default=1, metavar="N",
                   help="with -M, split the glyphs into N fonts by ink width, so narrow glyphs get "
                        "narrow cells. Groups are picked to waste the least empty space. Each "
                        "group gets PATH_wW.{bmp,raw,rs}, W = cell width; all share height and "
                        "baseline, and all include space (default: 1, one font)")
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
    p.add_argument("--style", choices=("solid", "hollow"), default="solid",
                   help="'hollow' keeps only a 1 px border of every glyph and clears its inside "
                        "(default: solid)")
    args = p.parse_args()

    text = args.text.replace("\\n", "\n") if args.text else DEFAULT_TEXT
    font = find_font_size(args.font, args.height, args.ref)
    print(f"font size {font.size}pt -> '{args.ref}' {args.height}px")

    ext = ".bmp" if args.bmp else ".png"
    if args.monofont:
        stem = Path(args.output or "font").with_suffix("")
        stem.parent.mkdir(parents=True, exist_ok=True)
        if args.text:
            # Space first: it is the replacement glyph (index 0) for characters
            # the font does not have, and text needs spaces anyway.
            chars = list(dict.fromkeys(" " + "".join(ch for ch in text if not ch.isspace())))
        else:
            chars = [chr(c) for c in range(MONO_FIRST, MONO_LAST + 1)]
        gs = render_glyphs(font, args.italic, args.ref, chars, args.style)
        groups = split_by_width(gs, args.groups, is_full_ascii=not args.text)
        for group in groups:
            # Width in the name keeps group files apart and tells which is which.
            path = stem if len(groups) == 1 else stem.with_name(f"{stem.name}_w{group.width}")
            sheet = build_sheet(gs, group)
            # PIL packs mode "1" rows MSB first, padded to whole bytes, with set
            # pixel = 1. This is the layout ImageRaw<BinaryColor> reads, ink = On.
            path.with_suffix(".raw").write_bytes(sheet.tobytes())
            # Same polarity as the .raw data: white (1) = ink, black (0) = background.
            sheet.save(path.with_suffix(".bmp"))
            const_name = "".join(c if c.isalnum() else "_" for c in path.name).upper()
            path.with_suffix(".rs").write_text(
                monofont_rust(const_name, path.with_suffix(".raw").name, sheet.width, gs, group)
            )
            glyphs = "".join(ch for ch in group.chars if ch.isprintable())
            print(f"{path}.{{bmp,raw,rs}}: cell {group.width}x{gs.height}, {len(group.chars)} glyphs: {glyphs}")
        print(f"baseline {gs.baseline} (same for all)")
        return

    output = Path(args.output or "out.png").with_suffix(ext)
    img = upscale(render(font, text, args.spacing, args.padding, args.italic, args.style), args.scale)
    img.save(output)
    print(f"saved {output} ({img.width}x{img.height})")


def upscale(img: Image.Image, scale: int) -> Image.Image:
    if scale <= 1:
        return img
    return img.resize((img.width * scale, img.height * scale), Image.NEAREST)


if __name__ == "__main__":
    main()
