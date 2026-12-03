# The bench and the board

The book runs on the bench (`BENCH.md`): a NUCLEO-F446RE, breakout
boards, and two USB serial ports standing in for the radio and the GPS.
The production board (`pcb/`) is what Cairn would manufacture. They share
the firmware's architecture, its pins, and its sensors. This file lists
every place they differ, and what each difference costs the firmware.

Nothing in Chapters 16 to 21 needs the board. Every code excerpt runs on
the bench.

## Hardware

| | Bench (the book) | Board (rev A) | Firmware consequence |
|---|---|---|---|
| MCU | STM32F446RE on the Nucleo, 180 MHz, 128 KB SRAM | STM32L476RGT6, 80 MHz, 128 KB SRAM (96 KB + 32 KB), same LQFP64 | A different Embassy chip feature (`stm32l476rg`). The pins the firmware uses are the same: I2C1 PB8/PB9, USART2 PA2/PA3, UART4 PA0/PA1 (AF8), EXTI PA8/PA9 (DS10198, DS10693) |
| Main clock | 8 MHz from the ST-LINK's MCO into HSE bypass | No HSE: MSI, the L4's internal oscillator, trimmed by the LSE | Clock setup differs. Both have a 32.768 kHz LSE crystal |
| LSE crystal | X2 on Nucleo MB1136 C-03 and later: ABS25, 6 pF, 4.3 pF load capacitors (UM1724) | NDK NX3215SA, 6 pF, 4.3 pF load capacitors | Same LSE drive setting |
| Accelerometer | IIS2DLPC on the STEVAL-MKI191V1, SA0 low: **address 0x18** | IIS2DLPC (U4), SA0 tied to 3.0 V: **address 0x19** | One constant. On the board, the SA0 and CS internal pull-ups see no voltage, so they draw nothing |
| Humidity/temperature | SHT40 breakout, 0x44 | SHT40-AD1B (U5), 0x44 | None |
| I²C pull-ups | Two 4.7 kΩ resistors on the breadboard | R1, R2, 4.7 kΩ | None |
| Radio | The ST-LINK's virtual COM port on USART2; frames go raw to `cairn-gateway` | Quectel BG95-M3 LTE-M modem on USART2 at 1.8 V, through a TXB0104 level shifter; default 115200 baud (BG95 Hardware Design V1.3) | The board needs an AT-command layer around `radio.c` (power key, network attach, socket send). The bench has none, and the book does not build one |
| GPS | CP2102 replaying a recorded NMEA log into UART4 at 9600 baud | u-blox MAX-M10S on UART4, NMEA at 9600 baud by default (UBX-20035208) | None for `nmea.c`. On the board, a real sky decides when fixes arrive; the bench replays them on schedule, and `--nmea-chaos` adds the losses |
| GPS power | Always on | Switched by a TPS22917 (`GNSS_EN`, PB0): off between fixes, backup supply included | The board's firmware powers the receiver up before a fix and waits for it (cold start every time, since `V_BCKP` is switched too) |
| Modem power | n/a | `PWRKEY` and `RESET_N` through 2N7002s from PB1 and PB2; `STATUS` and `PSM` back through the TXB0104 | Power-on sequencing the bench never sees |
| SIM | n/a | Nano-SIM, GCT SIM8060 (hinged) | Needs an LTE-M/NB-IoT data plan |
| Power | USB, 5 V into the Nucleo's regulator | Li-SOCl2 cell (3.6 V) on J4, 1 F supercapacitor for transmit bursts, TPS7A0230 LDO to 3.0 V | `power.c`'s battery reading is real: PA4 reads the cell through a 1 MΩ/1 MΩ divider. On the bench it reads whatever PA4 floats to |
| Current measurement | `JP6` on the Nucleo, an ammeter across it | No jumper; measure at J4 | Same firmware |
| Debug | ST-LINK/V2-1 on the Nucleo, SWD and the virtual COM port | Tag-Connect TC2030 pads (SWD, SWO, NRST) and any SWD probe; no serial console (USART2 is the modem's) | `defmt` over RTT on both. There is no console on the board |
| Bootloader and OTA | F446 flash, 512 KB, uneven sectors (16/64/128 KB) | L476 flash, 1 MB, uniform 2 KB pages, two banks | The Chapter 21 A/B layout changes: the L4's pages and dual banks make it simpler, not harder |

## What the book prints (proposed; open in `MISSION.md`)

- **Pin numbers, addresses, and register writes come from the bench.**
  Where the board differs (address 0x19, the L476 chip feature), the
  text says so once, in Chapter 16, and does not carry both through.
- **Power numbers come from the bench, measured at `JP6`,** with the
  board's figures from datasheets beside them. The F446 is not a
  low-power part; that is the reason the board uses an L4.
- **The board's render (`pcb/render/iso.png`) is the figure** if the book
  shows the board.

## Part numbers

The board's bill of materials, with manufacturer and LCSC part numbers for
every line, is `pcb/fab/cairn-sensor-bom.csv`; `pcb/fab/jlcpcb-bom.csv`
and `jlcpcb-cpl.csv` are the same in JLCPCB's upload format. The bench's
parts list is in `BENCH.md`.
