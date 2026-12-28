# firmware: V2, the Rust firmware

`cairn-kernel` is Chapter 16's kernel. It owns the clocks, the
peripherals, the vector table, and the Embassy executor. Since
Chapter 19 V1's sensor path is Rust: `sample`, `nmea`, `sht40`,
`iis2dlpc`, `frame`, `ringlog`, and `app`. Three of V1's C modules
remain, `radio`, `power`, and `ota`, unchanged, each behind its own
MPU fence. Chapters 17 to 21 add the rest of the workspace.

    cargo build --release        # also runs V1's `make lib`
    cargo run --release          # flash, then stream the defmt log
    ACCEL_WAKE=1 cargo run --release          # V1's wake build
    CHECKIN_MS=60000 cargo run --release      # a batch a minute

Build-time settings, read with `option_env!`: `REPORT_MS`, a reading
every 10 s by default (Cairn's units use 600000); `CHECKIN_MS`, a
batch from the flash log every 6 hours by default; `ACCEL_MS`, the
polled build's accelerometer read, 20 ms by default; `ACCEL_WAKE`,
the build that wakes on the accelerometer's interrupt instead.
    cargo run --release --features timeline   # plus power-model lines
    cargo run --release --features stop2      # idle in Stop 2

## What it does

- **V1's modules, linked in (`cairn-v1-sys`).** Its `build.rs` runs
  `make -C ../../v1 lib`, which archives every module except `main.c`
  and the board, and links the archive as itself (`static:-bundle`), so
  `memory.x` can place its members by name. newlib-nano and nosys
  supply the C library, as they do for V1.
- **Bindings that cannot drift.** bindgen reads what the kernel uses
  from V1's own `.c` files (`ota_state_t` and `rx_buf` are in no
  header), with the flags `make clang-check` uses, read from V1's
  Makefile through `print-cflags.mk`. `src/bindings.rs` is committed,
  and every build regenerates it and compares: if V1 changed, the build
  fails and names the first line that differs. Rebuild with
  `CAIRN_V1_BINDGEN=bless`, read the diff, and commit it with the C
  change. The `USES` table lists what the kernel uses from each file.
- **Ported modules leave the archive.** `PORTED` in
  `cairn-v1-sys/build.rs` names the modules now in Rust. The build
  copies V1's archive into OUT_DIR and deletes their members with
  `ar d`, so the link takes each name from the Rust crate. V1's own
  archive, and V1's source, do not change.
- **V1's board layer, in Rust.** `src/board.rs` provides `board.h` and
  `flash.h`: `millis`, `delay_ms`, I2C, the two UARTs, EXTI8, the ADC,
  and the staging flash, through embassy-stm32. `flash_program` refuses
  any address outside staging. `flash_apply_image` logs and restarts,
  because there is no bootloader until Chapter 21.
- **One MPU region per C module.** `memory.x` puts each module's
  `.bss` at a fixed address in SRAM1. `src/fence.rs` names the same
  three regions: power, radio, and ota. Chapter 18 had six; each
  ported module's region left with it. A region is read-only unless
  the code running needs it.
- **`call_c`, the only way into C.** It opens the regions the call needs,
  saves the stack pointer, and calls. A write to a closed region raises
  MemManage. The handler logs the address and the stacked PC, marks the
  domain failed, masks its interrupt, and resumes the call at `c_abort`,
  which returns `Err(Failed)` to the kernel.
- **A restart behind a circuit breaker (`src/breaker.rs`).** A failed
  radio comes back after 2 s, then 4, 8, 16, and 32 s if it keeps
  failing. The restart zeroes the radio's region, as at boot, and
  unmasks its interrupt. After five failures in a row the breaker opens,
  and the kernel tries once an hour, since each restart spends battery.
  Ten minutes up without a fault resets the count. Only the radio
  restarts so far.
- **Three tasks and three interrupts.** `sensor` runs `app.c`'s port
  (`src/app.rs`) and no C; it owns I2C1. `radio` (fence: radio and ota:
  `radio_poll` calls `ota_handle` itself, and `ringlog_pop` and
  `frame_pack`, which are Rust) and `power` (fence: power) call V1's
  C. `sensor` wakes on UART4 and EXTI9_5, or every 5 ms (every second
  with `ACCEL_WAKE=1`); `radio` on USART2 and after each sensor poll;
  `power` every 500 ms. UART4 and EXTI9_5 are the kernel's own
  handlers now. V1's USART2 handler runs behind the radio's region
  only, at priority 2, below MemManage.
- **The sensor path in Rust.** `cairn-sample` (the shock peak on
  atomics, D2; the temperature clamp, D7), `cairn-nmea` (checksums
  required, D8; fields bounded, D9; no `atof`, so no heap;
  `#[no_panic]` on the parser, checked on the host), `cairn-sht40` (the
  bus result and both CRCs checked, D10), `cairn-accel` (ST's
  `iis2dlpc-rs` driver in place of `iis2dlpc.c`), and `cairn-log`.
  `src/ported.rs` bridges `frame_pack` and `ringlog_pop` back to
  `radio.c`. A failed SHT40 read sets flag `0x08` in the frame.
- **The log in flash (`cairn-log`).** V1 kept 16 readings in RAM. The
  port keeps them in bank 2 from `0x0808_0000`: 224 pages of
  24-byte records, and a cursor in two more pages, written on each
  send. Readings survive a reset. They go out in a batch at each
  check-in, or at once on an alert (a shock, or no temperature),
  at most one alert batch an hour. A reading counts as sent once
  popped: V1's frames have no acknowledgement.
- **The kernel's own idle loop (`src/idle.rs`).** `main` builds
  Embassy's raw executor and polls it, then sleeps with WFE, as
  Embassy's thread executor does. With `--features timeline` it times
  each wake and logs each second for `../power-model`:
  `t=4000.000 state=run16`, then `t=4078.663 state=sleep16`, the
  second's wakes as one block. V1's modules are then built with
  `make lib TIMELINE=1`, and the kernel's `tl_event` logs their
  `event=report`.
- **Stop 2 (`--features stop2`).** The idle loop calls embassy-stm32's
  `low_power::sleep`, which enters the deepest Stop mode no running
  peripheral forbids, pauses TIM2, and lets the RTC on the LSE crystal
  count the time asleep. The executor's pender sets SWPMI1 pending,
  because WFI does not wake on SEV. The chip wakes from Stop on HSI16.
  USART2 cannot receive in Stop 2, so each send holds the chip in Sleep
  for a 5.5 s radio window. With `timeline` too, the states are
  `stop2_rtc`, `stop1_rtc`, and `sleep16`. The probe cannot read SRAM
  while the chip is in Stop (the reads come back zero), and probe-rs
  loses RTT, so a timeline build also keeps each second in `TL_RAM`.
  When the table is full (310 s, or `TL_SECONDS` at build time), the
  kernel stays out of Stop and `tl-dump.py` reads it:

      REPORT_MS=600000 ACCEL_WAKE=1 \
          cargo build --release --features stop2,timeline
      probe-rs download --chip STM32L476RGTx <elf>
      probe-rs reset --chip STM32L476RGTx
      # nothing on the probe for 310 s
      python3 tl-dump.py <elf> > timeline.txt

- **The customer's settings (`cairn-settings`).** A `no_std` crate:
  `accept` takes a 10-byte settings message and returns the set to run
  on, the new one if it parses, is newer, and is inside the bounds the
  hardware allows (a shock floor of 63 to 3,937 mg, a limit above it
  and inside ±4 g, 1 to 24 reports a day), and the last good set
  otherwise. Not wired to the radio yet, and unsigned: *Chapter 21*
  adds the signature. `cargo test -p cairn-settings --target
  x86_64-apple-darwin` (or your host's triple) runs its tests.

- **V1's radio frame (`cairn-wire`).** A `no_std` crate: `Frame`
  encodes and decodes the 32-byte frame field by field, big-endian,
  with its CRC-16. `packed::Packed` mirrors V1's `wire_frame_t` as
  `#[repr(C, packed)]`, with its size and offsets checked when it
  compiles; the tests check `Frame` against it. Since *Chapter 19*
  `frame_pack` encodes each frame with it; `frame.c` is gone.
  `cargo test -p cairn-wire --target <host triple>` round-trips every
  frame in `part 3/captures/*.txt`.

`v1-host-test` is outside the workspace: `run.sh` runs V1's own
`test/host_test.c`, unchanged, against V1's C and against the Rust
ports, and V1's NMEA host driver over the chaos log. A check prints
"FAIL" on a D-numbered line where the port fixed V1's bug.

`mistakes/shared-buffer` is outside the workspace on purpose: two of
its three programs do not compile. It is Chapter 16's `rustc` error,
a buffer shared between two tasks with no lock, and the fix.

## The fence does not cover

- **The kernel's own RAM.** Only V1's modules are fenced. A wild write
  from C into the kernel's `.data`, `.bss`, or the stack lands.
- **A module's own data.** An overrun inside one region is not caught.
- **Calls between modules.** V1's C calls across modules directly, so a
  task's fence opens every region its entry point reaches.

## Verified 2026-12-11 (NUCLEO-L476RG)

V1's frames every 10 s with valid CRCs, and D1 refused at the first
byte past `rx_buf`, with `ota_state` intact and the other tasks
running, and the restart's backoff and breaker against D1 sent six
times. The captures are Chapter 16's `outputs/d1-fault-dump.txt`,
`outputs/d1-escalated.txt`, and `outputs/d1-restart-breaker.txt`.

## Verified 2026-12-28 (NUCLEO-L476RG, `ch19-port`)

The ported sensor path on the board, with a CP2102 replaying a
generated NMEA log into UART4: an hour of the chaos log with every
position on the route, a reset that loses and repeats no reading,
page erases of 22,059 to 22,060 µs that drop no GPS line, taps on
both accelerometer builds, and the SHT40's SDA pulled. The captures
are Chapter 19's `outputs/`.
