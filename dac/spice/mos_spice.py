import matplotlib.pyplot as plt

from PySpice.Spice.NgSpice.Shared import NgSpiceShared
# this must be at the very top
NgSpiceShared.LIBRARY_PATH = "/opt/homebrew/lib/libngspice.dylib"

from pathlib import Path
from PySpice.Spice.Netlist import Circuit
from PySpice.Unit import u_V, u_Ohm, u_s, u_uH, u_uF
import matplotlib.pyplot as plt
import numpy as np
import subprocess

# --- Varying PWM helper ---

# PulseVoltageSource holds one pulse width for the whole run, so the varying
# source is built as a piecewise-linear waveform with a new width each period.
def build_varying_pwm_points(
    period_s: float,
    run_s: float,
    width_min_s: float,
    width_max_s: float,
    edge_s: float,
    high_v: float,
    low_v: float,
) -> list[tuple[float, float]]:
    period_count = round(run_s / period_s)
    points = []
    for period_index in range(period_count):
        start_s = period_index * period_s
        width_s = width_min_s + (width_max_s - width_min_s) * period_index / (
            period_count - 1
        )
        points += [
            (start_s, high_v),
            (start_s + edge_s, low_v),
            (start_s + width_s, low_v),
            (start_s + width_s + edge_s, high_v),
        ]
    points.append((run_s, high_v))
    return points


PWM_PERIOD_S = 20e-6
PWM_RUN_S = 200e-6
PWM_WIDTH_MIN_S = 10e-6
PWM_WIDTH_MAX_S = 18e-6
PWM_EDGE_S = 10e-9

# --- Define circuit ---

circuit = Circuit("PMOS PWM Simulation")

circuit.model("PMOS", "PMOS")
circuit.model("NMOS", "NMOS")

varying_pwm_points = build_varying_pwm_points(
    period_s=PWM_PERIOD_S,
    run_s=PWM_RUN_S,
    width_min_s=PWM_WIDTH_MIN_S,
    width_max_s=PWM_WIDTH_MAX_S,
    edge_s=PWM_EDGE_S,
    high_v=3.3,
    low_v=0.0,
)

circuit.PieceWiseLinearVoltageSource(
    "pwm_var",
    node_plus="gate_var",
    node_minus=circuit.gnd,
    values=[(t_s @ u_s, v_v @ u_V) for t_s, v_v in varying_pwm_points],
)

circuit.R("gate", plus="gate", minus="gate_pmos", resistance=100 @ u_Ohm)

circuit.M(
    "1",  # instance name, becomes M1 in the netlist
    drain="out",
    gate="gate_pmos",
    source="vcc",
    bulk="vcc",  # body, tied to source
    model="PMOS",  # must match circuit.model("PMOS", "PMOS")
)

# Low-side switch on the varying PWM, so the output node is pulled down
# while the PMOS is off.
circuit.M(
    "2",
    drain="out",
    gate="gate_var",
    source=circuit.gnd,
    bulk=circuit.gnd,
    model="NMOS",
)

# Coil and capacitor form an LC low-pass. The load moves behind them so the
# output is smoothed before it reaches the resistor.
circuit.L("1", plus="out", minus="filt", inductance=100 @ u_uH)
circuit.C("1", plus="filt", minus=circuit.gnd, capacitance=1 @ u_uF)
circuit.R("load", plus="filt", minus=circuit.gnd, resistance=100 @ u_Ohm)


# --- Generate ngspice netlist ---

netlist = f"""
{circuit}

.control
set wr_singlescale
set wr_vecnames
tran 10n {PWM_RUN_S}
wrdata simulation.dat v(gate) v(out) v(vcc) v(gate_var) v(filt)
quit
.endc

.end
"""

Path("circuit.cir").write_text(netlist)

print(netlist)


# --- Execute ngspice ---

subprocess.run(
    ["ngspice", "-b", "circuit.cir"],
    check=True,
)


# --- Read simulation results ---

data = np.loadtxt("simulation.dat", skiprows=1)

time = data[:, 0] * 1e6
gate = data[:, 1]
output = data[:, 2]
vcc = data[:, 3]
gate_var = data[:, 4]
filt = data[:, 5]


# --- Plot ---

plt.figure(figsize=(12, 6))

plt.plot(time, gate, label="Gate")
plt.plot(time, output, label="Output")
plt.plot(time, vcc, label="VCC")
plt.plot(time, gate_var, label="Gate (varying PWM)")
plt.plot(time, filt, label="Filtered output")

plt.xlabel("Time (µs)")
plt.ylabel("Voltage (V)")
plt.title("PMOS PWM Simulation")
plt.legend()
plt.grid(True)

plt.show()
