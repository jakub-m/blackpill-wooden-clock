#!/usr/bin/env python3
import sys


def main():
    print("# REVERSE")
    samples = []
    for line in sys.stdin:
        line = line.strip()
        if line.startswith("#"):
            print(line)
            continue
        sample = int(line)
        samples.append(sample)
    max_sample = max(samples)
    for s in samples:
        print(max_sample - s)


if __name__ == "__main__":
    main()
