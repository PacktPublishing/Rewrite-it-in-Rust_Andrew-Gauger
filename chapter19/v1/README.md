# V1: the deployed C firmware

The firmware Cairn shipped on its field sensors, before any Rust. It is
a superloop in C on the bare metal: no RTOS, no HAL, registers written
by hand. It builds for two boards.

| Board | `BOARD=` | What it is |
|---|---|---|
| NUCLEO-L476RG | `l476rg` (the default) | The bench the book runs on |
| NUCLEO-F446RE | `f446re` | The board V1 shipped on. It builds; nothing in the book runs on it |

## Build and run

It needs the Arm GNU Toolchain (14.2.rel1 was used) and `probe-rs`.
The Makefile looks for the compiler in `~/.local/arm-gnu-toolchain/bin`;
set `TOOLCHAIN` to the prefix of another install (`TOOLCHAIN=arm-none-eabi-`
for one on your `PATH`). A compiler without newlib cannot build it.

    make                 # build/l476rg/cairn-v1.elf
    make flash           # probe-rs run on the attached board
    make layout          # where rx_buf and ota_state ended up
    make test            # the plain-logic defects, on this computer
    make clang-check     # every module under clang -Wall -Wextra
    make lib             # the modules alone, for Chapter 16's kernel
    make BOARD=f446re    # the board it shipped on
    make TIMELINE=1      # adds the bench's timeline (below)
    make REPORT_MS=600000   # every 10 minutes, as Cairn's units read

Once it runs, a 32-byte frame comes out of the ST-LINK's virtual COM
port (USART2, 115200 baud) every 10 s. `cairn-gateway frames` reads
them. Cairn's units take a reading and send it every 10 minutes; the
bench's default is 10 s so a frame arrives while you watch. The flags
combine, and each set gets its own build folder
(`build/l476rg-timeline-report600000/`).

## The timeline

`make TIMELINE=1` builds into `build/l476rg-timeline/` with
`src/timeline.c` added. It is bench instrumentation for Chapter 16's
power model, not part of V1: without the flag, its calls compile to
nothing and the image is V1 as Cairn wrote it. The build writes lines
to RTT, which `probe-rs run` prints, so USART2 still carries only the
frames:

    t=3 state=run16
    t=1000 loops=83012
    t=10008 event=report

`state=run16` is logged once and never changes, because the loop never
sleeps (D5). `loops=` is the passes of the loop in the last second.
`event=report` marks each frame sent. `power-model` reads the same file.

## Layout

- `src/`: the modules. `app.c` is the superloop's body, `main.c` the
  loop itself. The rest are one job each: the sensors (`iis2dlpc.c`,
  `sht40.c`, `sample.c`), the GPS (`nmea.c`), the frame (`frame.c`),
  the queue between them (`ringlog.c`), the radio (`radio.c`), the
  battery and heartbeat (`power.c`), and the update (`ota.c`).
- `boards/<board>/`: clocks, pins, I2C, the UARTs, flash, the startup
  code, and the linker script.
- `vendor/include/`: Arm's CMSIS core headers (CMSIS 6.4.0, the GCC
  and clang ones). Each board's `include/`
  holds ST's device headers. Both are Apache 2.0; the licenses are in
  `vendor/`.
- `test/host_test.c`: `make test`.

## The defects

V1 ships with ten defects on purpose. The book finds them, one chapter
at a time.

| | Defect | Where |
|---|---|---|
| D1 | The radio's receive interrupt checks its index against 128, but `rx_buf` holds 64, so a long update message overruns into `ota_state`, the next variable. The linker script puts it there and asserts it | `radio.c` |
| D2 | `shock_count` and `peak_mg` are shared between the shock interrupt and the main loop with a non-atomic read-modify-write | `sample.c` |
| D3 | The frame is packed with `-fpack-struct` in one translation unit only | `frame.c` |
| D4 | `HardFault_Handler` is `while (1) {}` | `main.c` |
| D5 | The superloop never sleeps | `main.c` |
| D6 | One application slot: a bad image has nothing to fall back to | `ota.c` |
| D7 | The clamp's `uint16_t` cast wraps below -50.00 °C: -51.00 reads +125.00 | `sample.c` |
| D8 | No NMEA checksum, and `atof` on an empty field is 0: a lost fix reports 0° N, 0° E | `nmea.c` |
| D9 | `strcpy` of each NMEA field into a 16-byte buffer | `nmea.c` |
| D10 | A failed SHT40 read is never noticed: `i2c_read`'s result is ignored and neither CRC-8 is checked. A NACK leaves the buffer zeroed, and the zeroed reading is -45 °C | `sht40.c` |
