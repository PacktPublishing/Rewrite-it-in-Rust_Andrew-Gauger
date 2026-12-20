#!/usr/bin/env python3
"""Read a timeline build's TL_RAM over SWD and print power-model lines.

    python3 tl-dump.py <elf> [--probe VID:PID:SERIAL]

The probe cannot read SRAM while the chip is in Stop (the reads come
back zero), so a Stop 2 run goes like this: `probe-rs download` and
`probe-rs reset`, nothing on the probe until the table is full (310 s
by default; the kernel then stays out of Stop), then this script. It
finds TL_RAM in the elf (arm-none-eabi-nm), reads it with `probe-rs
read`, checks the magic, and prints each second and each event in the
format of the kernel's defmt lines (src/idle.rs):

    t=4000.000 state=run16
    t=4000.851 state=stop2_rtc
    t=10011.802 event=report
"""

import subprocess
import sys

CHIP = "STM32L476RGTx"
MAGIC = 0x544C524D
NAMES = ["sleep16", "stop1_rtc", "stop2_rtc"]
EVENT_NAMES = {1: "report", 2: "accel_wake"}


def symbol(elf, name):
    out = subprocess.run(["arm-none-eabi-nm", elf], check=True,
                         capture_output=True, text=True).stdout
    for line in out.splitlines():
        parts = line.split()
        if len(parts) == 3 and parts[2] == name:
            return int(parts[0], 16)
    sys.exit(f"tl-dump: no {name} in {elf}: not a timeline build")


def read_words(addr, n, probe):
    cmd = ["probe-rs", "read", "--chip", CHIP]
    if probe:
        cmd += ["--probe", probe]
    cmd += ["b32", hex(addr), str(n)]
    out = subprocess.run(cmd, check=True, capture_output=True,
                         text=True).stdout
    words = []
    for line in out.splitlines():
        if ":" in line:
            words += [int(w, 16) for w in line.split(":", 1)[1].split()]
    if len(words) != n:
        sys.exit(f"tl-dump: read {len(words)} words, wanted {n}")
    return words


def stamp(us):
    return f"t={us // 1000}.{us % 1000:03}"


def main():
    args = sys.argv[1:]
    probe = None
    if "--probe" in args:
        i = args.index("--probe")
        probe = args[i + 1]
        del args[i:i + 2]
    if len(args) != 1:
        sys.exit(__doc__)
    base = symbol(args[0], "TL_RAM")
    head = 5
    magic, windows, events, nwin, nev = read_words(base, head, probe)
    if magic != MAGIC:
        sys.exit(f"tl-dump: magic {magic:#x}, wanted {MAGIC:#x}: "
                 "is the chip still in Stop? Wait for the table to fill")
    if nwin < windows:
        print(f"tl-dump: {nwin} of {windows} seconds: the run is not "
              "over", file=sys.stderr)
    words = read_words(base, head + windows * 5 + events * 2, probe)
    lines = []
    for k in range(nwin):
        ms, awake, *slept = words[head + 5 * k: head + 5 * k + 5]
        t = ms * 1000
        lines.append((t, f"{stamp(t)} state=run16"))
        t += awake
        for us, name in zip(slept, NAMES):
            if us:
                lines.append((t, f"{stamp(t)} state={name}"))
                t += us
    ev = head + windows * 5
    for k in range(nev):
        t, code = words[ev + 2 * k: ev + 2 * k + 2]
        name = EVENT_NAMES.get(code, "?")
        lines.append((t, f"{stamp(t)} event={name}"))
    for _, line in sorted(lines, key=lambda x: x[0]):
        print(line)
    print(f"tl-dump: {nwin} seconds, {nev} events", file=sys.stderr)


if __name__ == "__main__":
    main()
