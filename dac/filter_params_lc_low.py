#!/usr/bin/env python3

from math import pi
import argparse


def main():
    p = argparse.ArgumentParser()
    p.add_argument("-R", type=float, default=8, help="speaker impedance")
    p.add_argument("-f", type=float, default=1_000, help="cutoff_freq")
    args = p.parse_args()
    R = float(args.R)
    f_cutoff_hz = float(args.f)

    # low pass: Z = sqrt(L/C)
    # therefore,  R_load^2 = L/C
    # cutoff f_c = 1/(2*pi*sqrt(LC))

    L = R / (2 * pi * f_cutoff_hz)
    C = 1 / (2 * pi * f_cutoff_hz * R)

    print("low pass LC filter")
    print(f"R={R}ohm")
    print(f"f={f_cutoff_hz / 1_000:.1f}kHz")
    print(f"L={L * 1_000:.1f}mH")
    print(f"C={C * 1_000_000:.1f}uF")


main()
