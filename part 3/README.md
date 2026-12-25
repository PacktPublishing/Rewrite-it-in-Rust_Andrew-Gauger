# Part III: The Devices

The hardware behind Chapters 16 to 21: one Cairn Systems field sensor, its
deployed C firmware, and the Rust firmware that replaces it. The firmware
arrives with those chapters. This folder holds what they run on.

| File or folder | What it holds |
|---|---|
| [`BENCH.md`](BENCH.md) | The bench the book runs on: a NUCLEO-L476RG, an IIS2DLPC accelerometer (STEVAL-MKI191V1), an SHT40, and a USB serial adapter standing in for the GPS. Parts list, pinout, wiring steps, and the first check |
| [`figures/`](figures/) | The bench figures (pinout, wiring, GPS stand-in, I²C bus, logic analyzer) and `make.py`, which draws them (`python3 figures/make.py`, needs `rsvg-convert`) |
| [`pcb/`](pcb/) | The production board, rev A: a KiCad 10 schematic and routed 4-layer layout on an STM32L476, with an LTE-M modem, a GNSS receiver, and a 3.6 V lithium cell. Bill of materials, Gerbers, and renders. See [`pcb/README.md`](pcb/README.md) |
| [`BENCH-VS-BOARD.md`](BENCH-VS-BOARD.md) | Every place the bench and the board differ, and what each difference costs the firmware |

Nothing in Chapters 16 to 21 needs the board. Every code excerpt runs on
the bench. The board is what Cairn would manufacture, and it has not been
built: its README lists what to check before ordering one.

The vendor datasheets are not redistributed here. `BENCH.md` names each
one with its revision, and each part's manufacturer publishes it. The
board's KiCad files look for them in a `datasheets/` folder at the
repository root; put your own copies there to open them from KiCad.
