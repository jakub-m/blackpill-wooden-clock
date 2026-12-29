## Bootstrapping notes

- ST-link controller might draw enough current during the programming so a
  cheap USB adapter will reset. You need USB adapter, or extender, that has
  external power supply.

- You can supply external voltage to `EN_BAT` jumper (pin close to C3).

- To program, connect external 3.3V to the board, after the regulator (EN_BAT,
  pin closer to C3). If you connect higher voltage and the regulator, ST-Link
  will struggle and will fail to program.

- When running the programming, you might need to press reset on board.

## ST-Link pins

| SWD          |             |     |     |              |             |       |           |            |
| ------------ | ----------- | --- | --- | ------------ | ----------- | ----- | --------- | ---------- |
| ↑ flat       | 16          | 14  | 12  | 10 GND       | 8 GND       | 6 GND | **4 GND** | **2 Vapp** |
| ↓ protrusion | **15 NRST** | 13  | 11  | **9 SW CLK** | **7 SW IO** | 5     | 3         | 1 Vapp     |

protrusion ("tooth") down of the plug (odd-side)
Table 4 in pdf

- boot pins [pdf](https://community.st.com/t5/stm32-mcus-embedded-software/boot0-boot1-pins-boot-mode-doubt/td-p/472463)
- [manual pdf](https://www.st.com/resource/en/user_manual/um1075-stlinkv2-incircuit-debuggerprogrammer-for-stm8-and-stm32-stmicroelectronics.pdf)

On board (as on pics)

↑ rest of the board on this side

| orange | red     | brown    | black |
| ------ | ------- | -------- | ----- |
| 2 Vapp | 7 SW IO | 9 SW CLK | 4 GND |

↓ USB on this side

## Pics

![img](pics/bootstrap-1.jpeg)
![img](pics/bootstrap-2.jpeg)
