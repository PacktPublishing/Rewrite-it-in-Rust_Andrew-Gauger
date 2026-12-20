# Chapter 17: The C ABI at the Hardware Level

The same kernel as Chapter 16, with the boundary between Rust and V1's
C made explicit. bindgen generates the Rust side of V1's symbols from
V1's own source, and every build checks them. The kernel implements
V1's `board.h`, links V1's modules from an archive, lends the I2C bus
to C one call at a time, and `cairn-wire` reads and writes V1's radio
frame byte for byte.

| Folder | What it is |
|---|---|
| `v1/` | V1, the deployed C firmware. Its README says how to build and flash it, and lists its defects |
| `firmware/` | `cairn-kernel`; `cairn-v1-sys`, which builds V1's `make lib` from `../v1`, links it, and checks `src/bindings.rs` against V1's C on every build; `cairn-wire`, the 32-byte frame; `cairn-settings`, from Chapter 16. Keep `firmware/` and `v1/` side by side |
| `gateway/` | `cairn-gateway`: reads frames, records them to disk with `capture`, and pushes updates |
| `captures/` | Frames recorded off the bench, including V1's 24-hour run. Its README says how each was made |
| `outputs/` | Every capture the chapter quotes. Its README says how each was made |

## The bench

As in Chapter 16: a NUCLEO-L476RG with the IIS2DLPC and the SHT40 on
I2C1. This chapter adds a battery stand-in on A2 (PA4): two 10 kΩ
resistors in series from the 3V3 rail to GND, their midpoint wired to
A2. V1 reads it as 3,260 mV on the bench.

Two fixes to V1's code came out of this chapter's bench work, and
`v1/` has both: the SHT40 gets 10 ms to measure (it had 5 ms, under
the part's 6.9 ms typical, so every read failed and reported -45 °C),
and the L476 board connects PA4 to the ADC through its analog switch
(without it, V1 read about 160 mV). Chapter 16's captures predate
both.

## Tools

As in Chapter 16, plus libclang for bindgen. On macOS the Command Line
Tools provide it (`xcode-select --install`); on Linux, install
`libclang-dev`. bindgen is a build dependency of `cairn-v1-sys`; there
is no `bindgen` command to install.

## Run it

The kernel on the bench:

```sh
cd firmware && cargo run --release
```

When V1's C changes, the build stops at `cairn-v1-sys` and names the
first line of `src/bindings.rs` that no longer matches. To accept the
change, rebuild with the bindings rewritten, then read the diff:

```sh
cd firmware
CAIRN_V1_BINDGEN=bless cargo build --release
git diff cairn-v1-sys/src/bindings.rs
```

Frames to disk, for as long as you like (`captures/README.md` has a
24-hour run on a Linux box that does not sleep):

```sh
cd gateway
cargo run --release -- capture /dev/cu.usbmodemXXXX ../captures/run.txt
```

The host tests. `cairn-wire`'s round-trips every frame in
`captures/*.txt`:

```sh
cd v1 && make test
cd ../gateway && cargo test
cd ../firmware
host="$(rustc -vV | sed -n 's/host: //p')"
cargo test -p cairn-wire --target "$host"
cargo test -p cairn-settings --target "$host"
```
