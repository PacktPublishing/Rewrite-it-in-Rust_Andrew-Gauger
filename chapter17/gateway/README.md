# cairn-gateway

The host side of the Part III bench, in Rust. Chapter 16 brought
`frames` and `ota`; Chapter 17 added `capture`. NMEA replay and signed
pushes come in later chapters.

    cargo run --release -- frames /dev/cu.usbmodemXXXX [SECONDS]
    cargo run --release -- capture PORT FILE [SECONDS]
    cargo run --release -- ota PORT IMAGE.bin [--chaos d1] [--no-end]
    cargo run --release -- end PORT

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

V1's flash writes 8 bytes at a time on the L476, so a chunk must be a
multiple of 8 bytes except the last.

`cargo test` checks the CRC against its published check value, the
message framing, where the D1 message puts its bytes, and that a
capture keeps a frame still arriving for the next read.
