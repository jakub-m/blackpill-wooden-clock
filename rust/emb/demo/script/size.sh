#!/usr/bin/env bash
# Flash and RAM usage in kB, against the limits in ../memory.x.
#
# Usage: script/size.sh [release|dev]   (run from emb/demo, `just size` does it)
#
# Links against an oversized FLASH in a separate target dir, so it also reports
# a firmware that does not fit (the normal build fails to link in that case).
set -euo pipefail

profile="${1:-release}"
dir=target/size
mkdir -p "$dir"
sed -E '/FLASH/ s/LENGTH = [0-9]+K/LENGTH = 4096K/' ../memory.x > "$dir/memory.x"

if [ "$profile" = release ]; then
  flag=--release
  out=release
else
  flag=""
  out=debug
fi
DEMO_MEMORY_X="$PWD/$dir/memory.x" CARGO_TARGET_DIR="$dir" cargo build $flag 2>&1 | grep -E '^error' -A5 || true
elf="$dir/thumbv7m-none-eabi/$out/demo"

limit() { awk -v r="$1" '$1 == r {gsub(/K.*/, "", $8); print $8}' ../memory.x; }
arm-none-eabi-size "$elf" | awk -v fl="$(limit FLASH)" -v rl="$(limit RAM)" '
  NR == 2 {
    flash = ($1 + $2) / 1024; ram = ($2 + $3) / 1024
    printf "flash: %6.1f / %.0f kB  (%.0f%%)%s\n", flash, fl, 100 * flash / fl, (flash > fl) ? "  OVER LIMIT" : ""
    printf "ram:   %6.1f / %.0f kB  (%.0f%%)%s\n", ram, rl, 100 * ram / rl, (ram > rl) ? "  OVER LIMIT" : ""
  }'
