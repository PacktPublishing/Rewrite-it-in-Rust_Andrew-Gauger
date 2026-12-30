# Chapter 19: Porting the Firmware, Module by Module

The same kernel as Chapter 18, with V1's sensor path ported to Rust
one module at a time: `sample`, `nmea`, `sht40`, `iis2dlpc`, `frame`,
`ringlog`, and `app`. Each port keeps V1's name and signature, so the
C that still calls it never learns it changed. A ported module leaves
V1's archive, and its MPU region leaves the fence. Three of V1's
modules are still C at the end: `radio`, `power`, and `ota`.

| Folder | What it is |
|---|---|
| `v1/` | V1, the deployed C firmware. Its C has not changed since Chapter 16. Its README says how to build and flash it, and lists its defects |
| `firmware/` | `cairn-kernel`, which now runs `app.c`'s port (`src/app.rs`) and bridges `frame_pack` and `ringlog_pop` back to `radio.c` (`src/ported.rs`); the ports, `cairn-sample`, `cairn-nmea`, `cairn-sht40`, `cairn-accel` (ST's `iis2dlpc-rs` in place of V1's driver), and `cairn-log` (the readings in flash); `cairn-v1-sys`, whose `PORTED` list deletes each ported module from a copy of V1's archive; `cairn-wire`; `cairn-settings`. Keep `firmware/` and `v1/` side by side |
| `firmware/v1-host-test/` | V1's own `test/host_test.c`, unchanged, run against V1's C and against the ports |
| `gateway/` | `cairn-gateway`: reads and records frames, pushes updates, and generates and replays GPS logs (`nmea-gen`, `nmea`) |
| `captures/` | Frames recorded off the bench, among them the port's 24-hour run (`ch19-24h.txt`), and two generated 24-hour GPS logs, one clean and one with V1's three GPS failures every hour. Its README says how each was made |
| `outputs/` | Every capture the chapter quotes. Its README says how each was made |
| `figures/` | The call graph at the end of the port (Figure 19.1): which way each call crosses, and the three regions left around the C. `python3 figures/make.py` redraws it from `firmware/` and `v1/`. It needs `rsvg-convert` or `resvg` |

## The bench

As in Chapter 17, plus a CP2102 USB-to-UART adapter as the GPS
stand-in. Its TXD goes to A1 (PA1, UART4_RX) and its GND to the
ground rail. Never connect its 5V or 3V3 pin to the Nucleo. The
logic analyzer from Chapter 18 is not needed. `part 3/BENCH.md` at
the repository's root has the wiring and a figure.

## Tools

As in Chapter 17.

## Run it

The kernel, polled as V1's default build, then V1's wake build. A
reading every 10 s; the log sends a batch every 6 hours unless
`CHECKIN_MS` says otherwise:

```sh
cd firmware
CHECKIN_MS=60000 cargo run --release
ACCEL_WAKE=1 CHECKIN_MS=60000 cargo run --release
```

An hour of GPS trouble into UART4, with the frames recorded. Build
with `CHECKIN_MS=10000` so each reading goes out as it is read. Your
ports' names will differ:

```sh
cd gateway
cargo run --release -- nmea /dev/cu.usbserial-0001 \
    ../captures/nmea-route-24h-chaos.txt --from 7200
cargo run --release -- capture /dev/cu.usbmodemXXXX frames.txt 3600
python3 ../outputs/decode-frames.py frames.txt
```

V1's host test, against V1 and against the ports, and V1's GPS
driver over the chaos log both ways:

```sh
sh firmware/v1-host-test/run.sh
```

The host tests, and the `no_panic` proof on the GPS parser, which
needs release and LTO:

```sh
cd v1 && make test
cd ../gateway && cargo test
cd ../firmware
host="$(rustc -vV | sed -n 's/host: //p')"
for c in cairn-sample cairn-nmea cairn-sht40 cairn-accel \
         cairn-log cairn-wire; do
    cargo test -p "$c" --target "$host"
done
cargo test -p cairn-nmea --target "$host" --release \
    --features no-panic --test no_panic
```
