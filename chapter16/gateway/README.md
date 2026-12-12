# cairn-gateway

The host side of the Part III bench, in Rust. This is the minimal
version Chapter 16 needs. The full gateway (NMEA replay, the 24-hour
capture, signed pushes) grows from it in later chapters.

    cargo run --release -- frames /dev/cu.usbmodemXXXX [SECONDS]
    cargo run --release -- ota PORT IMAGE.bin [--chaos d1] [--no-end]
    cargo run --release -- end PORT

- `frames` reads the radio's output and prints every frame whose
  CRC-16 checks out.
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
message framing, and where the D1 message puts its bytes.
