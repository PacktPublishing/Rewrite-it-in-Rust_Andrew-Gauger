# power-model

Charges a firmware timeline at datasheet currents. **Modeled, not
measured.** The bench has no modem, no GNSS receiver, and no current
meter, so the firmware logs which state it is in and when, and this
tool charges each interval at the current the part's datasheet gives.

    cargo run --release -- currents.csv timeline.txt 600

The last argument is the cycle length in seconds. `--from MS` starts
the cycle at that time in the timeline, in whatever state the firmware
was in, so a cycle can sit between two reports. `--extra NAME=UA`
adds a constant you supply, such as a reading from a USB meter.

## The timeline

Any line with `t=<ms>` and `state=<name>` or `event=<name>` counts.
The milliseconds may carry a fraction (`t=1000.125`), for a wake
shorter than a millisecond. Other text on the line, such as a defmt
prefix, is ignored. Lines are sorted by time, so one capture must
come from one boot. A state lasts until the next `state=` line. An
event adds its charge once.

    t=0 state=stop2_rtc
    t=300000 state=run80
    t=300010 state=stop2_rtc
    t=300012 event=report

## The currents

`currents.csv` has one row per state, always-on draw, or event. Each
row names its source and says `sourced`, `calculated`, or
`unconfirmed`. A run that uses an unconfirmed row prints a warning.
Fix the row before a number goes in the book.

- `state` rows are the MCU, in uA. Their average is what `JP6` reads.
- `always` rows are the rest of the production board, in uA.
- `event` rows are charges, in uA*s.

## Tests

`cargo test`. The first checks the datasheet itself: 600 s in Stop 2
alone prints 1.67 uA.
