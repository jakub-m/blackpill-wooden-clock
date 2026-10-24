import matplotlib.pyplot as plt
from PySpice.Spice.NgSpice.Shared import NgSpiceShared

# this must be at the very top
NgSpiceShared.LIBRARY_PATH = "/opt/homebrew/lib/libngspice.dylib"

import subprocess
from pathlib import Path

import matplotlib.pyplot as plt
import numpy as np
from PySpice.Spice.Netlist import Circuit
from PySpice.Unit import u_Ohm, u_s, u_uF, u_uH, u_V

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

circuit.model(name="PMOS", modele_type="PMOS")
circuit.model(name="NMOS", modele_type="NMOS")


VCC = 3.3
node_vcc = "vcc"
node_gnd = circuit.gnd
node_gate_pmos = "node_gate_pmos"
node_gate_nmos = "node_gate_nmos"

varying_pwm_points = build_varying_pwm_points(
    period_s=PWM_PERIOD_S,
    run_s=PWM_RUN_S,
    width_min_s=PWM_WIDTH_MIN_S,
    width_max_s=PWM_WIDTH_MAX_S,
    edge_s=PWM_EDGE_S,
    high_v=VCC,
    low_v=0.0,
)


circuit.PieceWiseLinearVoltageSource(
    name="pwm_pos",
    node_plus=node_gate_pmos,
    node_minus=node_gnd,
    values=[(t_s @ u_s, v_v @ u_V) for t_s, v_v in varying_pwm_points],
)

circuit.PieceWiseLinearVoltageSource(
    name="pwm_neg",
    node_plus=node_gate_nmos,
    node_minus=node_gnd,
    values=[(t_s @ u_s, (VCC - v_v) @ u_V) for t_s, v_v in varying_pwm_points],
)


circuit.V(name="cc", plus=node_vcc, minus=node_gnd, dc_value=3.3 @ u_V)

circuit.R(name="R8", plus=node_vcc, minus=node_gate_pmos, resistance=10_000 @ u_Ohm)

node_mos_drains = "mos_drains"

circuit.M(
    name="M8",
    drain=node_mos_drains,
    gate=node_gate_pmos,
    source=node_vcc,
    bulk=node_vcc,
    model="PMOS",
)


circuit.R(
    name="R9",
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

circuit.L(name="L12", plus=node_mos_drains, minus=node_aud_pos, inductance=330 @ u_uH)

circuit.C(name="C13", plus=node_aud_pos, minus=node_gnd, capacitance=4.7 @ u_uF)

circuit.R(
    name="audio_load", plus=node_aud_pos, minus=node_aud_neg, resistance=8 @ u_Ohm
)


circuit.C(name="C14", plus=node_aud_neg, minus=node_gnd, capacitance=220 @ u_uF)

###################################################


# --- Generate ngspice netlist ---

netlist = f"""
{circuit}

.control
set wr_singlescale
set wr_vecnames
tran 10n {PWM_RUN_S}
wrdata simulation.dat v({node_gate_pmos}) v({node_gate_nmos}) v({node_mos_drains}) v({node_aud_pos}) v({node_aud_neg}) v({node_vcc})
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
gate_pmos = data[:, 1]
gate_nmos = data[:, 2]
mos_drains = data[:, 3]
aud_pos = data[:, 4]
aud_neg = data[:, 5]
vcc = data[:, 6]
speaker = aud_pos - aud_neg


# --- Plot ---

plt.figure(figsize=(12, 6))

plt.plot(time, gate_pmos, label="Gate PMOS")
plt.plot(time, gate_nmos, label="Gate NMOS")
plt.plot(time, mos_drains, label="MOS drains")
plt.plot(time, vcc, label="VCC")
plt.plot(time, speaker, label="Speaker voltage (aud_pos - aud_neg)")

plt.xlabel("Time (µs)")
plt.ylabel("Voltage (V)")
plt.title("PMOS PWM Simulation")
plt.legend()
plt.grid(True)

plt.show()
