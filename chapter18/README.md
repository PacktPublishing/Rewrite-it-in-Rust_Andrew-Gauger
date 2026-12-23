# Chapter 18: Ownership Without an OS to Enforce It

The same kernel as Chapter 17, with the rules Rust enforces when there
is no operating system underneath. `rx_buf` is a `heapless::Vec` that
refuses the 65th byte. A counter shared with an interrupt loses
nothing when it is atomic. A panic or a HardFault writes a record,
resets, and reports itself over the radio on the next boot. And
`no_panic` proves, on the host, that the frame decoder cannot panic.

| Folder | What it is |
|---|---|
| `v1/` | V1, the deployed C firmware. Its README says how to build and flash it, and lists its defects |
| `firmware/` | `cairn-kernel`, now with its own panic and HardFault handler (`src/panic.rs`) and the `drill` and `drill-fault` features that set them off; `cairn-v1-sys`; `cairn-wire`, with the `0xCB` panic report (`src/report.rs`) and the `no-panic` feature; `cairn-settings`. Keep `firmware/` and `v1/` side by side |
| `firmware/mistakes/lost-peak/` | V1's shared shock counter three ways, `volatile`, `critical` and `atomic`, each counting a 20 kHz pulse train for 10 s and reporting what it lost |
| `firmware/mistakes/shared-buffer/` | Chapter 16's shared buffer; `locked` now holds it in a `heapless::Vec<u8, 64>` and sends it the 73-byte message |
| `gateway/` | `cairn-gateway`: reads frames and panic reports, records them with `capture`, and pushes updates |
| `bench-probe/` | First light from Chapter 16, plus `pin-finder`, which tells the logic analyzer's leads which pin they are on |
| `captures/` | Frames recorded off the bench; `cairn-wire`'s tests round-trip them |
| `figures/` | The logic analyzer's wiring, the latency trace of the three `lost-peak` builds, and the panic record's path from handler to report frame. `python3 figures/make.py` redraws both: the trace from `outputs/edges-*.txt`, the record from `firmware/` and `outputs/panic-report-frame.txt`. It needs `rsvg-convert` or `resvg` |
| `outputs/` | Every capture the chapter quotes. Its README says how each was made |

## The bench

As in Chapter 17, plus an 8-channel, 24 MHz USB logic analyzer (an
FX2 board, driven by sigrok's `fx2lafw`) for interrupt latency.
`figures/fig-bench-5-analyzer.png` shows the wiring. The leads go on
the morpho header CN10, whose odd column carries the Arduino pins in
order:

| Lead | CN10 pin | STM32 pin | Arduino | What it shows |
|---|---|---|---|---|
| GND | 9 | GND | | Ground. Clip it first |
| CH1 | 23 | PA8 | D7 | EXTI8: the edge |
| CH2 | 29 | PB5 | D4 | Set first thing in the handler |
| CH3 | 27 | PB4 | D5 | TIM3_CH1, the pulse train |

For `lost-peak`, unplug the accelerometer's INT1 from D7 and jumper
D5 to D7 through a 1 kΩ resistor. Put INT1 back and take the jumper
out for the kernel. With no continuity beep to find the pins, run
`pin-finder`: D2 to D13 each pulse their own number of times.

## Tools

As in Chapter 17. For the analyzer, sigrok-cli with the `fx2lafw`
firmware (`apt install sigrok-cli sigrok-firmware-fx2lafw`), or
PulseView.

## Run it

The kernel, and its two drills. Each fires 25 s after boot, resets
the board, and the next boot sends a panic report:

```sh
cd firmware
cargo run --release
cargo run --release --features drill        # rx_buf[64]
cargo run --release --features drill-fault  # udf, a HardFault
```

A debugger left attached catches the HardFault instead of letting the
handler run. To see the reset and the report, flash, then let go of
the core and read the radio:

```sh
probe-rs write --chip STM32L476RGTx b32 0xE000EDFC 0
probe-rs write --chip STM32L476RGTx b32 0xE000EDF0 0xA05F0000
cd ../gateway
cargo run --release -- frames /dev/cu.usbmodemXXXX 65
```

The shared counter, with the analyzer recording:

```sh
cd firmware/mistakes/lost-peak
cargo run --release --bin volatile   # then critical, atomic
sigrok-cli -d fx2lafw --config samplerate=24m --samples 12000000 \
    -C D0,D1,D2 -O csv -o lp-volatile.csv
python3 ../../../outputs/latency.py volatile
```

The 73-byte message into the `heapless` buffer:

```sh
cd firmware/mistakes/shared-buffer
cargo run --release --bin locked
```

The pin finder. D7 is driven only with `drive-d7`; unplug INT1 from
D7 first, or the two outputs fight:

```sh
cd bench-probe
cargo run --release --bin pin-finder --features drive-d7
```

The host tests, and the `no_panic` proof, which needs release and LTO:

```sh
cd v1 && make test
cd ../gateway && cargo test
cd ../firmware
host="$(rustc -vV | sed -n 's/host: //p')"
cargo test -p cairn-wire --target "$host"
cargo test -p cairn-wire --target "$host" --release \
    --features no-panic --test no_panic
```
