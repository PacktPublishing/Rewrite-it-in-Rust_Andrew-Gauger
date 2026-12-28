# cairn-gateway

The host side of the Part III bench, in Rust. Chapter 16 brought
`frames` and `ota`; Chapter 17 added `capture`; Chapter 19 adds
`nmea-gen` and `nmea`. Signed pushes come in Chapter 21.

    cargo run --release -- frames /dev/cu.usbmodemXXXX [SECONDS]
    cargo run --release -- capture PORT FILE [SECONDS]
    cargo run --release -- ota PORT IMAGE.bin [--chaos d1] [--no-end]
    cargo run --release -- end PORT
    cargo run --release -- nmea-gen FILE [HOURS] [--chaos]
    cargo run --release -- nmea PORT LOG [--from SECONDS]

- `frames` reads the radio's output and prints every frame whose
  CRC-16 checks out.
- `capture` appends every valid frame to `FILE`, one line each: the
  host's Unix time, a space, the 32 bytes in hex. Each line is flushed
  as it lands. With no `SECONDS` it runs until killed, and if the port
  goes away it logs the gap and reopens it every 5 s. `../captures/`
  holds the runs and how to make a 24-hour one on a Linux box.
- `ota` sends an image as `B`, a run of `D` messages, and `E`. Each
  message is wrapped as `+IPD,<length>:<bytes>`, and the gateway
  waits for V1's `OK`. The chunks are 56 bytes, so each message fits
  `radio.c`'s 64-byte buffer. `--no-end` leaves out `E`.
- `--chaos d1` makes the first message 73 bytes. Bytes 64 to 72 land on
  `ota_state` (D1). `received` is kept right, and `write_addr` points
  0x4000 bytes into staging, so the whole image lands at the wrong
  offset and the start of staging stays erased.
- `end` sends `E`. V1 does not answer it, because it copies the image
  and resets.

- `nmea-gen` writes a generated GPS log (24 hours by default): one
  `$GPGGA` and one `$GPRMC` a second along a fixed route, its first
  line a `#` comment saying it is generated. `--chaos` writes each
  hour's lost fix, noisy line, and brown-out into the log itself, so
  a before and an after replay the same file. See `src/nmea.rs` and
  `../captures/README.md`.
- `nmea` replays a log out of the CP2102 into UART4 at 9600 baud,
  each burst at its own second, CR LF after each sentence, `#` lines
  skipped. A gap in the log is a gap on the wire. `--from` starts that
  many seconds in.

V1's flash writes 8 bytes at a time on the L476, so a chunk must be a
multiple of 8 bytes except the last.

`cargo test` checks the CRC against its published check value, the
message framing, where the D1 message puts its bytes, that a
capture keeps a frame still arriving for the next read, and the NMEA
checksum against gpsd's published example, the route, every chaos
sentence, and burst grouping across a gap and across midnight.
