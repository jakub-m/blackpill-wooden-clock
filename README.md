## Bootstrapping notes

- ST-link controller might draw enough current during the programming so a
cheap USB adapter will reset. You need USB adapter, or extender, that has
external power supply.

- You can supply external voltage to `EN_BAT` jumper (pin close to C3).

- To program, connect external 3.3V to the board, after the regulator (EN_BAT,
pin closer to C3). If you connect higher voltage and the regulator, ST-Link
will struggle and will fail to program.

- When running the programming, you might need to press reset on board.

## Lessons to consider next time

- Add extra lab pins for measurements. Especially, add extra VCC and GND pins after the regulator.

## AI use

- Generate exemplary Rust snippets, connect the libs.

