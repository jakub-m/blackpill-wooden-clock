#!/usr/bin/env python3

import argparse
import sys
from pathlib import Path

ZERO = "0"
ONE = "1"

def main():
    p = argparse.ArgumentParser()
    p.add_argument("-i", "--input", type=str)
    p.add_argument("-n", "--oversampling", type=int, help="oversampling 5 means that there are 4 signal samples and 1 gap")
    args = p.parse_args()
    n_oversampling = args.oversampling
    input_path = Path(args.input)
    output_path_n = Path(Path(args.input).stem+ "_ext_n.txt")
    output_path_p = Path(Path(args.input).stem+ "_ext_p.txt")
    print(f"Save N-MOS to {output_path_n}")
    print(f"Save P-MOS to {output_path_p}")
    output_n = output_path_n.open("w")
    output_p = output_path_p.open("w")

    original_samples: list[str] = []
    samples_mos_p_n: list[tuple[str, str]] = []

    print(f"# N-MOS oversampling {n_oversampling}", file=output_n)
    print(f"# P-MOS oversampling {n_oversampling}", file=output_p)
    for line in input_path.open():
        line = line.strip()
        if line.startswith("#"):
            print(line, file=output_n)
            print(line, file=output_p)
            continue
        elif line in [ZERO, ONE]:
            original_samples.append(line)
        else:
            print(f"ERR: {line}", file=sys.stderr)

    for s in original_samples:
        if s == ZERO:
            samples_mos_p_n += [(ONE, ONE)] * (n_oversampling - 1)
        elif s == ONE:
            samples_mos_p_n += [(ZERO, ZERO)] * (n_oversampling - 1)
        else:
            raise ValueError(s)
        samples_mos_p_n += [(ONE, ZERO)]  # disable both transistors

    for sample_p, sample_n in samples_mos_p_n:
        print(sample_p, file=output_p)
        print(sample_n, file=output_n)
    output_n.close()
    output_p.close()

main()
