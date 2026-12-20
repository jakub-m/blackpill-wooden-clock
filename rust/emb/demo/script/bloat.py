#!/usr/bin/env python3
"""Flash usage breakdown of the demo firmware, by crate and by font.

Usage: script/bloat.py <elf> [top-n]     (`just bloat` builds and runs it)

- Code and named data are attributed to a crate by the first path segment of
  the demangled symbol (`<A as B>::f` counts for A).
- Font bitmaps are `include_bytes!` data, which the linker leaves as anonymous
  `.Lanon.*` symbols; they are found by searching .rodata for the contents of
  every font `.raw` file (this repo's display_menu fonts and embedded-graphics').
"""
import glob
import os
import re
import subprocess
import sys
from collections import defaultdict

elf = sys.argv[1]
top_n = int(sys.argv[2]) if len(sys.argv) > 2 else 15
here = os.path.dirname(os.path.abspath(__file__))
repo = os.path.abspath(os.path.join(here, "../../.."))

# --- sections ---------------------------------------------------------------
def sections():
    out = subprocess.run(["arm-none-eabi-objdump", "-h", elf], capture_output=True, text=True, check=True).stdout
    res = {}
    for line in out.splitlines():
        p = line.split()
        if len(p) >= 7 and p[0].isdigit():
            res[p[1]] = (int(p[2], 16), int(p[3], 16))  # size, vma
    return res

secs = sections()
flash_secs = [s for s in (".vector_table", ".text", ".rodata", ".data") if s in secs]
flash_total = sum(secs[s][0] for s in flash_secs)

# --- symbols by crate ---------------------------------------------------------
nm = subprocess.run(["arm-none-eabi-nm", "-S", "-C", "--size-sort", elf], capture_output=True, text=True, check=True).stdout
syms = []  # (addr, size, type, name)
for line in nm.splitlines():
    m = re.match(r"([0-9a-f]+) ([0-9a-f]+) (\w) (.*)", line)
    if m:
        syms.append((int(m[1], 16), int(m[2], 16), m[3], m[4]))

def crate_of(name):
    if name.startswith(".Lanon"):
        return "(anonymous rodata: strings, tables)"
    n = name.lstrip("<&*").replace("mut ", "").replace("dyn ", "")
    m = re.match(r"([A-Za-z_][A-Za-z0-9_]*)::", n)
    if m:
        return m[1]
    # `<char as core::fmt::Debug>` and friends: primitive type, use the trait's crate
    m = re.match(r"[^:]* as ([A-Za-z_][A-Za-z0-9_]*)::", n)
    if m:
        return m[1]
    if n.startswith("["):
        return "core"
    if re.match(r"(__aeabi|__div|__mul|__udiv|__umod|__mod|mem|__ashl|__lshr|__clz)", n):
        return "compiler_builtins"
    if n.startswith("_defmt") or n.startswith("__defmt"):
        return "defmt"
    if n.startswith("_embassy"):
        return "embassy"
    if n in ("__INTERRUPTS", "__RESET_VECTOR", "__EXCEPTIONS"):
        return "(vector table)"
    if re.match(r"[A-Z][A-Z0-9_]*$", n):
        return "(interrupt handlers)"
    return "(other)"

# --- fonts in .rodata ---------------------------------------------------------
def rodata_bytes():
    tmp = os.path.join(os.path.dirname(elf), "rodata.bin")
    subprocess.run(["arm-none-eabi-objcopy", "-O", "binary", "--only-section=.rodata", elf, tmp], check=True)
    with open(tmp, "rb") as f:
        return f.read()

rodata = rodata_bytes()
rodata_vma = secs[".rodata"][1]
font_files = glob.glob(os.path.join(repo, "crates/display_menu/src/font/*.raw"))
font_files += glob.glob(os.path.expanduser("~/.cargo/registry/src/*/embedded-graphics-0.8.*/fonts/raw/**/*.raw"), recursive=True)
fonts = {}  # offset -> (size, label)
for path in sorted(font_files):
    with open(path, "rb") as f:
        data = f.read()
    if len(data) < 64:
        continue
    off = rodata.find(data)
    if off < 0:
        continue
    label = ("embedded-graphics " if "embedded-graphics" in path else "display_menu ") + \
        "/".join(path.split(os.sep)[-2:]).replace(".raw", "")
    if off in fonts:  # identical bitmaps in several encodings: keep one, list aliases
        fonts[off] = (fonts[off][0], fonts[off][1] + " = " + label.split(" ", 1)[1])
    else:
        fonts[off] = (len(data), label)
font_total = sum(s for s, _ in fonts.values())

# --- byte ownership: fonts first, then symbols (no double counting) -----------
in_flash = lambda addr: 0x08000000 <= addr < 0x20000000
owner = {}  # flash address -> label
for off, (size, label) in fonts.items():
    for a in range(rodata_vma + off, rodata_vma + off + size):
        owner[a] = "(fonts)"
for addr, size, t, name in syms:
    if in_flash(addr) and size:
        c = crate_of(name)
        for a in range(addr, addr + size):
            owner.setdefault(a, c)
by_crate = defaultdict(int)
for c in owner.values():
    by_crate[c] += 1

# --- report -------------------------------------------------------------------
kb = lambda b: f"{b / 1024:7.2f} kB"
pct = lambda b: f"{100 * b / flash_total:5.1f}%"

print(f"Flash total {kb(flash_total)}")
for s in flash_secs:
    print(f"  {s:<14}{kb(secs[s][0])}  {pct(secs[s][0])}")

print(f"\nFonts (bitmaps found in .rodata): {kb(font_total)}  {pct(font_total)}")
for off, (size, label) in sorted(fonts.items(), key=lambda kv: -kv[1][0]):
    print(f"  {kb(size)}  {pct(size)}  {label}")

print("\nBy crate (each flash byte counted once; '(fonts)' = all font bitmaps above):")
for crate, size in sorted(by_crate.items(), key=lambda kv: -kv[1]):
    if size >= 64:
        print(f"  {kb(size)}  {pct(size)}  {crate}")
accounted = sum(by_crate.values())
print(f"  {kb(flash_total - accounted)}  {pct(flash_total - accounted)}  (unattributed: alignment padding, symbols without size info)")

print(f"\nTop {top_n} symbols:")
for addr, size, t, name in sorted((s for s in syms if in_flash(s[0])), key=lambda s: -s[1])[:top_n]:
    print(f"  {kb(size)}  {name[:110]}")
