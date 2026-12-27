## Bootstrapping notes

- ST-link controller might draw enough current during the programming so a
cheap USB adapter will reset. You need USB adapter, or extender, that has
external power supply.

- You can supply external voltage to `EN_BAT` jumper (pin close to C3).

- To program, connect external 3.3V to the board, after the regulator (EN_BAT,
pin closer to C3). If you connect higher voltage and the regulator, ST-Link
will struggle and will fail to program.

- When running the programming, you might need to press reset on board.

## Lessons and learnings

### Design

- Add extra lab pins for measurements. Especially, add extra VCC and GND pins
after the regulator.

- Double check MOS body diode, to ensure the MOS is placed correctly.

- Add test pads, with good access for all the measurement probes.

- Add extra power pads to easily connect external power source.

- Mind easy access to programmer wires.

- Look what programmer to use exactly and what wires will be needed.

- PCB should take into account mounting in the case. Leave space for supports
or screws, or cables.

### Hardware-specific

- DMA and PWM didn't work well. I tried to use DMA to update PWM duty, but the
output was miserable. The long stretches of no change, then bursts of changes.
No idea why was that. Using clock interruptions and CPU to change PWM cycle
worked far better.

### Rust

- `jiff` is too big for the very limited memory budget.

## AI use

- Generate exemplary Rust snippets, connect the libs.
