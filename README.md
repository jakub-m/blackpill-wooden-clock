# Home-made clock

It was meant to be wooden, but it is not.

Feats:

- OLED display
- LiPo with a charger
- Self-made simplistic sound card, with sigma-delta decoder. The output power is laughably low but an alert woke me up!
- Humidity, temperature, pressure readings
- RTC (does not keep time when the main battery is off, don't know why)
- Knob to navigate menu
- PCB, with SMD (hand soldered)
- 3d printed case

See [bootstrapping notes](docs/bootstrapping.md).

## AI usage

High! As for coding, I would have spent too much on figuring low level details of
the embassy and the hardware interaction. AI (Claude Haiku and Sonnet) were
absolutely invaluable.

AI was also very useful to iterate on sigma-delta decoder details.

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

## Gallery

### clock open, top

![img](docs/pics/clock1.jpeg)
![img](docs/pics/clock2.jpeg)
![img](docs/pics/clock-top-open.jpeg)
