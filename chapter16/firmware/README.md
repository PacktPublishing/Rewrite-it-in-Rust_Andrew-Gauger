# firmware: V2, the Rust firmware

`cairn-kernel` is Chapter 16's kernel. It owns the clocks, the
peripherals, the vector table, and the Embassy executor, and runs V1's
C modules unchanged, each behind its own MPU fence. Chapters 17 to 21
add the rest of the workspace.

    cargo build --release        # also runs V1's `make lib`
    cargo run --release          # flash, then stream the defmt log

## What it does

- **V1's modules, linked in.** `build.rs` runs `make -C ../../v1 lib`,
  which archives every module except `main.c` and the board. newlib-nano
  and nosys supply the C library, as they do for V1. The bindings in
  `src/v1.rs` are written by hand; Chapter 17 generates them.
- **V1's board layer, in Rust.** `src/board.rs` provides `board.h` and
  `flash.h`: `millis`, `delay_ms`, I2C, the two UARTs, EXTI8, the ADC,
  and the staging flash, through embassy-stm32. `flash_program` refuses
  any address outside staging. `flash_apply_image` logs and restarts,
  because there is no bootloader until Chapter 21.
- **One MPU region per module.** `memory.x` puts each module's `.bss`
  at a fixed address in the first 2 KB of SRAM1. `src/fence.rs` names
  the same six regions: ringlog, nmea, sensor, power, radio, and ota. A
  region is read-only unless the code running needs it.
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
- **Three tasks and three interrupts.** `sensor` (fence: sensor, nmea,
  ringlog), `radio` (radio, ota, ringlog: `radio_poll` calls
  `ota_handle` and `ringlog_pop` itself), and `power`. V1's USART2,
  UART4, and EXTI9_5 handlers each run behind their own module's region
  only, at priority 2, below MemManage.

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
