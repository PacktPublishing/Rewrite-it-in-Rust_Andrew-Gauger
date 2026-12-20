# Chapter 16: A Kernel That Catches Its Own Bugs

V1, the C firmware Cairn deployed, and the first piece of V2: a Rust
kernel that runs V1's modules unchanged, each behind its own MPU fence.
The same malformed update that bricks V1 faults under the kernel, which
logs it, fences off the module that did it, and keeps running.

| Folder | What it is |
|---|---|
| `bench-probe/` | First light: reads both sensors over I2C1 and proves the wiring, the target, and `defmt`. `cargo run --release` flashes it and prints the log |
| `v1/` | V1, the deployed C firmware, with its ten defects. Its README says how to build and flash it |
| `firmware/` | `cairn-kernel`, the Embassy kernel. Its build runs V1's `make lib` from `../v1`, so keep the two folders side by side. `cairn-settings` is the customer's settings, with bounds, a version, and a fallback; `tl-dump.py` reads a Stop 2 timeline off the board |
| `gateway/` | `cairn-gateway`, the host side: reads frames, pushes updates, and sends D1's malformed message with `--chaos d1` |
| `power-model/` | Charges a firmware timeline at datasheet currents. Its figures are modeled, not measured |
| `outputs/` | Every capture the chapter quotes. Its README says how each was made |
| `figures/` | The chapter's diagrams and charts, SVG and PNG. `python3 figures/make.py` redraws them from `v1/`, `firmware/`, `outputs/`, and `power-model/currents.csv`; it needs `arm-none-eabi-nm` and `rsvg-convert` or `resvg` |

## The bench

V1 here has the two fixes made while writing Chapter 17, the same
V1 as `../chapter17/v1/`: the SHT40 gets 10 ms to measure (the
datasheet's maximum is 8.3 ms), and on the L476 the board connects
PA4 to the ADC. The kernel's image is the same size with them, and
D1's faulting PC is the same. The captures in `outputs/` marked
*re-run 2026-12-19* were taken again with this code; the few marked
*pre-fix* still show the old -45 °C frames, and nothing the chapter
prints depends on them.

A NUCLEO-L476RG with the IIS2DLPC and the SHT40 on I2C1, wired as
[`../part 3/BENCH.md`](../part%203/BENCH.md) shows for the F446RE: the
two NUCLEO-64 boards share a pinout, and the firmware uses the same pins.
`bench-probe/` is the first check, and reads both sensors.

## Tools

The Arm GNU Toolchain (14.2.rel1 here) for V1, `probe-rs` (0.32.0
here), and the Rust target:

```sh
rustup target add thumbv7em-none-eabihf
```

V1's Makefile looks for the compiler in `~/.local/arm-gnu-toolchain/bin`;
the kernel's build looks for newlib under `~/.local/arm-gnu-toolchain`
too, or under `$ARM_GNU_TOOLCHAIN`.

## Run it

V1, then D1 against it (this bricks the board; `probe-rs download`
recovers it):

```sh
cd v1 && make flash
cd ../gateway
cargo run --release -- frames /dev/cu.usbmodemXXXX
cargo run --release -- ota /dev/cu.usbmodemXXXX \
    ../v1/build/l476rg/cairn-v1.bin --chaos d1
```

Make the `.bin` with `arm-none-eabi-objcopy -O binary
build/l476rg/cairn-v1.elf build/l476rg/cairn-v1.bin`. The kernel, and
D1 against it:

```sh
cd firmware && cargo run --release
# in another terminal
cd gateway
cargo run --release -- ota /dev/cu.usbmodemXXXX \
    ../v1/build/l476rg/cairn-v1.bin --chaos d1 --no-end
```

The kernel idling in Stop 2, and its timeline for `power-model` (the
probe cannot read RAM while the chip is in Stop, so the timeline waits
in RAM until the run is over; `firmware/README.md` has the steps):

```sh
cd firmware
REPORT_MS=600000 ACCEL_WAKE=1 \
    cargo build --release --features stop2,timeline
```

The host tests:

```sh
cd v1 && make test
cd ../gateway && cargo test
cd ../power-model && cargo test
cd ../firmware && cargo test -p cairn-settings \
    --target "$(rustc -vV | sed -n 's/host: //p')"
```
