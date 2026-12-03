# Cairn sensor board, rev A

What the Part III bench becomes when Cairn manufactures it: the same
firmware architecture on one 76 × 56 mm, 4-layer board, powered by a
Li-SOCl2 cell for years instead of a USB cable.

**Status (2026-12-03): routed and DRC-clean.** The schematic passes ERC
with 0 violations; two reviewed pin-type warnings are recorded as
exclusions in the project file. The routed board has 0 DRC violations, 0
unconnected items, and 0 schematic-parity issues, and `fab/` holds
Gerbers, drill files, a BOM with manufacturer and LCSC part numbers on
every line, a placement file (KiCad's and JLCPCB's formats), and an
assembly drawing. Every part has a datasheet in `../../datasheets/` (the repository root).
`../BENCH-VS-BOARD.md` lists where the book's bench and this board differ.
Nothing here is production-validated: RF matching, antenna selection,
certification, part sourcing, and a design review by an RF/hardware
engineer all come before anyone orders boards.

![The routed rev A board](render/iso.png)

| Routed board | |
|---|---|
| Size, layers | 76 × 56 mm, 4 layers: signals on F.Cu and B.Cu, In1.Cu and In2.Cu solid ground planes |
| Track | 1,219 mm, 88 vias |
| Antennas | LTE 7.1 mm and GNSS 4.9 mm, top layer, no vias, 0.35 mm |
| Battery net (VCELL) | 0.8 mm |
| Signals | 0.15 mm, 0.15 mm clearance; necked to 0.09 mm only where leaving U1's 0.5 mm-pitch pins (JLCPCB's multilayer minimum is 0.09 mm) |
| Silkscreen | Outlines and the board name only. Reference designators are on the assembly drawing (`fab/cairn-sensor-assembly.pdf`): on a board this dense they would land on pads |

## Bench to board

| Bench | Board | Why |
|---|---|---|
| NUCLEO-F446RE (STM32F446RE) | **STM32L476RGT6**, LQFP64 | Low-power part for a multi-year battery. Same package and the same pin functions the bench uses: I2C1 on PB8/PB9, USART2 on PA2/PA3, UART4 on PA0/PA1 (AF8), EXTI on PA8/PA9 (DS10198 Rev 11). The firmware changes its chip feature, not its pins |
| STEVAL-MKI191V1 adapter | **IIS2DLPC** (U4), LGA-12 | Same sensor. SA0 is tied **high** (address **0x19**, not the bench's 0x18) so its internal pull-up draws nothing |
| SHT40 breakout | **SHT40-AD1B** (U5), DFN-4 | Same sensor, address 0x44, near the board edge, away from the modem and regulator |
| ST-LINK serial port (the radio stand-in) | **Quectel BG95-M3** (U2), LTE-M/NB-IoT | The real radio, still on USART2. Its I/O is 1.8 V, so the UART goes through a **TXB0104** (U7) |
| CP2102 replaying NMEA (the GPS stand-in) | **u-blox MAX-M10S** (U3) | A real receiver, still on UART4, still NMEA. The BG95 has its own GNSS, but it time-shares with LTE and doesn't give V1's `nmea.c` a UART |
| USB power | **Li-SOCl2 cell** on J4 + **1 F supercapacitor** (C1, KYOCERA AVX SCMR18D105MRBB0) | The cell supplies the steady µA draw; the supercapacitor supplies the modem's transmit bursts |
| (none) | **TPS7A0230** LDO (U6) | 3.0 V for the MCU, sensors, and GNSS, at 25 nA quiescent (TI) |
| (none) | **TPS22917** load switch (U8) | Cuts the GNSS module's power between fixes |
| ST-LINK on the Nucleo | **Tag-Connect TC2030-NL** (J5) | SWD and SWO with no header: a production board carries pads, not a connector |

## Design decisions worth a paragraph in the book

- **The GNSS backup supply is switched, too.** MAX-M10S `V_BCKP` draws
  32 µA in backup mode (UBX-20035208, Table 13): about 1.4 Ah over five
  years, half the cell. Keeping it powered buys hot starts; switching it
  off buys battery. Rev A switches it.
- **No pull-up current anywhere at rest.** SA0 and CS of the IIS2DLPC go
  to 3V0 (internal pull-ups see no voltage across them); the TPS22917's ON
  pin uses its own 750 kΩ smart pull-down instead of an external resistor
  (TPS22917 datasheet).
- **The battery-voltage divider** (R4/R5, 1 MΩ each) draws 1.8 µA all the
  time. Acceptable for rev A; a switched divider is the rev B fix.
- **The 32.768 kHz crystal is a 6 pF part** (NDK NX3215SA) with 4.3 pF
  load capacitors: the pairing ST's Nucleo-64 manual recommends (UM1724,
  ABS25-32.768KHZ-6-T with 4.3 pF). A 12.5 pF crystal would need the
  L4's highest LSE drive setting, which costs current.
- **The supercapacitor** is two 8 mm cells in series, rated 5.4 V, 150 mΩ
  at 1 kHz (KYOCERA AVX SCM datasheet). Its leakage is up to 10 µA after
  72 hours, the largest steady draw on the board (the divider's is
  1.8 µA): about 0.44 Ah over five years. A hybrid-layer capacitor, or a smaller part
  sized to the modem's real burst, is the rev B question.
- **Modem power and reset** are driven through 2N7002 FETs (Q1, Q2), the
  open-drain arrangement Quectel's reference designs use for `PWRKEY` and
  `RESET_N`.

## Known gaps in rev A

- **SAW filter for GNSS.** u-blox recommends an external SAW filter in
  front of the MAX-M10S `RF_IN` when a cellular transmitter is nearby
  (MAX-M10S integration manual, migration notes). Not on rev A.
- **MAX-M10S `VIO_SEL` (pin 15)** is tied to GND, per u-blox's migration
  notes and the KiCad symbol. The R02 datasheet in `../../datasheets/` calls
  pin 15 "Reserved". Check against the current u-blox revision.
- **RF traces** are short and set to 0.35 mm (net class RF); the 50 Ω
  width depends on the fab's stackup and has not been calculated.
- **3V0 is routed at signal width** (0.15 to 0.2 mm). Enough for the tens
  of mA the rail carries; a power net class for it is the tidier rev B.
- **The I²C bus runs 57 mm (SCL) and 42 mm (SDA)** with four and three
  vias, from U1's top edge round to the sensors on the right. Fine at 100 to 400 kHz; a rev B could move
  the sensors nearer PB8/PB9.
- **Placement rotations are KiCad's.** `fab/jlcpcb-cpl.csv` carries them
  unchanged; check every part in JLCPCB's placement preview, where its
  library orientation can differ (usually ICs and the crystal).
- **Sourcing to confirm at order time.** LCSC numbers were checked
  against manufacturer part numbers on 2026-12-02, not against stock.
  The BG95's LCSC listing is the BG95M3LA-64-SGNS variant; confirm it is
  the variant you want certified. The supercapacitor (C1) has no LCSC
  listing: buy it from DigiKey or Mouser and hand-solder it, or send it
  to the assembler as a consigned part. J5 is a footprint, not a part.
- **The supercapacitor's lead diameter** isn't in the SCM datasheet's
  drawing; C1's 1.0 mm holes assume leads up to 0.8 mm. Check a sample.
- **No ESD protection** on the SIM lines or the antenna connectors.
- **BG95 USB test points** for module firmware updates are not broken out.
- **The 3D models for U2, U3, U5, J1, and C1 are ours** (`models.py`):
  boxes and cylinders sized from each datasheet, because KiCad ships no
  model for them. They show size and height, not detail. We wrote them
  rather than use EasyEDA's library models, whose licence limits use
  outside EasyEDA, so the render can be printed.
- **The schematic is generated:** parts in a grid joined by net labels.
  KiCad checks it and a fab can build from it, but it is not a drawing to
  print in the book.

## ERC exceptions (reviewed)

KiCad's ERC compares the pin types in its library symbols, so it flags
these two connections, though both are what the datasheets prescribe.
`ERC_ACCEPTED` in `design.py` lists them with their reasons; `gen_sch.py`
writes them into `cairn-sensor.kicad_pro` as ERC exclusions, keyed to the
pins' UUIDs, so ERC reports 0 and any new warning stands out. `build.sh`
counts errors and warnings only, because `--severity-all` counts
exclusions too.

| Where | KiCad says | Why it's right |
|---|---|---|
| U4 pin 3 (SDO/SA0) to 3V0 | bidirectional pin on a power net | SA0 is an address strap in I2C mode (CS high), deliberately tied high. Its internal pull-up (about 26 kΩ at 3.0 V, DS12249 Table 3) can't be disconnected, so tying it low to match the bench's 0x18 would draw about 115 µA, roughly 1 Ah a year |
| U8 pin 5 (QOD) to VOUT | open-collector pin on a power output | TI's datasheet lists QOD tied to VOUT as one of three supported connections (quick output discharge through the internal resistor) |

## Files

| File | What |
|---|---|
| `design.py` | **The source.** Every part, footprint, net, and board position |
| `gen_sch.py` | Writes `cairn-sensor.kicad_sch`, `cairn.kicad_sym` (IIS2DLPC and TPS7A0230, not in KiCad's library), the project file, and the library tables |
| `gen_pcb.py` | Writes the unrouted `cairn-sensor.kicad_pcb`, taking every pad's net from the schematic's own netlist. Adds the locked SHT40 escape stubs and U1's ground fan-out vias |
| `export_dsn.py` | The router's copy of the board (`cairn-sensor.dsn`) |
| `import_ses.py` | Brings the routes back in three stages (import, clean, stitch), each in its own process |
| `sexp.py` | A small S-expression reader/writer for KiCad files |
| `models.py` | Writes `3dmodels/*.wrl`, the 3D models KiCad doesn't ship (dimensions cited in the file) |
| `cairn.pretty/` | Footprints KiCad doesn't have: the SCM supercapacitor |
| `jlc.py` | `fab/jlcpcb-bom.csv` and `fab/jlcpcb-cpl.csv`, JLCPCB's upload format |
| `build.sh` | Regenerate models, schematic, and unrouted board, then ERC (`erc.rpt`) and DRC (`drc.rpt`) |
| `route.sh` | `build.sh`, then export, route, import, clean, stitch, and DRC with schematic parity. About 30 seconds |
| `fab.sh` | `fab/` (Gerbers and drill zipped for upload, BOM with sourcing, placement, JLCPCB's BOM and placement, assembly drawing), the schematic PDF, and `render/` |
| `render.sh` | Top-side 2D plot to `layout.png` |
| `cairn-sensor.ses` | The router's output for the current placement |

Needs KiCad 10 in `~/Applications/KiCad` (copied from the Homebrew cask's
DMG; the cask's own installer stops at a sudo prompt for its demo files)
and Freerouting's `freerouting-cli` 2.6.0 in `~/Applications/freerouting-cli/`
(the self-contained Apple Silicon build, checksum-verified). After editing
`design.py`, run `./route.sh` then `./fab.sh`. Don't edit the generated
KiCad files by hand; the next build overwrites them.

## How the routing works, and what it took

Freerouting does the routing; four things around it make the result
DRC-clean, and each is a lesson a hand-layout engineer would recognise:

1. **The inner layers are plane layers.** Left as signal layers, the router
   threads traces through the ground planes and cuts them into islands.
2. **The SHT40 keep-out.** Sensirion wants no copper under the sensor, and
   KiCad's footprint draws a keep-out that wraps each pad on three sides.
   Freerouting adds its trace clearance to keep-outs, which leaves no way
   into the pads. So `gen_pcb.py` adds a short locked stub out of each pad,
   and the router's copy replaces the keep-out with five small blocks it
   can respect. KiCad's DRC still checks the real keep-out afterwards (it
   caught the router going under the sensor before the blocks existed).
3. **U1's ground pins fan out under the package**, to vias straight to the
   plane. Left to the top-layer pour, the router's own tracks pinched one
   ground pin's only path down to a sliver.
4. **Clean-up after import.** The router occasionally leaves a scrap of
   track lying inside a pad and an isolated piece of top-layer pour;
   `import_ses.py` removes the scraps and stitches each orphaned pour
   fragment to the planes with a via placed clear of every other net on
   all four layers. (KiCad's Python bindings go stale once anything is
   removed from a board, which is why the stages run as separate
   processes.)

## Sources

Every pinout above was checked against the vendor document in
`../../datasheets/`: DS10198 (STM32L476), DS12249 (IIS2DLPC, pin
description and Figure 2), SHT4x V7.3, MAX-M10S UBX-20035208 (pin
assignment, Table 9; supply ranges; backup current) and UBX-20053088,
TPS7A02 (Table 5-1, DBV pinout), TPS22917 (QOD and ON pins), TXB0104,
NX3215SA, the KYOCERA AVX SCM series, GCT SIM8060, Hirose U.FL, JST PH,
and Tag-Connect TC2030-IDC-NL. The BG95-M3 symbol and footprint are
KiCad's own (RF_GSM library), checked against Quectel's BG95 Series
Hardware Design V1.3 (`../../datasheets/`). The 2N7002 on the BOM is CJ's
(LCSC C8545); its datasheet in `../../datasheets/` is onsemi's for the same
part number, since LCSC's copy can't be fetched by script. Passives
carry their rating in the BOM's Rating column; they have no datasheets
in the folder.
