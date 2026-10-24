import matplotlib.pyplot as plt

from PySpice.Spice.NgSpice.Shared import NgSpiceShared
# this must be at the very top
NgSpiceShared.LIBRARY_PATH = "/opt/homebrew/lib/libngspice.dylib"

from pathlib import Path
from PySpice.Spice.Netlist import Circuit
from PySpice.Unit import u_V, u_Ohm, u_us, u_ns
import matplotlib.pyplot as plt
import numpy as np
import subprocess

# --- Define circuit ---

circuit = Circuit("PMOS PWM Simulation")

circuit.model("PMOS", "PMOS")

circuit.V("cc", "vcc", circuit.gnd, 3.3 @ u_V)

circuit.PulseVoltageSource(
    "pwm",
    "gate",
    circuit.gnd,
    initial_value=3.3 @ u_V,
    pulsed_value=0 @ u_V,
    pulse_width=5 @ u_us,
    period=10 @ u_us,
    rise_time=10 @ u_ns,
    fall_time=10 @ u_ns,
)

circuit.M(
    "1",
    "out",
    "gate",
    "vcc",
    "vcc",
    model="PMOS",
)

circuit.R("load", "out", circuit.gnd, 100 @ u_Ohm)


# --- Generate ngspice netlist ---

netlist = f"""
{circuit}

.control
set wr_singlescale
set wr_vecnames
tran 10n 100u
wrdata simulation.dat v(gate) v(out) v(vcc)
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


# --- Plot ---

plt.figure(figsize=(12, 6))

plt.plot(time, gate, label="Gate")
plt.plot(time, output, label="Output")
plt.plot(time, vcc, label="VCC")

plt.xlabel("Time (µs)")
plt.ylabel("Voltage (V)")
plt.title("PMOS PWM Simulation")
plt.legend()
plt.grid(True)

plt.show()
