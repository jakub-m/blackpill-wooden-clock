# Notes
# - Dead time keeps nmos disabled. Investigate, and fix.

import matplotlib.pyplot as plt
from PySpice.Spice.NgSpice.Shared import NgSpiceShared

# this must be at the very top
NgSpiceShared.LIBRARY_PATH = "/opt/homebrew/lib/libngspice.dylib"

import argparse
import subprocess
import wave
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np
from PySpice.Spice.Netlist import Circuit
from PySpice.Unit import u_F, u_H, u_Ohm, u_s, u_V

# --- Sine PWM helper ---

# CCR3 values from rust/emb/examples/pwn_sine/main.rs, one per PWM period.
SINE_SAMPLES = [
    360,
    383,
    405,
    427,
    450,
    471,
    493,
    513,
    533,
    553,
    572,
    589,
    606,
    622,
    637,
    651,
    664,
    675,
    686,
    695,
    702,
    709,
    714,
    717,
    719,
    720,
    719,
    717,
    714,
    709,
    702,
    695,
    686,
    675,
    664,
    651,
    637,
    622,
    606,
    589,
    572,
    553,
    533,
    513,
    493,
    471,
    450,
    427,
    405,
    383,
    360,
    337,
    315,
    293,
    270,
    249,
    227,
    207,
    187,
    167,
    148,
    131,
    114,
    98,
    83,
    69,
    56,
    45,
    34,
    25,
    18,
    11,
    6,
    3,
    1,
    0,
    1,
    3,
    6,
    11,
    18,
    25,
    34,
    45,
    56,
    69,
    83,
    98,
    114,
    131,
    148,
    167,
    187,
    207,
    227,
    249,
    270,
    293,
    315,
    337,
]


def build_ocref_intervals(
    samples: list[int], max_duty: int, period_s: float, run_s: float
) -> tuple[list[tuple[float, float]], list[tuple[float, float]]]:
    """High and low intervals of TIM1 OCref (PWM mode 1: high while CNT < CCR)."""
    period_count = round(run_s / period_s)
    segments = []
    for period_index in range(period_count):
        start_s = period_index * period_s
        end_s = start_s + period_s
        width_s = period_s * samples[period_index % len(samples)] / max_duty
        if width_s > 0:
            segments.append([start_s, start_s + width_s, True])
        if width_s < period_s:
            segments.append([start_s + width_s, end_s, False])

    # Join equal levels across periods: a full-width period followed by a
    # high period has no edge, so the dead time must not be inserted there.
    joined = [segments[0]]
    for segment in segments[1:]:
        if segment[2] == joined[-1][2]:
            joined[-1][1] = segment[1]
        else:
            joined.append(segment)

    high = [(start_s, end_s) for start_s, end_s, level in joined if level]
    low = [(start_s, end_s) for start_s, end_s, level in joined if not level]
    return high, low


def build_gate_points(
    on_intervals: list[tuple[float, float]],
    dead_time_s: float,
    edge_s: float,
    run_s: float,
    on_v: float,
    off_v: float,
) -> list[tuple[float, float]]:
    """Gate waveform that turns on dead_time_s after each OCref edge, as the
    TIM1 dead-time generator does. Pulses shorter than the dead time vanish."""
    points = [(0.0, off_v)]
    for start_s, end_s in on_intervals:
        on_s = start_s + dead_time_s
        if on_s >= end_s:
            continue
        points += [(on_s, off_v), (on_s + edge_s, on_v), (end_s, on_v)]
        if end_s < run_s:
            points.append((end_s + edge_s, off_v))
    if points[-1][0] < run_s:
        points.append((run_s, points[-1][1]))
    return points


PWM_PERIOD_S = 10e-6
PWM_MAX_DUTY = 720
PWM_DEAD_TIME_S = 1e-6
PWM_EDGE_S = 10e-9

parser = argparse.ArgumentParser()
parser.add_argument(
    "--print",
    action="store_true",
    help="print the speaker voltage per PWM period instead of plotting it",
)
parser.add_argument(
    "--wav",
    type=Path,
    help="write the speaker voltage to this WAV file and play it with afplay",
)
parser.add_argument(
    "--wav-len-s",
    type=float,
    help="length of the WAV in seconds; the simulated samples repeat in a loop "
    "to fill it. Default: the simulated duration",
)
parser.add_argument(
    "--show",
    action=argparse.BooleanOptionalAction,
    default=True,
    help="open the plot window (default); --no-show skips it, e.g. for --wav runs",
)
parser.add_argument(
    "--sim-cycles-n", type=int, default=1, help="number of cycles to simulate"
)

# SIMULATION TIME
PWM_RUN_S = 1e-3

args = parser.parse_args()

PWM_RUN_S = PWM_RUN_S * args.sim_cycles_n

# --- Define circuit ---

circuit = Circuit("PMOS PWM Simulation")

# Level-1 models tuned to the datasheet threshold and on-resistance at 3.3 V
# gate drive: Rds(on) ~ 1 / (KP * (|Vgs| - |VTO|)) with the default W = L.
# The ngspice defaults (KP = 2e-5) give ~15 kΩ and almost no speaker current.
# AO3401A: VTO ~ -0.9 V, Rds(on) ~ 70 mΩ at Vgs = -3.3 V.
circuit.model(name="PMOS", modele_type="PMOS", VTO=-0.9, KP=6)
# AO3400A: VTO ~ 1.05 V, Rds(on) ~ 40 mΩ at Vgs = 3.3 V.
circuit.model(name="NMOS", modele_type="NMOS", VTO=1.05, KP=11)


VCC = 3.3
node_vcc = "vcc"
node_gnd = circuit.gnd
node_gate_pmos = "node_gate_pmos"
node_gate_nmos = "node_gate_nmos"

ocref_high, ocref_low = build_ocref_intervals(
    samples=SINE_SAMPLES,
    max_duty=PWM_MAX_DUTY,
    period_s=PWM_PERIOD_S,
    run_s=PWM_RUN_S,
)

# CH3 (PA10) is active low and drives the PMOS: low connects VCC.
# CH3N (PB15) is active high and drives the NMOS: high connects GND.
# Both are off during the dead time: PA10 high, PB15 low.
circuit.PieceWiseLinearVoltageSource(
    name="pwm_pos",
    node_plus=node_gate_pmos,
    node_minus=node_gnd,
    values=[
        (t_s @ u_s, v_v @ u_V)
        for t_s, v_v in build_gate_points(
            ocref_high, PWM_DEAD_TIME_S, PWM_EDGE_S, PWM_RUN_S, on_v=0.0, off_v=VCC
        )
    ],
)

circuit.PieceWiseLinearVoltageSource(
    name="pwm_neg",
    node_plus=node_gate_nmos,
    node_minus=node_gnd,
    values=[
        (t_s @ u_s, v_v @ u_V)
        for t_s, v_v in build_gate_points(
            ocref_low, PWM_DEAD_TIME_S, PWM_EDGE_S, PWM_RUN_S, on_v=VCC, off_v=0.0
        )
    ],
)


circuit.V(name="cc", plus=node_vcc, minus=node_gnd, dc_value=3.3 @ u_V)

circuit.R(name="8", plus=node_vcc, minus=node_gate_pmos, resistance=10_000 @ u_Ohm)

node_mos_drains = "mos_drains"

circuit.M(
    name="Q8",
    drain=node_mos_drains,
    gate=node_gate_pmos,
    source=node_vcc,
    bulk=node_vcc,
    model="PMOS",
)


circuit.R(
    name="9",
    plus=node_gnd,
    minus=node_gate_nmos,
    resistance=10_000 @ u_Ohm,
)


circuit.M(
    name="Q2",
    drain=node_mos_drains,
    gate=node_gate_nmos,
    source=node_gnd,
    bulk=node_gnd,
    model="NMOS",
)

node_aud_pos = "aud_pos"
node_aud_neg = "aud_neg"

L12_H = 330e-6
C13_F = 4.7e-6
SPEAKER_OHM = 8
C14_F = 220e-6


def steady_state_start() -> tuple[float, float, float]:
    """L12 current, C13 voltage and C14 voltage at t = 0 in steady state.

    Started at rest, C14 settles through the speaker with tau = 8 Ω * 220 µF
    = 1.76 ms, longer than the run, so the output would drift for the whole
    run. The filter is linear, so its steady state follows from the mean drain
    voltage (DC) and the 1 kHz phasor of the drain voltage. Harmonics and
    dead-time effects are ignored; what they leave decays in about 0.1 ms.
    """
    period_count = len(SINE_SAMPLES)
    drain_v = VCC * np.array(SINE_SAMPLES) / PWM_MAX_DUTY
    phase = 2 * np.pi * (np.arange(period_count) + 0.5) / period_count
    drain_dc_v = drain_v.mean()
    drain_ac_v = 2 / period_count * np.sum(drain_v * np.exp(-1j * phase))

    w = 2 * np.pi / (period_count * PWM_PERIOD_S)
    z_c13 = 1 / (1j * w * C13_F)
    z_load = SPEAKER_OHM + 1 / (1j * w * C14_F)
    z_out = z_c13 * z_load / (z_c13 + z_load)
    i_l12 = drain_ac_v / (1j * w * L12_H + z_out)
    v_c13 = i_l12 * z_out
    v_c14 = v_c13 / z_load / (1j * w * C14_F)

    # Phasors are x(t) = Re(X e^(jwt)), so the value at t = 0 is Re(X).
    return i_l12.real, drain_dc_v + v_c13.real, drain_dc_v + v_c14.real


l12_start_a, c13_start_v, c14_start_v = steady_state_start()

circuit.L(
    name="12",
    plus=node_mos_drains,
    minus=node_aud_pos,
    inductance=L12_H @ u_H,
    initial_condition=l12_start_a,
)

circuit.C(
    name="13",
    plus=node_aud_pos,
    minus=node_gnd,
    capacitance=C13_F @ u_F,
    initial_condition=c13_start_v,
)

circuit.R(
    name="audio_load",
    plus=node_aud_pos,
    minus=node_aud_neg,
    resistance=SPEAKER_OHM @ u_Ohm,
)


circuit.C(
    name="14",
    plus=node_aud_neg,
    minus=node_gnd,
    capacitance=C14_F @ u_F,
    initial_condition=c14_start_v,
)


# --- Generate ngspice netlist ---

# PySpice adds the element letter to the name, so the number alone gives L12, not LL12.

netlist = f"""
{circuit}

.control
set wr_singlescale
set wr_vecnames
tran 10n {PWM_RUN_S} uic
wrdata simulation.dat v({node_gate_pmos}) v({node_gate_nmos}) v({node_mos_drains}) v({node_aud_pos}) v({node_aud_neg}) v({node_vcc}) i(L12)
quit
.endc

.end
"""

Path("circuit.cir").write_text(netlist)

# In --print mode only the value table goes to stdout, so it can be compared
# or diffed between runs.
if not args.print:
    print(netlist)


# --- Execute ngspice ---

subprocess.run(
    ["ngspice", "-b", "circuit.cir"],
    check=True,
    stdout=subprocess.DEVNULL if args.print else None,
)


# --- Read simulation results ---

data = np.loadtxt("simulation.dat", skiprows=1)

time = data[:, 0] * 1e6
gate_pmos = data[:, 1]
gate_nmos = data[:, 2]
mos_drains = data[:, 3]
aud_pos = data[:, 4]
aud_neg = data[:, 5]
vcc = data[:, 6]
speaker = aud_pos - aud_neg
inductor_a = data[:, 7]


# --- Write and play WAV ---

AUDIO_RATE_HZ = 48_000


def write_wav(
    path: Path, time_s: np.ndarray, speaker_v: np.ndarray, wave_length_s: float | None
) -> None:
    """Resample the ngspice output, which has variable steps, to a fixed rate and
    write it as 16-bit mono. The samples repeat until wave_length_s is filled."""
    audio_time_s = np.arange(0, time_s[-1], 1 / AUDIO_RATE_HZ)
    audio_v = np.interp(audio_time_s, time_s, speaker_v)
    # The filter output sits on a DC offset from the charged caps. That offset is
    # not audio, so it is removed before scaling to use the full 16-bit range.
    audio_v = audio_v - audio_v.mean()
    peak_v = np.abs(audio_v).max()
    if wave_length_s is not None:
        # np.resize repeats the array from the start, so the loop joins cleanly
        # only if the simulated run is a whole number of sine periods.
        audio_v = np.resize(audio_v, round(wave_length_s * AUDIO_RATE_HZ))
    samples = np.round(audio_v / peak_v * 0.9 * 32767).astype("<i2")
    with wave.open(str(path), "wb") as wav_file:
        wav_file.setnchannels(1)
        wav_file.setsampwidth(2)
        wav_file.setframerate(AUDIO_RATE_HZ)
        wav_file.writeframes(samples.tobytes())


# --- Print values ---


def print_period_values(time_us: np.ndarray, speaker_v: np.ndarray) -> None:
    """Mean speaker voltage per PWM period next to the best-fit sine.

    The mean over a period removes the PWM ripple, so what is left is the
    audio signal. The sine is fitted (amplitude, phase, offset) because the
    LC filter delays the signal and the 220 µF cap shifts its DC level, and
    neither of those is distortion.
    """
    period_us = PWM_PERIOD_S * 1e6
    period_count = round(PWM_RUN_S / PWM_PERIOD_S)
    starts_us = np.arange(period_count) * period_us
    means_v = np.array(
        [
            speaker_v[(time_us >= t0) & (time_us < t0 + period_us)].mean()
            for t0 in starts_us
        ]
    )

    sine_period_us = len(SINE_SAMPLES) * period_us
    phase = 2 * np.pi * (starts_us + period_us / 2) / sine_period_us
    basis = np.column_stack([np.sin(phase), np.cos(phase), np.ones_like(phase)])
    coef, *_ = np.linalg.lstsq(basis, means_v, rcond=None)
    fit_v = basis @ coef
    error_v = means_v - fit_v

    print(
        f"{'i':>4} {'t_us':>7} {'sample':>6} {'speaker_v':>10} {'sine_v':>10} {'error_v':>10}"
    )
    for i, (t0, mean, fit, err) in enumerate(zip(starts_us, means_v, fit_v, error_v)):
        sample = SINE_SAMPLES[i % len(SINE_SAMPLES)]
        print(f"{i:4d} {t0:7.1f} {sample:6d} {mean:10.4f} {fit:10.4f} {err:10.4f}")

    amplitude_v = np.hypot(coef[0], coef[1])
    rms_error_v = np.sqrt(np.mean(error_v**2))
    print(f"sine amplitude {amplitude_v:.4f} V, offset {coef[2]:.4f} V")
    print(f"error max {np.abs(error_v).max():.4f} V, rms {rms_error_v:.4f} V")
    print(
        f"error rms / sine rms {20 * np.log10(rms_error_v / (amplitude_v / np.sqrt(2))):.1f} dB"
    )


if args.wav is not None:
    write_wav(args.wav, data[:, 0], speaker, args.wav_len_s)
    print(f"WAV: {args.wav}")

if args.print:
    print_period_values(time, speaker)
    raise SystemExit


# --- Plot ---

plt.figure(figsize=(12, 6))

plt.plot(time, gate_pmos, label="Gate PMOS")
plt.plot(time, gate_nmos, label="Gate NMOS")
# plt.plot(time, mos_drains, label="MOS drains")
# plt.plot(time, speaker, label="Speaker voltage (aud_pos - aud_neg)")

# Current has its own unit, so it gets a second y-axis instead of sharing volts.
ax = plt.gca()
ax_current = ax.twinx()
ax_current.plot(time, inductor_a, color="tab:green", label="Current through L12")
ax_current.set_ylabel("Current (A)")

plt.xlabel("Time (µs)")
ax.set_ylabel("Voltage (V)")
plt.title("PMOS PWM Simulation")
lines = ax.get_lines() + ax_current.get_lines()
ax.legend(lines, [line.get_label() for line in lines])
plt.grid(True)

if args.show:
    plt.show()
