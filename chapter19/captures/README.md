# Captures

Frames recorded off the bench by `cairn-gateway capture`. One line per
valid frame: the host's Unix time in seconds, a space, the 32 frame
bytes in hex. Each line is flushed as it arrives, so a capture cut
short keeps every frame it saw. Files are `.txt` because the repo
ignores `*.log`.

| File | What it is |
|---|---|
| `test-kernel-10s.txt` | 2026-12-17. A 70 s test of the capture command: `cairn-kernel` (the Chapter 17 build with the I2C1 lease), frames every 10 s, 7 frames. SHT40 read -45.00 C (V1's 5 ms wait, since raised to 10 ms), no GPS. Not the 24-hour capture. |
| `v1-unwired-pa4.txt` | 2026-12-17. One frame from the first Spark run, stopped after it to wire PA4: V1 deployed (`REPORT_MS=600000`), PA4 floating and not yet switched to the ADC, so 160 mV and the low-battery flag. Kept as the before. |
| `v1-24h-600s.txt` | 2026-12-17 18:12 to 2026-12-18 18:00 (host time), on the Spark. V1 at `v1-c` (`3a2e7a9`: the SHT40's 10 ms wait, PA4's analog switch), deployed build, one frame every 10 minutes. Bench: SHT40 and IIS2DLPC on I2C1, a 10k/10k divider from 3V3 on A2 (PA4), JP1 fitted, no GPS replay. 144 frames, seq 0 to 143 with none missing, no USB drop (`v1-24h-600s.out`). 20.05 to 24.04 C, 53.79 to 60.84 %RH, battery 3,240 to 3,260 mV, flags 0x04 (GPS stale) but for seq 0, where the move to the Spark set the shock flag (2,510 mg). The device's clock, on HSI16, ran 87 s ahead of the host's over the 85,800 s between the first and last frames. |
| `ch19-24h.txt` | 2026-12-28 16:13 to 2026-12-29 16:23 (host time), on the Spark through a powered USB hub. The kernel at `ch19-port` (Chapter 19: V1's sensor path in Rust, `radio.c`, `power.c` and `ota.c` still C), deployed build (`REPORT_MS=600000`, the default 6-hour `CHECKIN_MS`), the chip erased first. Bench: SHT40 and IIS2DLPC on I2C1, the 10k/10k divider on A2, JP1 fitted, and `nmea-route-24h.txt` replayed into UART4 through the CP2102 (`cairn-gateway nmea`, from 16 s after boot). 144 frames in four batches of 36 (22:13:15, 04:12:59, 10:12:41, 16:12:23), seq 0 to 143 with none missing, every one on the route with a fix, flags 0x00 throughout, no USB drop (`ch19-24h.out`). 19.18 to 21.73 C, 55.77 to 61.43 %RH, battery 3,240 mV in 132 frames (3,200 to 3,440). Each batch came 16 to 18 s sooner than 6 hours after the last: HSI16 runs fast, as in V1's capture. The defmt log is `chapter19/outputs/ch19-24h.txt`. |
| `nmea-route-24h.txt` | 2026-12-25. **Generated, not recorded**: `cairn-gateway nmea-gen captures/nmea-route-24h.txt`. 24 h from 2026-12-17 18:12:00 UTC (the start of `v1-24h-600s.txt`), one `$GPGGA` and one `$GPRMC` a second, 172,800 sentences, 11 MB. A container parked 2 h at the Maasvlakte terminal, driven 35.9 km along the A15 to Barendrecht in 1 h, then parked. A wander of about 1.5 m. sha256 `9d87e33f…92d0bf`; the generator is deterministic, so it regenerates byte for byte. |
| `nmea-route-24h-chaos.txt` | 2026-12-25. **Generated**: the same with `--chaos`. Each hour: lost fix 05:00 to 16:59 (empty fields, quality 0, status V); a noisy line 25:00 to 36:59 (each RMC's latitude 51 changed to 11, its checksum left stale); at 45:00 a brown-out RMC that lost its first four commas (a 27-byte first field; its checksum still passes); then nothing until 57:00. Each window is 12 minutes, so a 10-minute report always lands in it. 138,288 sentences, 8.2 MB. sha256 `65f89c21…e6ff9c`. |

## The 24-hour capture, on the DGX Spark

A Mac laptop sleeps, and a capture on it stops with it. The Spark stays
up. The Nucleo needs no probe once flashed: it runs from flash on USB
power, and its ST-LINK serial port carries the frames. Run each
command from the folder that holds `v1/`, `gateway/`, and `captures/`
(`part 3` here, `chapter17` in the companion repository).

1. On the Mac, build and flash V1 as deployed, one frame every 10
   minutes (MISSION's `v1-c`), with Arm GNU Toolchain 14.2.Rel1 on
   `PATH` (`~/.local/arm-gnu-toolchain/bin`):

   ```sh
   make -C v1 REPORT_MS=600000
   probe-rs download --chip STM32L476RGTx \
       v1/build/l476rg-report600000/cairn-v1.elf
   probe-rs reset --chip STM32L476RGTx
   ```

2. Fit JP1 on the Nucleo, then move its USB cable to the Spark. Without
   JP1 the Spark's USB-C ports dropped the ST-LINK at enumeration
   (`can't set config #1, error -71`, over and over), when it switches
   on the target's power. It shows up as `/dev/ttyACM0` (check
   `dmesg | tail`). Your user needs the `dialout`
   group for it (`groups`; `sudo usermod -aG dialout $USER`, then log in
   again).

3. Keep ModemManager off the port. On Ubuntu-based systems it probes new
   `ttyACM` devices with AT commands, and this port is V1's radio input:

   ```sh
   echo 'ATTRS{idVendor}=="0483", ATTRS{idProduct}=="374b", ENV{ID_MM_DEVICE_IGNORE}="1"' \
     | sudo tee /etc/udev/rules.d/99-cairn-nucleo.rules
   sudo udevadm control --reload && sudo udevadm trigger
   ```

4. Build the gateway on the Spark (it has no C dependencies; `serialport`
   is built without `libudev`):

   ```sh
   (cd gateway && cargo build --release)
   ```

5. Run it detached for 24 hours (86400 s), so it outlives the SSH
   session. Open the port by the board's serial number, so a USB reset
   that renumbers it to `ttyACM1` is still followed:

   ```sh
   P=/dev/serial/by-id/usb-STMicroelectronics_STM32_STLink_066BFF515076495067243653-if02
   setsid nohup gateway/target/release/cairn-gateway capture $P \
       captures/v1-24h-600s.txt 86400 > captures/v1-24h-600s.out 2>&1 \
       < /dev/null &
   ```

   `tail -f captures/v1-24h-600s.out` shows each frame as it lands. If
   USB drops, the gateway logs it and reopens the port every 5 s.

6. After 24 hours: 144 frames expected (`wc -l`). Copy the `.txt` back
   and add its row above, with what the bench had wired.

What the frames will carry depends on the bench. With no GPS replay, the
fix fields are empty (`fix_age=255`, no position). V1 before
2026-12-17 waited 5 ms for the SHT40 and read -45.00 C in every frame,
and on the L476 never switched PA4 to the ADC, so it read about 160 mV
and flagged a low battery. Both are fixed at `v1-c`.
