"""Bench figures for Part III.

bench-1  The adapter's pinout: STEVAL-MKI191V1 seen from the chip side,
         from the DB3640 Rev 2 schematic.
bench-2  The wiring: adapter to NUCLEO-L476RG, with the two I2C pull-ups.
bench-3  The GPS stand-in: a CP2102 replaying NMEA into UART4.
bench-4  The I2C bus: the IIS2DLPC and the SHT40 sharing I2C1 and one pair
         of pull-ups.
bench-5  The logic analyzer (Chapter 18): leads on the ST morpho CN10 pins,
         and the pulse jumper from D5 (TIM3_CH1) to D7.

usage: python3 make.py [out dir]      (needs rsvg-convert; default: here)
"""
import os, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else HERE
INK, INK2, NC = "#222", "#52514e", "#b5b3ae"
RED, BLACK, BLUE, YELLOW, GREEN, GREY = (
    "#c0392b", "#222", "#2b6fb3", "#d99a00", "#2e8b57", "#8a8780")
HEAD = ('<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
        'viewBox="0 0 {w} {h}" font-family="Helvetica, Arial, sans-serif">\n'
        '<rect width="{w}" height="{h}" fill="white"/>\n')

# Adapter pins, from the DB3640 Rev 2 schematic (JP1 = 1..12, JP2 = 13..24).
SIGNAL = {1: "VDD", 2: "VDDIO", 13: "GND", 14: "INT1", 15: "INT2",
          19: "CS", 20: "SCL", 21: "SDA", 22: "SA0"}
# Where each one goes, and the wire colour.
COLOUR = {1: RED, 2: RED, 13: BLACK, 14: GREEN, 15: GREY,
          19: RED, 20: YELLOW, 21: BLUE, 22: BLACK}


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def T(x, y, s, size=13, anchor="middle", weight=None, fill=INK, mono=False):
    a = f' font-weight="{weight}"' if weight else ""
    a += ' font-family="Menlo, monospace"' if mono else ""
    return (f'<text x="{x}" y="{y}" font-size="{size}" '
            f'text-anchor="{anchor}" fill="{fill}"{a}>{esc(s)}</text>\n')


def rect(x, y, w, h, fill="#fff", stroke=INK, rx=6, sw=1.5, dash=False):
    d = ' stroke-dasharray="5 4"' if dash else ""
    return (f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" '
            f'fill="{fill}" stroke="{stroke}" stroke-width="{sw}"{d}/>\n')


def line(pts, colour, w=3, dash=False):
    d = ' stroke-dasharray="6 5"' if dash else ""
    p = " ".join(f"{x},{y}" for x, y in pts)
    return (f'<polyline points="{p}" fill="none" stroke="{colour}" '
            f'stroke-width="{w}" stroke-linejoin="round"{d}/>\n')


def dot(x, y, colour):
    return f'<circle cx="{x}" cy="{y}" r="4.5" fill="{colour}"/>\n'


def flag(x, y, name, up=True):
    """A net label: every flag with the same name is the same wire."""
    colour = RED if name == "3V3" else BLACK
    h = 20
    top = y - h if up else y
    return (rect(x - 19, top, 38, h, colour, colour, 4)
            + T(x, top + 14, name, 12, weight="bold", fill="#fff"))


def resistor(x, y1, y2, label):
    """IEC resistor between (x, y1) and (x, y2), y1 < y2."""
    mid = (y1 + y2) / 2
    return (line([(x, y1), (x, mid - 18)], RED)
            + line([(x, mid + 18), (x, y2)], INK2)
            + rect(x - 8, mid - 18, 16, 36, "#fff", INK, 2, 2)
            + T(x + 14, mid + 5, label, 12, "start", "bold"))


def pin_x(n, x0):
    """x of pin n with the chip side up: bottom 1..12 left to right,
    top 24..13 left to right."""
    return x0 + 40 * (n - 1 if n <= 12 else 24 - n)


def render(name, w, h, body):
    svg = os.path.join(OUT, name + ".svg")
    open(svg, "w").write(HEAD.format(w=w, h=h) + body + "</svg>\n")
    subprocess.run(["rsvg-convert", "-z", "3", "-b", "white", svg,
                    "-o", os.path.join(OUT, name + ".png")], check=True)


def fig_pinout():
    W, H, x0 = 600, 330, 80
    top, bot = 110, 230
    b = T(W / 2, 30, "STEVAL-MKI191V1, chip side up", 17, weight="bold")
    b += T(W / 2, 50, "IIS2DLPC on a DIL24 adapter. Pins from ST data brief "
           "DB3640 Rev 2.", 12, fill=INK2)
    b += rect(x0 - 30, top, 40 * 11 + 60, bot - top, "#e9f1ea", "#7c9a80")
    # the chip and the board's own silkscreen
    b += rect(W / 2 - 15, 140, 30, 30, "#333", "#333", 3)
    b += T(W / 2, 188, "U1  IIS2DLPC", 11, fill=INK2)
    b += T(x0 - 18, 177, "JP2", 10, "start", fill=INK2)
    b += T(x0 - 18, 190, "JP1", 10, "start", fill=INK2)
    for n in range(1, 25):
        x, on_top = pin_x(n, x0), n > 12
        y = top if on_top else bot
        sig = SIGNAL.get(n)
        fill = COLOUR[n] if sig else "#fff"
        b += (f'<circle cx="{x}" cy="{y}" r="8" fill="{fill}" '
              f'stroke="{INK if sig else NC}" stroke-width="1.5"/>\n')
        num_y = y + 26 if on_top else y - 16
        b += T(x, num_y, str(n), 11, weight="bold" if sig else None,
               fill=INK if sig else NC)
        lab_y = y - 18 if on_top else y + 30
        b += T(x, lab_y, sig or "nc", 11, weight="bold" if sig else None,
               fill=INK if sig else NC)
    # pin 1 marker
    b += T(x0, bot + 56, "▲ pin 1", 11, weight="bold")
    b += T(W / 2, H - 12, "Filled pins are wired. The adapter has decoupling "
           "capacitors but no I2C pull-ups.", 12, fill=INK2)
    render("fig-bench-1-pinout", W, H, b)


def fig_wiring():
    W, H, x0 = 1000, 510, 110
    top, bot = 290, 380          # adapter's pin rows
    NX = 760                     # Nucleo's left edge
    b = T(W / 2, 28, "Wiring the IIS2DLPC adapter to the NUCLEO-L476RG",
          17, weight="bold")
    b += T(W / 2, 48, "Flags with the same name are one net: run each to "
           "the breadboard rail, and the rail to the Nucleo.", 12, fill=INK2)

    # adapter body
    b += rect(x0 - 30, top, 40 * 11 + 60, bot - top, "#e9f1ea", "#7c9a80")
    b += T(x0 + 220, top + 53, "STEVAL-MKI191V1 (IIS2DLPC), chip side up",
           12, weight="bold", fill=INK2)
    for n in range(1, 25):
        x, on_top = pin_x(n, x0), n > 12
        y = top if on_top else bot
        sig = SIGNAL.get(n)
        b += (f'<circle cx="{x}" cy="{y}" r="6" '
              f'fill="{COLOUR[n] if sig else "#fff"}" '
              f'stroke="{INK if sig else NC}" stroke-width="1.2"/>\n')
        b += T(x, y + 20 if on_top else y - 11, str(n), 10,
               fill=INK if sig else NC)
        if sig:
            b += T(x, y + 32 if on_top else y - 23, sig, 10, weight="bold")

    px = {n: pin_x(n, x0) for n in SIGNAL}
    # ties: CS high selects I2C, SA0 low gives address 0x18
    for n, name in [(19, "3V3"), (22, "GND"), (13, "GND")]:
        c = RED if name == "3V3" else BLACK
        b += line([(px[n], top), (px[n], top - 30)], c)
        b += flag(px[n], top - 30, name)
    for n in (1, 2):
        b += line([(px[n], bot), (px[n], bot + 30)], RED)
        b += flag(px[n], bot + 30, "3V3", False)
    b += line([(px[15], top), (px[15], top - 30)], GREY, 2, True)

    # signals to the Nucleo
    ySDA, ySCL, yINT = 130, 170, 210
    b += line([(px[21], top), (px[21], ySDA), (NX, ySDA)], BLUE)
    b += line([(px[20], top), (px[20], ySCL), (NX, ySCL)], YELLOW)
    b += line([(px[14], top), (px[14], yINT), (NX, yINT)], GREEN)

    # pull-ups: SDA's above its line, SCL's below its line
    rs, rc = 620, 420
    b += dot(rs, ySDA, BLUE) + resistor(rs, 82, ySDA, "4.7 kΩ pull-up")
    b += flag(rs, 82, "3V3")
    b += dot(rc, ySCL, YELLOW)
    b += (line([(rc, ySCL), (rc, ySCL + 12)], INK2)
          + rect(rc - 8, ySCL + 12, 16, 36, "#fff", INK, 2, 2)
          + line([(rc, ySCL + 48), (rc, ySCL + 60)], RED)
          + T(rc + 14, ySCL + 35, "4.7 kΩ pull-up", 12, "start", "bold"))
    b += flag(rc, ySCL + 60, "3V3", False)

    b += T(x0 - 30, H - 34, "CS (19) high selects I2C. SA0 (22) low sets "
           "the address to 0x18. INT2 (15, dashed) is optional: later, to "
           "D8 (PA9).", 12, "start", fill=INK2)
    b += T(x0 - 30, H - 14, "Wire colours are suggestions: red 3V3, "
           "black GND, blue SDA, yellow SCL, green INT1.", 12, "start",
           fill=INK2)

    # the Nucleo
    b += rect(NX, 80, 210, 360, "#f4f4f2", INK)
    b += T(NX + 105, 104, "NUCLEO-L476RG", 14, weight="bold")
    rows = [(ySDA, BLUE, "D14", "PB9  I2C1_SDA  CN5-9"),
            (ySCL, YELLOW, "D15", "PB8  I2C1_SCL  CN5-10"),
            (yINT, GREEN, "D7", "PA8  EXTI8  CN9-8")]
    for y, c, ard, rest in rows:
        b += dot(NX, y, c)
        b += T(NX + 12, y + 5, ard, 13, "start", "bold")
        b += T(NX + 50, y + 5, rest, 11, "start", fill=INK2)
    for y, name, rest in [(320, "3V3", "CN6-4"), (370, "GND", "CN6-6")]:
        c = RED if name == "3V3" else BLACK
        b += line([(NX - 50, y), (NX, y)], c) + dot(NX, y, c)
        b += flag(NX - 69, y + 10, name)
        b += T(NX + 12, y + 5, name, 13, "start", "bold")
        b += T(NX + 50, y + 5, rest + "  (power header)", 11, "start",
               fill=INK2)
    b += T(NX + 105, 422, "3.3 V only. Not 5V.", 11, weight="bold", fill=RED)
    render("fig-bench-2-wiring", W, H, b)


def fig_gps():
    W, H = 1000, 380
    b = T(W / 2, 28, "The GPS stand-in: NMEA from the Mac into UART4",
          17, weight="bold")
    b += T(W / 2, 48, "cairn-gateway --nmea <log> writes 9600-baud NMEA "
           "sentences; the firmware reads them as if from a receiver.",
           12, fill=INK2)
    # the Mac
    b += rect(30, 120, 170, 120, "#f4f4f2", INK)
    b += T(115, 150, "Mac", 15, weight="bold")
    b += T(115, 176, "cairn-gateway --nmea", 11, mono=True)
    b += T(115, 196, "/dev/cu.usbserial-*", 11, mono=True, fill=INK2)
    b += line([(200, 180), (320, 180)], INK2, 5)
    b += T(260, 170, "USB", 11, weight="bold", fill=INK2)
    # the CP2102
    CX = 320
    b += rect(CX, 90, 200, 220, "#eaf0f7", "#6b88a8")
    b += T(CX + 100, 114, "CP2102 USB-to-UART", 14, weight="bold")
    b += T(CX + 100, 132, "logic level 3.3 V", 11, fill=INK2)
    pins = [(160, "TXD", BLUE), (200, "RXD", GREY), (240, "GND", BLACK),
            (270, "3V3", NC), (295, "5V", NC)]
    for y, name, c in pins:
        b += dot(CX + 200, y, c if c != NC else "#ccc")
        b += T(CX + 186, y + 5, name, 12, "end",
               "bold" if c != NC else None, INK if c != NC else NC)
    b += T(CX + 214, 288, "not connected:", 11, "start", fill=RED)
    b += T(CX + 214, 302, "the Nucleo has its own USB power", 11, "start",
           fill=RED)
    # the Nucleo
    NX = 760
    b += rect(NX, 90, 210, 220, "#f4f4f2", INK)
    b += T(NX + 105, 114, "NUCLEO-L476RG", 14, weight="bold")
    b += line([(CX + 200, 160), (NX, 160)], BLUE)
    b += line([(CX + 200, 200), (NX, 200)], GREY, 3, True)
    b += line([(CX + 200, 240), (NX, 240)], BLACK)
    b += T(640, 152, "TX to RX", 11, fill=INK2)
    b += T(640, 192, "optional", 11, fill=INK2)
    for y, c, ard, rest in [(160, BLUE, "A1", "PA1  UART4_RX  CN8-2"),
                            (200, GREY, "A0", "PA0  UART4_TX  CN8-1"),
                            (240, BLACK, "GND", "GND rail or CN6-6")]:
        b += dot(NX, y, c)
        b += T(NX + 12, y + 5, ard, 13, "start", "bold")
        b += T(NX + 50, y + 5, rest, 11, "start", fill=INK2)
    b += T(30, H - 34, "UART4 on PA0/PA1 is AF8. Header positions from "
           "UM1724 Table 19, checked 2026-12-01.", 12,
           "start", fill=INK2)
    b += T(30, H - 14, "A real GPS module (u-blox NEO-M8N) uses the same "
           "three wires, its TX to A1.", 12, "start", fill=INK2)
    render("fig-bench-3-gps", W, H, b)


def vtap(x, y1, y2, colour, hops=()):
    """A vertical wire from y1 down to y2 that hops over the wires at
    the y values in hops."""
    d = f"M {x} {y1} "
    for h in sorted(hops):
        d += f"L {x} {h - 7} A 7 7 0 0 1 {x} {h + 7} "
    d += f"L {x} {y2}"
    return (f'<path d="{d}" fill="none" stroke="{colour}" '
            f'stroke-width="3"/>\n')


def fig_bus():
    W, H = 1000, 470
    ySDA, ySCL = 150, 190
    NX = 800
    b = T(W / 2, 28, "One I2C bus, two sensors", 17, weight="bold")
    b += T(W / 2, 48, "I2C1 on D14/D15. Each device answers to its own "
           "address; one pair of pull-ups serves the whole bus.", 12,
           fill=INK2)
    b += line([(100, ySDA), (NX, ySDA)], BLUE)
    b += line([(100, ySCL), (NX, ySCL)], YELLOW)
    b += T(92, ySDA + 5, "SDA", 13, "end", "bold", BLUE)
    b += T(92, ySCL + 5, "SCL", 13, "end", "bold", "#b07d00")
    # pull-ups: SDA's above, SCL's below
    b += dot(150, ySDA, BLUE) + resistor(150, 92, ySDA, "4.7 kΩ")
    b += flag(150, 92, "3V3")
    b += dot(220, ySCL, YELLOW)
    b += (line([(220, ySCL), (220, ySCL + 12)], INK2)
          + rect(212, ySCL + 12, 16, 36, "#fff", INK, 2, 2)
          + line([(220, ySCL + 48), (220, ySCL + 60)], RED)
          + T(234, ySCL + 35, "4.7 kΩ", 12, "start", "bold"))
    b += flag(220, ySCL + 60, "3V3", False)

    def device(x, w, title, sub, addr, sda_x, scl_x):
        out = vtap(sda_x, ySDA, 270, BLUE, [ySCL]) + dot(sda_x, ySDA, BLUE)
        out += vtap(scl_x, ySCL, 270, YELLOW) + dot(scl_x, ySCL, YELLOW)
        out += rect(x, 270, w, 90, "#eef3ee", "#7c9a80")
        out += T(x + w / 2, 296, title, 14, weight="bold")
        out += T(x + w / 2, 315, sub, 11, fill=INK2)
        out += T(x + w / 2, 340, addr, 13, weight="bold", mono=True)
        out += T(sda_x + 6, 262, "SDA", 10, "start", fill=INK2)
        out += T(scl_x + 6, 262, "SCL", 10, "start", fill=INK2)
        out += line([(x + 30, 360), (x + 30, 385)], RED)
        out += flag(x + 30, 385, "3V3", False)
        out += line([(x + w - 30, 360), (x + w - 30, 385)], BLACK)
        out += flag(x + w - 30, 385, "GND", False)
        return out
    b += device(300, 220, "IIS2DLPC", "STEVAL-MKI191V1, pins 20 and 21",
                "address 0x18", 340, 400)
    b += device(560, 170, "SHT40", "breakout: VIN, GND, SCL, SDA",
                "address 0x44", 600, 660)

    # the Nucleo
    b += rect(NX, 100, 170, 240, "#f4f4f2", INK)
    b += T(NX + 85, 124, "NUCLEO-L476RG", 14, weight="bold")
    for y, c, ard, rest in [(ySDA, BLUE, "D14", "PB9  CN5-9"),
                            (ySCL, YELLOW, "D15", "PB8  CN5-10")]:
        b += dot(NX, y, c)
        b += T(NX + 12, y + 5, ard, 13, "start", "bold")
        b += T(NX + 52, y + 5, rest, 11, "start", fill=INK2)
    for y, name, rest in [(250, "3V3", "CN6-4"), (300, "GND", "CN6-6")]:
        c = RED if name == "3V3" else BLACK
        b += line([(NX - 30, y), (NX, y)], c) + dot(NX, y, c)
        b += flag(NX - 50, y + 10, name)
        b += T(NX + 12, y + 5, name, 13, "start", "bold")
        b += T(NX + 52, y + 5, rest, 11, "start", fill=INK2)

    b += T(60, H - 34, "Breakouts often carry their own 10 kΩ pull-ups; in "
           "parallel with these 4.7 kΩ that is about 3.2 kΩ, still fine.",
           12, "start", fill=INK2)
    b += T(60, H - 14, "The IIS2DLPC's WHO_AM_I register also reads 0x44. "
           "That is a register value, not a bus address: no clash.", 12,
           "start", fill=INK2)
    render("fig-bench-4-i2c-bus", W, H, b)


PURPLE, ORANGE = "#7b4fa0", "#d0661f"


def fig_analyzer():
    W, H = 1100, 800
    b = T(W / 2, 30, "Hooking up the logic analyzer: interrupt latency, "
          "Chapter 18", 18, weight="bold")
    b += T(W / 2, 52, "Leads go on the Nucleo's ST morpho header CN10 "
           "(male pins). UM1724 7.14: it can be probed by a logic "
           "analyzer.", 12, fill=INK2)
    # the analyzer
    AX, AY = 40, 100
    b += rect(AX, AY, 230, 420, "#f4f4f2", INK)
    b += T(AX + 115, AY + 26, "USB logic analyzer", 15, weight="bold")
    b += T(AX + 115, AY + 44, "8 channel, 24 MHz", 12, fill=INK2)
    b += T(AX + 115, AY + 60, "USB to the Spark (or the Mac)", 11,
           fill=INK2)
    leads = [  # label on the case, PulseView name, colour, CN10 pin
        ("CH1", "D0", GREEN, 23), ("CH2", "D1", PURPLE, 29),
        ("CH3", "D2", ORANGE, 27), ("CH4", "D3", YELLOW, 3),
        ("CH5", "D4", BLUE, 5), ("CH6", "D5", None, None),
        ("CH7", "D6", None, None), ("CH8", "D7", None, None),
        ("GND", "", BLACK, 9)]
    ax = AX + 230
    ys = {}
    for i, (case, pv, c, pin) in enumerate(leads):
        y = AY + 100 + i * 34
        ys[case] = y
        b += dot(ax, y, c or "#ccc")
        b += T(ax - 14, y + 5, case, 13, "end", "bold" if c else None,
               INK if c else NC)
        if pv:
            b += T(AX + 16, y + 5, f"PulseView {pv}", 11, "start",
                   fill=INK2 if c else NC)
    b += T(AX + 115, AY + 408, "case labels vary: some say 0-7",
           11, fill=INK2)
    # CN10, odd pins
    SX = 680
    def py(p):
        return 92 + (p - 1) // 2 * 24
    b += rect(SX - 16, py(1) - 16, 32, py(37) - py(1) + 32, "#e9e7e2",
              INK2, 4)
    b += T(SX, py(1) - 24, "CN10, odd pins", 12, weight="bold")
    used = {p: (c, case) for case, _, c, p in leads if p}
    for p in range(1, 38, 2):
        c = used.get(p, (None,))[0]
        b += (f'<rect x="{SX - 6}" y="{py(p) - 6}" width="12" '
              f'height="12" fill="{c or "#fff"}" stroke="{INK2}"/>\n')
        b += T(SX + 24, py(p) + 4, str(p), 10, "start",
               "bold" if c else None, INK if c else NC)
    names = {3: ("PB8", "D15", "I2C1_SCL (optional)"),
             5: ("PB9", "D14", "I2C1_SDA (optional)"),
             9: ("GND", "", "ground: clip this first"),
             23: ("PA8", "D7", "EXTI8: the edge"),
             27: ("PB4", "D5", "TIM3_CH1: the pulses (optional)"),
             29: ("PB5", "D4", "the handler's marker pin")}
    for p, (pin, ard, what) in names.items():
        y = py(p) + 4
        b += T(SX + 48, y, pin, 12, "start", "bold")
        b += T(SX + 88, y, ard, 12, "start", "bold", INK2)
        b += T(SX + 124, y, what, 12, "start", fill=INK2)
    # wires: each on its own vertical lane
    lanes = {"GND": 300, "CH5": 330, "CH4": 360, "CH1": 420,
             "CH3": 450, "CH2": 480}
    for case, _, c, p in leads:
        if not p:
            continue
        x = lanes[case] + 120
        b += line([(ax, ys[case]), (x, ys[case]), (x, py(p)),
                   (SX - 6, py(p))], c)
    # NUCLEO note
    b += T(SX + 48, py(37) + 4, "NUCLEO-L476RG, right-hand morpho "
           "header", 11, "start", fill=INK2)
    # the pulse jumper
    JY = 600
    b += rect(40, JY - 40, W - 80, 150, "#fbf6ee", "#c9b48a")
    b += T(60, JY - 16, "For the pulse runs only: a jumper from D5 to D7 "
           "on the Arduino headers, through 1 kΩ", 13, "start", "bold")
    b += dot(120, JY + 40, ORANGE)
    b += T(120, JY + 70, "D5", 13, weight="bold")
    b += T(120, JY + 86, "PB4  CN9-6", 11, fill=INK2)
    b += line([(120, JY + 40), (260, JY + 40)], ORANGE)
    b += rect(260, JY + 30, 50, 20, "#fff", INK, 2, 2)
    b += T(285, JY + 22, "1 kΩ", 11, weight="bold")
    b += line([(310, JY + 40), (450, JY + 40)], GREEN)
    b += dot(450, JY + 40, GREEN)
    b += T(450, JY + 70, "D7", 13, weight="bold")
    b += T(450, JY + 86, "PA8  CN9-8", 11, fill=INK2)
    b += line([(450, JY + 40), (560, JY + 40)], GREEN, 3, True)
    b += T(570, JY + 30, "INT1 (adapter pin 14): unplug its wire from D7",
           12, "start", "bold", RED)
    b += T(570, JY + 48, "for the pulse runs. Two outputs on one pin fight;",
           12, "start", fill=INK2)
    b += T(570, JY + 66, "the 1 kΩ limits it to 3.3 mA if one is "
           "forgotten.", 12, "start", fill=INK2)
    b += T(570, JY + 84, "Plug INT1 back for real shocks (tap the board).",
           12, "start", fill=INK2)
    b += T(40, H - 36, "Pins from UM1724 Rev 17, Tables 23 and 32; PB4 "
           "AF2 = TIM3_CH1 from DS10198 (PB4 is NJTRST after reset; the "
           "firmware sets AF2). Checked 2026-12-22.", 11, "start",
           fill=INK2)
    b += T(40, H - 18, "Finding the pins: CN10's odd column carries the "
           "Arduino signals in order (CN10-3 = D15 ... CN10-37 = D0). "
           "Beep each lead's pin against its D7, D5, D4 twin.", 11,
           "start", fill=INK2)
    render("fig-bench-5-analyzer", W, H, b)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    fig_pinout()
    fig_wiring()
    fig_gps()
    fig_bus()
    fig_analyzer()
    print("wrote", ", ".join(sorted(f for f in os.listdir(OUT)
                                    if f.startswith("fig-bench"))))
