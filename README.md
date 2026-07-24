# TODO
- Code
    - Rust, [embassy](https://embassy.dev/book/#_getting_started)
- APM32F103xB - [pdf](https://global.geehy.com/uploads/tool/APM32F103xB%C2%A0E%20version%20Datasheet%20V1.4.pdf)
  - ARM Cortex-M3, compat. with STM32F103x



# hardware
- Controller - [blackpill][blackpill]

- Display
- Battery
- RTC
- Speaker
- Rotational encoder
- Battery switch

[blackpill]: https://elty.pl/pl/p/Black-Pill-APM32F103CB-128KB-plytka-rozwojowa-APM32-ARM-Cortex-M3/3036



- [blackpill footprints from erichelgeson](https://github.com/erichelgeson/Kicad-STM32/tree/master)


## Bootstrapping notes

- ST-link controller might draw enough current during the programming so a
cheap USB adapter will reset. You need USB adapter, or extender, that has
external power supply.

- You can supply external voltage to `EN_BAT` jumper (pin close to C3).

- To program, connect external 3.3V to the board, after the regulator (to the
jumper). If you connect higher voltage and the regulator, ST-Link will struggle
and will fail to program.

- When running the programming, you might need to press reset on board.

## Lessons to consider next time

- Add extra lab pins for measurements. Especially, add extra VCC and GND pins after the regulator.
