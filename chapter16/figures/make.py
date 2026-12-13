"""Figures for Chapter 16. Every number is read from the repository, never
typed: V1's ELF and headers, the kernel's sources, the captures in
chapter16/outputs/, and part 3/power-model/currents.csv. The power charts
are calculated from datasheets and say so on the figure.

fig-16-1-overrun   H1  D1: the 73-byte message across rx_buf and ota_state
fig-16-2-brick     H1  D1's consequence in flash: the transfer, then E
fig-16-3-regions   H2  V1's data in the kernel: six MPU regions, to scale
fig-16-4-doors     H2  Which regions each entry point into C opens
fig-16-5-unwind    H2  A fault inside V1's USART2 handler, unwound
fig-16-6-breaker   H2  The restart's backoff, from D1 sent six times
fig-16-7-isolation H3  What the MPU fences and what the type system does
fig-16-8-loop      H4  V1's superloop against the kernel's tasks
fig-16-9-reports   H5  Average draw by reports a day, against the budget
fig-16-10-lifetime H5  Lifetime by hours moving a day
fig-16-11-mpu      H6  An MMU's page table against the MPU's eight regions

usage: python3 make.py [out dir]   (default: this folder)
needs: arm-none-eabi-nm (Arm GNU Toolchain), and rsvg-convert or
resvg (`cargo install resvg`)
"""
import csv, os, re, shutil, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
# The book repo keeps the code in part 3/ and the captures in
# chapter16/outputs/; the companion repo keeps both in chapter16/.
P3 = os.path.join(ROOT, "part 3")
P3 = P3 if os.path.isdir(P3) else ROOT
OUTS = os.path.join(ROOT, "chapter16", "outputs")
OUTS = OUTS if os.path.isdir(OUTS) else os.path.join(ROOT, "outputs")
OUT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else HERE
NM = os.path.expanduser("~/.local/arm-gnu-toolchain/bin/arm-none-eabi-nm")

INK, INK2, MID, LIGHT, PALE, GRID = (
    "#222", "#52514e", "#8a8a86", "#c9c8c4", "#ecebe8", "#d9d9d6")
HEAD = ('<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
        'viewBox="0 0 {w} {h}" font-family="Arial, Helvetica, sans-serif">\n'
        '<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" '
        'markerWidth="7" markerHeight="7" orient="auto-start-reverse">'
        '<path d="M0,0 L10,5 L0,10 z" fill="#222"/></marker>'
        '<pattern id="hatch" width="7" height="7" '
        'patternUnits="userSpaceOnUse" patternTransform="rotate(45)">'
        '<rect width="7" height="7" fill="#fff"/>'
        '<line x1="0" y1="0" x2="0" y2="7" stroke="#222" stroke-width="2"/>'
        '</pattern></defs>\n<rect width="{w}" height="{h}" fill="#fff"/>\n')


# --- drawing -------------------------------------------------------------

def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def T(x, y, s, size=12, anchor="start", weight=None, fill=INK, mono=False,
      italic=False):
    a = f' font-weight="{weight}"' if weight else ""
    a += ' font-style="italic"' if italic else ""
    a += ' font-family="Menlo, monospace"' if mono else ""
    return (f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" '
            f'text-anchor="{anchor}" fill="{fill}"{a}>{esc(s)}</text>\n')


def R(x, y, w, h, fill="#fff", stroke=INK, rx=0, sw=1.2, dash=False):
    d = ' stroke-dasharray="4 3"' if dash else ""
    return (f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" '
            f'rx="{rx}" fill="{fill}" stroke="{stroke}" stroke-width="{sw}"'
            f'{d}/>\n')


def L(x1, y1, x2, y2, stroke=INK, sw=1.2, dash=False, arrow=False):
    d = ' stroke-dasharray="4 3"' if dash else ""
    m = ' marker-end="url(#a)"' if arrow else ""
    return (f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" '
            f'stroke="{stroke}" stroke-width="{sw}"{d}{m}/>\n')


def path(d, stroke=INK, sw=1.4, fill="none", dash=False, arrow=False):
    a = ' stroke-dasharray="5 4"' if dash else ""
    m = ' marker-end="url(#a)"' if arrow else ""
    return (f'<path d="{d}" fill="{fill}" stroke="{stroke}" '
            f'stroke-width="{sw}"{a}{m}/>\n')


def brace(x1, x2, y, label, size=11, up=False):
    """A bracket under (or over) x1..x2, with a label."""
    k = -6 if up else 6
    s = path(f"M{x1},{y} v{k} H{x2} v{-k}", sw=1)
    ty = y + (k * 2.6 if up else k * 3)
    return s + T((x1 + x2) / 2, ty, label, size, "middle", fill=INK2)


def save(name, w, h, body):
    svg = os.path.join(OUT, name + ".svg")
    open(svg, "w").write(HEAD.format(w=w, h=h) + body + "</svg>\n")
    png = os.path.join(OUT, name + ".png")
    if shutil.which("rsvg-convert"):
        cmd = ["rsvg-convert", "-z", "3", "-b", "white", svg, "-o", png]
    else:  # resvg: `cargo install resvg`
        cmd = ["resvg", "--zoom", "3", "--background", "white", svg, png]
    subprocess.run(cmd, check=True)
    print(name)


def kb(n):
    return f"{n // 1024} KB" if n % 1024 == 0 else f"{n:,} B"


# --- the repository's numbers ---------------------------------------------

def read(*p):
    return open(os.path.join(*p)).read()


def one(pattern, text, cast=str, flags=0):
    m = re.search(pattern, text, flags)
    if not m:
        sys.exit(f"make.py: no match for {pattern!r}")
    return cast(m.group(1))


def v1_symbols():
    elf = os.path.join(P3, "v1", "build", "l476rg", "cairn-v1.elf")
    if not os.path.exists(elf):
        subprocess.run(["make", "-C", os.path.join(P3, "v1")], check=True,
                       stdout=subprocess.DEVNULL)
    out = subprocess.run([NM, "-S", elf], capture_output=True, text=True,
                         check=True).stdout
    sym = {}
    for line in out.splitlines():
        f = line.split()
        if len(f) == 4:
            sym[f[3]] = (int(f[0], 16), int(f[1], 16))
    return sym


def regions():
    src = read(P3, "firmware", "cairn-kernel", "src", "fence.rs")
    rx = (r'Region\s*\{\s*name:\s*"(\w+)",\s*base:\s*(0x[0-9a-f_]+),'
          r'\s*size:\s*(\d+)')
    return [(n, int(b.replace("_", ""), 16), int(s))
            for n, b, s in re.findall(rx, src)]


def section_sizes():
    txt = read(OUTS, "map-rounding.txt")
    return {n: int(s, 16) for n, s in
            re.findall(r"^\.v1_(\w+)\s+(0x[0-9a-f]+)\s+0x", txt, re.M)}


def currents():
    rows = csv.DictReader(open(os.path.join(P3, "power-model",
                                            "currents.csv")))
    return {r["name"]: float(r["value"]) for r in rows}


# --- H1 ----------------------------------------------------------------------

def fig_overrun():
    sym = v1_symbols()
    rx, rx_len = sym["rx_buf"]
    ota, ota_len = sym["ota_state"]
    radio = read(P3, "v1", "src", "radio.c")
    checked = one(r"#define OTA_MSG_MAX (\d+)", read(P3, "v1", "src",
                                                    "ota.h"), int)
    buf = one(r"#define RX_BUF_LEN (\d+)", radio, int)
    assert buf == rx_len and ota == rx + rx_len, (rx, rx_len, ota)
    msg = one(r"the first message is (\d+) bytes",
              read(OUTS, "d1-update.txt"), int)
    fields = re.findall(r"uint32_t (\w+);", read(P3, "v1", "src", "ota.c"))
    assert len(fields) * 4 == ota_len

    s, x0, W = 7, 60, 800
    b = ""
    # the message, one cell per byte, aligned with where it lands
    my = 70
    b += T(x0, my - 14, f"The update message: {msg} bytes", 12,
           weight="bold")
    b += R(x0, my, buf * s, 22, fill=PALE)
    b += T(x0 + 6, my + 15, "'D'", 11, mono=True)
    b += T(x0 + buf * s / 2, my + 15, f"bytes 0 to {buf - 1}", 11,
           "middle")
    b += R(x0 + buf * s, my, (msg - buf) * s, 22, fill="url(#hatch)")
    b += T(x0 + buf * s + 6, my + 40, f"bytes {buf} to {msg - 1}", 11)
    # V1's RAM
    ry = 150
    b += T(x0, ry - 14, "V1's RAM, as its linker script lays it out", 12,
           weight="bold")
    bh = 48
    b += R(x0, ry, rx_len * s, bh, fill="#fff")
    b += T(x0 + rx_len * s / 2, ry + 29, f"rx_buf[{rx_len}]", 13, "middle",
           mono=True)
    fx = x0 + rx_len * s
    fh = bh / len(fields)
    for i, f in enumerate(fields):
        b += R(fx, ry + i * fh, ota_len * s, fh, fill=LIGHT)
        b += T(fx + ota_len * s + 10, ry + i * fh + fh / 2 + 4,
               f"{f}: bytes {buf + 4 * i} to {buf + 4 * i + 3}", 11,
               mono=True)
    b += T(fx + ota_len * s / 2, ry - 6, "ota_state", 11, "middle",
           mono=True)
    b += T(x0, ry + bh + 16, f"0x{rx:08x}", 11, mono=True, fill=INK2)
    b += T(fx, ry + bh + 16, f"0x{ota:08x}", 11, "middle", mono=True,
           fill=INK2)
    # the same column through both
    b += L(fx, my + 22, fx, ry, stroke=INK, sw=1, dash=True)
    b += T(x0, 262, f"radio.c stores a byte while index < {checked} "
           f"(OTA_MSG_MAX). rx_buf holds {buf}.", 12)
    b += T(x0, 280, f"The last byte, {msg - 1}, lands on the low byte of "
           f"{fields[-1]}.", 12)
    save("fig-16-1-overrun", W, 296, b)


def fig_brick():
    regs = read(P3, "v1", "boards", "l476rg", "board_regs.h")
    app = one(r"APP_BASE\s+(0x[0-9a-fA-F]+)u", regs, lambda v: int(v, 16))
    stg = one(r"STAGING_BASE\s+(0x[0-9a-fA-F]+)u", regs,
              lambda v: int(v, 16))
    size = one(r"STAGING_SIZE\s+(0x[0-9a-fA-F]+)u", regs,
               lambda v: int(v, 16))
    upd = read(OUTS, "d1-update.txt")
    image = one(r"image (\d+) bytes", upd, int)
    bogus = one(r"write_addr will point at (0x[0-9a-f]+)", upd,
                lambda v: int(v, 16))
    wa, rcv = [int(v, 16) for v in re.search(
        r"20000280: ([0-9a-f]{8}) ([0-9a-f]{8})", upd).groups()]
    assert rcv == image and wa == bogus + image
    head_erased = re.search(r"08080000: (ff ){7}ff", upd) is not None
    brick = read(OUTS, "d1-brick.txt")
    app_erased = re.search(r"08000000: (ff ){7}ff", brick) is not None
    assert head_erased and app_erased

    W, x0, bw = 760, 150, 560
    sc = bw / size  # staging and the slot drawn at the same scale

    def bank(y, label, addr, segs):
        out = T(x0 - 12, y + 18, label, 12, "end", weight="bold")
        out += T(x0 - 12, y + 33, f"0x{addr:08x}", 10, "end", mono=True,
                 fill=INK2)
        out += R(x0, y, bw, 28, fill="#fff")
        for off, n, fill, text in segs:
            out += R(x0 + off * sc, y, n * sc, 28, fill=fill)
            if text:
                out += T(x0 + (off + n / 2) * sc, y + 18, text, 11,
                         "middle")
        return out

    b = T(x0, 30, "1. After the D1 transfer, before E", 13, weight="bold")
    b += bank(46, "app slot", app, [(0, image, LIGHT, "V1")])
    off = bogus - stg
    b += bank(96, "staging", stg, [(off, image, LIGHT, "the image")])
    b += brace(x0, x0 + off * sc, 134, f"{kb(off)}, still erased")
    b += T(x0 + bw, 156, f"staging is {kb(size)}", 10, "end", fill=INK2)
    b += T(x0, 206, "2. After E: copy staging's first "
           f"{image:,} bytes over the app slot", 13, weight="bold")
    b += bank(222, "app slot", app, [(0, image, "url(#hatch)", "")])
    b += T(x0 + image * sc + 8, 241, "erased: 0xFF, no vector table", 11)
    b += bank(272, "staging", stg, [(off, image, LIGHT, "the image")])
    b += T(x0, 330, f"write_addr started at 0x{bogus:08x}, so the image "
           f"went {kb(off)} in.", 12)
    b += T(x0, 348, "received was right, so E copied from the start of "
           "staging, which was blank.", 12)
    save("fig-16-2-brick", W, 362, b)


# --- H2 ----------------------------------------------------------------------

def fig_regions():
    regs = regions()
    used = section_sizes()
    used["radio"] = used.get("radio", 0)
    rxb = used.pop("rx_buf")
    W, x0, y0, rh = 760, 210, 30, 34
    sc = 0.9  # px per byte; ringlog's 512 bytes is the widest
    b = ""
    end = 0
    y = y0
    for name, base, size in regs:
        if end and base > end:  # alignment hole
            b += T(x0 - 14, y + 16, f"0x{end:08x}", 10, "end", mono=True,
                   fill=INK2)
            b += R(x0, y + 4, (base - end) * sc, rh - 18, fill="#fff",
                   dash=True, stroke=MID)
            b += T(x0 + (base - end) * sc + 8, y + 16,
                   f"{base - end} B lost to radio's alignment", 11,
                   fill=INK2)
            y += rh - 8
        b += T(x0 - 14, y + 20, f"0x{base:08x}", 10, "end", mono=True,
               fill=INK2)
        b += T(x0 - 96, y + 20, name, 12, "end", weight="bold")
        b += R(x0, y, size * sc, rh - 8, fill="#fff")
        u = used.get(name, 0)
        b += R(x0, y, u * sc, rh - 8, fill=LIGHT)
        tail = f"{u} of {size} B"
        if name == "radio":
            b += R(x0 + (size - rxb) * sc, y, rxb * sc, rh - 8,
                   fill=MID)
            b += T(x0 + (size - rxb / 2) * sc, y + 17, "rx_buf", 10,
                   "middle", fill="#fff", mono=True)
            tail = f"{u} + {rxb} (rx_buf) of {size} B"
        if name == "ota":
            tail += " (ota_state)"
        b += T(x0 + size * sc + 10, y + 17, tail, 11)
        end = base + size
        y += rh
    total = sum(s for _, _, s in regs)
    held = 2048
    b += T(x0 - 14, y + 16, f"0x{end:08x}", 10, "end", mono=True, fill=INK2)
    b += T(x0, y + 16, f"to 0x{regs[0][1] + held:08x}: "
           f"{regs[0][1] + held - end} B unused, then the kernel's RAM",
           11, fill=INK2)
    y += 34
    b += R(x0, y, 14, 12, fill=LIGHT) + T(x0 + 20, y + 10, "V1's data", 11)
    b += R(x0 + 110, y, 14, 12, fill="#fff") + T(
        x0 + 130, y + 10, "rounding up to the region", 11)
    b += T(x0, y + 34, f"{sum(used.values()) + rxb} bytes of V1 data in "
           f"{total} bytes of regions, read-only unless their module "
           "runs.", 12)
    save("fig-16-3-regions", W, y + 48, b)


def entry_points():
    src = read(P3, "firmware", "cairn-kernel", "src", "main.rs")
    names = [n for n, _, _ in regions()]
    bits = {"LOG": "ringlog", "NMEA": "nmea", "SENSOR": "sensor",
            "POWER": "power", "RADIO": "radio", "OTA": "ota"}

    def opened(expr):
        if "ALL" in expr:
            return set(names)
        return {bits[m] for m in re.findall(r"fence::(\w+)", expr)}

    rows = []
    for m in re.finditer(r"fn (\w+)\([^)]*\)[^{]*\{(.*?)\n\}", src, re.S):
        fn, body = m.groups()
        lets = re.search(r"let open\s*=\s*([^;]+);", body)
        for c in re.finditer(r"call_c\(\s*&(\w+),\s*([^,]+?),\s*v1::(\w+)",
                             body):
            dom, expr, cfn = c.groups()
            expr = lets.group(1) if expr.strip() == "open" else expr
            kind = ("boot" if fn in ("main", "boot") else
                    "interrupt" if fn.isupper() else "task")
            rows.append((fn, kind, cfn, dom.lower(), opened(expr)))
    return names, rows


def fig_doors():
    names, rows = entry_points()
    W, x0, y0, cw, rh = 760, 300, 64, 66, 30
    b = T(x0 + cw * len(names) / 2, 24, "V1's regions", 12, "middle",
          weight="bold")
    for j, n in enumerate(names):
        b += T(x0 + j * cw + cw / 2, y0 - 12, n, 11, "middle")
    for i, (fn, kind, cfn, dom, op) in enumerate(rows):
        y = y0 + i * rh
        label = {"task": f"{fn} task", "interrupt": f"{fn} interrupt",
                 "boot": "boot"}[kind]
        b += T(20, y + 19, label, 12, weight="bold")
        b += T(x0 - 12, y + 19, f"{cfn}()", 11, "end", mono=True,
               fill=INK2)
        for j, n in enumerate(names):
            o = n in op
            b += R(x0 + j * cw + 2, y + 2, cw - 4, rh - 4,
                   fill=INK if o else PALE, stroke=INK if o else LIGHT)
            b += T(x0 + j * cw + cw / 2, y + 19, "write" if o else "read",
                   11, "middle", fill="#fff" if o else MID)
        if fn == "USART2":
            b += R(14, y, x0 + cw * len(names) - 10, rh, fill="none",
                   stroke=INK, sw=2.2)
            usart_y = y
    y = y0 + len(rows) * rh + 26
    b += T(20, y, "D1 runs in the USART2 interrupt, where only radio's "
           "region is open,", 12)
    b += T(20, y + 18, "so its 65th byte, the first of ota's region, "
           "faults.", 12)
    b += T(20, y + 42, "The radio task opens ota's too: radio_poll calls "
           "ota_handle itself.", 12, fill=INK2)
    save("fig-16-4-doors", W, y + 56, b)


def fig_unwind():
    asm = read(P3, "firmware", "cairn-kernel", "src", "fence.rs")
    lo, hi = re.search(r"push \{\{r(\d+)-r(\d+), lr\}\}", asm).groups()
    slo, shi = re.search(r"vpush \{\{s(\d+)-s(\d+)\}\}", asm).groups()
    saved = 4 * (int(hi) - int(lo) + 2) + 4 * (int(shi) - int(slo) + 1)
    W, x0, bw, bh = 800, 40, 330, 40
    frames = [
        ("the interrupted task (thread mode)", "#fff", False),
        ("exception frame: USART2 entry (hardware)", PALE, False),
        ("USART2 wrapper (Rust): call_c(&RADIO, ...)", "#fff", False),
        (f"c_enter: {saved} bytes of saved registers", LIGHT, True),
        ("USART2_IRQHandler, radio_rx_byte (V1's C)", "url(#hatch)", False),
        ("exception frame: MemManage entry (hardware)", PALE, False),
    ]
    b = T(x0, 22, "The stack, growing down", 12, weight="bold")
    y = 34
    ys = []
    for text, fill, mark in frames:
        b += R(x0, y, bw, bh, fill=fill)
        if fill == "url(#hatch)":
            b += R(x0 + 8, y + 10, bw - 16, 20, fill="#fff", stroke="none")
        b += T(x0 + bw / 2, y + 25, text, 11, "middle")
        ys.append(y)
        y += bh
    sp_y = ys[3] + bh
    b += L(x0 + bw, sp_y, x0 + bw + 26, sp_y, sw=1.6)
    b += T(x0 + bw + 30, sp_y + 4, "saved SP", 11, weight="bold")
    # the steps
    sx, sy = 520, 52
    steps = [
        "1. radio_rx_byte writes the first byte of",
        "   ota's region. The MPU refuses: MemManage.",
        "2. fence_fault logs the address and the PC,",
        "   marks radio failed, and masks USART2.",
        "3. It rewrites the stacked PC to c_abort,",
        "   and the stacked r0 to the saved SP.",
        "4. The exception returns into c_abort, which",
        "   sets SP back, past V1's frames, and",
        "   returns 1 from c_enter.",
        "5. call_c returns Err(Failed). The wrapper",
        "   returns, and the USART2 interrupt ends.",
    ]
    for i, s in enumerate(steps):
        b += T(sx, sy + i * 17, s, 11.5, mono=False)
    b += path(f"M{x0 + bw + 4},{ys[5] + 20} C{x0 + bw + 70},{ys[5] + 20} "
              f"{x0 + bw + 70},{sp_y + 22} {x0 + bw + 8},{sp_y + 10}",
              arrow=True, dash=True)
    b += T(x0 + bw + 74, ys[4] + 30, "c_abort", 11, mono=True)
    save("fig-16-5-unwind", W, y + 16, b)


def fig_breaker():
    txt = read(OUTS, "d1-restart-breaker.txt")
    waits = [(int(n), int(s)) for n, s in
             re.findall(r"failure (\d+), restart in (\d+)s", txt)]
    tripped = "breaker open" in txt
    W, H, x0, y0, pw, ph = 760, 330, 80, 30, 600, 220
    top = 40  # seconds, the axis; the cooldown is drawn broken
    sc = ph / top
    b = ""
    for t in range(0, top + 1, 10):
        y = y0 + ph - t * sc
        b += L(x0, y, x0 + pw, y, stroke=GRID, sw=1)
        b += T(x0 - 8, y + 4, f"{t}", 11, "end", fill=INK2)
    b += T(x0 - 50, y0 + ph / 2, "wait before restart (s)", 11, "middle",
           fill=INK2).replace("<text", f'<text transform="rotate(-90 '
                              f'{x0 - 50} {y0 + ph / 2})"')
    n = len(waits)
    bw = pw / n
    for i, (k, s) in enumerate(waits):
        x = x0 + i * bw + bw * 0.25
        w = bw * 0.5
        h = min(s, top) * sc
        b += R(x, y0 + ph - h, w, h, fill=INK if s <= top else "url(#hatch)",
               rx=0)
        if s > top:  # the break marks
            yb = y0 + 14
            b += path(f"M{x - 4},{yb + 4} l{w / 2 + 4},-8 l{w / 2 + 4},8",
                      stroke="#fff", sw=6)
            b += path(f"M{x - 4},{yb + 4} l{w / 2 + 4},-8 l{w / 2 + 4},8",
                      sw=1.2)
            b += T(x + w / 2, y0 - 6, f"{s:,} s", 12, "middle",
                   weight="bold")
        else:
            b += T(x + w / 2, y0 + ph - h - 6, f"{s} s", 12, "middle")
        b += T(x + w / 2, y0 + ph + 18, f"{k}", 12, "middle")
    b += L(x0, y0 + ph, x0 + pw, y0 + ph, sw=1.2)
    b += T(x0 + pw / 2, y0 + ph + 38, "failure, in a row", 11, "middle",
           fill=INK2)
    if tripped:
        bx = x0 + (n - 1) * bw + bw * 0.25 - 10
        b += T(bx, y0 + 6, "the breaker opens:", 12, "end")
        b += T(bx, y0 + 22, "one try an hour", 12, "end")
    b += T(x0, H - 12, "From the bench: D1 sent six times against "
           "cairn-kernel (d1-restart-breaker.txt).", 11, fill=INK2)
    save("fig-16-6-breaker", W, H, b)


# --- H3 ----------------------------------------------------------------------

def fig_isolation():
    W, cw, gap, x0, lh = 760, 220, 26, 30, 54
    cols = [
        ("Tock", [("processes, in any language", True),
                  ("capsules, in Rust", False),
                  ("the kernel, in Rust, with unsafe", False)]),
        ("Hubris", [("tasks, unprivileged, any language", True),
                    ("note", None),
                    ("the kernel, in Rust", False)]),
        ("cairn-kernel", [("V1's C modules, one region each", True),
                          ("tasks, in Rust", False),
                          ("the kernel, in Rust, with unsafe", False)]),
    ]
    b = ""
    for i, (name, layers) in enumerate(cols):
        x = x0 + i * (cw + gap)
        b += T(x + cw / 2, 26, name, 14, "middle", weight="bold")
        y = 40
        for text, mpu, in layers:
            if mpu is None:
                b += T(x + cw / 2, y + lh / 2, "every task in its own MPU "
                       "regions", 11, "middle", fill=INK2, italic=True)
                y += lh
                continue
            b += R(x, y, cw, lh - 6, fill="url(#hatch)" if mpu else PALE,
                   rx=4)
            if mpu:
                b += R(x + 8, y + 12, cw - 16, lh - 30, fill="#fff",
                       stroke="none")
            b += T(x + cw / 2, y + lh / 2, text, 11.5, "middle")
            y += lh
    y = 40 + 3 * lh + 16
    b += R(x0, y, 22, 14, fill="url(#hatch)") + T(
        x0 + 30, y + 12, "fenced by the MPU, at run time", 12)
    b += R(x0 + 300, y, 22, 14, fill=PALE) + T(
        x0 + 330, y + 12, "fenced by the type system, at compile time", 12)
    b += T(x0, y + 44, "Tock and Hubris fence untrusted processes and tasks "
           "with the MPU. cairn-kernel fences the", 12)
    b += T(x0, y + 62, "C it has not ported yet. Sources: Levy et al., "
           "SOSP '17; the Hubris Reference.", 12)
    save("fig-16-7-isolation", W, y + 76, b)


# --- H4 ----------------------------------------------------------------------

def fig_loop():
    main_c = read(P3, "v1", "src", "main.c")
    body = re.search(r"int main\(void\)\s*\{(.*)", main_c, re.S).group(1)
    loop = re.search(r"while \(1\) \{(.*?)\}", body, re.S).group(1)
    # tl_ calls are the timeline hook (TIMELINE=1), not V1's work.
    calls = [c for c in re.findall(r"(\w+)\(\);", loop)
             if not c.startswith("tl_")]
    assert calls, "no calls in main's loop"
    src = read(P3, "firmware", "cairn-kernel", "src", "main.rs")
    tasks = []
    for m in re.finditer(r"(#\[cfg\([^\n]*\)\]\s*)?"
                         r"#\[embassy_executor::task\]\s*async fn (\w+)"
                         r"\(\)\s*\{(.*?)\n\}", src, re.S):
        cfg, name, body = m.groups()
        if cfg:  # only in some builds (the Stop 2 radio window)
            continue
        ms = re.search(r"Timer::after_millis\((\d+)\)", body)
        s = re.search(r"Timer::after_secs\((\d+)\)", body)
        if "SENSOR_WAKE.wait()" in body:
            tick = one(r"#\[cfg\(accel_wake\)\]\s*const SENSOR_TICK: "
                       r"Duration = Duration::from_secs\((\d+)\)", src)
            when = f"on its interrupts, or a {tick} s tick"
        elif "RADIO_WAKE.wait()" in body:
            when = "on USART2, or after a reading"
        elif ms:
            when = f"every {ms.group(1)} ms"
        elif s:
            when = f"every {s.group(1)} s"
        else:
            raise SystemExit(f"fig_loop: what does {name} wait on?")
        tasks.append((name, when))
    irqs = re.findall(r"#\[interrupt\]\s*fn (\w+)\(\)", src)

    W = 760
    b = T(40, 26, "V1: the superloop", 14, weight="bold")
    cx, cy, r = 170, 150, 82
    b += f'<circle cx="{cx}" cy="{cy}" r="{r}" fill="none" stroke="{INK}" '
    b += 'stroke-width="1.4" stroke-dasharray="1 0"/>\n'
    import math
    for i, c in enumerate(calls):
        a = -math.pi / 2 + i * 2 * math.pi / len(calls)
        x, y = cx + r * math.cos(a), cy + r * math.sin(a)
        b += R(x - 58, y - 14, 116, 28, fill=PALE, rx=4)
        b += T(x, y + 5, f"{c}()", 11.5, "middle", mono=True)
    b += T(cx, cy - 4, "while (1)", 12, "middle", mono=True)
    b += T(cx, cy + 14, "never sleeps", 11, "middle", fill=INK2)
    b += T(40, 270, "Each call checks millis() and returns. The core is "
           "never idle (D5).", 11.5, fill=INK2)

    x1 = 400
    b += T(x1, 26, "V2: the kernel's executor", 14, weight="bold")
    y = 44
    for name, when in tasks:
        b += R(x1, y, 330, 26, fill=PALE, rx=4)
        b += T(x1 + 10, y + 17, f"{name}", 12, mono=True)
        b += T(x1 + 320, y + 17, when, 11, "end", fill=INK2)
        y += 32
    b += T(x1, y + 14, "interrupts:", 11.5, weight="bold")
    b += T(x1 + 72, y + 14, ", ".join(irqs), 11.5, mono=True)
    y += 30
    b += R(x1, y, 330, 30, fill="url(#hatch)", rx=4)
    b += R(x1 + 8, y + 7, 314, 16, fill="#fff", stroke="none")
    b += T(x1 + 165, y + 19, "no task ready: the core sleeps (WFE, "
           "or Stop 2)", 11.5, "middle")
    b += T(x1, y + 52, "A task waits on its interrupt or a timer; either "
           "wakes", 11.5, fill=INK2)
    b += T(x1, y + 68, "the core, and only the ready tasks run.", 11.5,
           fill=INK2)
    save("fig-16-8-loop", W, 290, b)


# --- H5 ----------------------------------------------------------------------

CELL_MAH = 2450.0  # mAh, Saft LS 14500 nominal (data sheet, Dec 2005)
YEAR_H = 8766.0    # 365.25 days


def mcu():
    """The MCU's cost above its Stop 2 floor, modeled from the bench:
    the awake time in model-v2-stop2.txt (µA), and the radio window
    each report holds in Sleep (µAs), from main.rs's WINDOW."""
    c = currents()
    avg = one(r"MCU average \(what JP6 would read\): ([\d.]+) uA",
              read(OUTS, "model-v2-stop2.txt"), float)
    awake = avg - c["stop2_rtc"]
    main = read(P3, "firmware", "cairn-kernel", "src", "main.rs")
    window_s = one(r"WINDOW: Duration = Duration::from_millis\((\d+)\)",
                   main, int) / 1000
    window = window_s * (c["sleep16"] - c["stop2_rtc"])
    return awake, window


def budget():
    c = currents()
    awake, window = mcu()
    steady = sum(c[k] for k in ("stop2_rtc", "supercap_leak", "vbat_divider",
                                "accel", "sht40", "regulator")) + awake
    five_years = CELL_MAH * 1000 / (5 * YEAR_H)
    day = 86400.0
    report = c["report"] + window  # the modem, and the MCU listening
    with_fix = (report + c["gps_cold_fix"]) / day  # µA per daily report
    no_fix = report / day
    return c, steady, five_years, with_fix, no_fix


def chart_axes(x0, y0, pw, ph, xs, ys, xlab, ylab, xfmt=str, yfmt=str):
    b = ""
    for v, y in ys:
        b += L(x0, y, x0 + pw, y, stroke=GRID, sw=1)
        b += T(x0 - 8, y + 4, yfmt(v), 11, "end", fill=INK2)
    for v, x in xs:
        b += T(x, y0 + ph + 18, xfmt(v), 11, "middle", fill=INK2)
    b += L(x0, y0 + ph, x0 + pw, y0 + ph, sw=1.2)
    b += T(x0 + pw / 2, y0 + ph + 40, xlab, 11.5, "middle", fill=INK2)
    b += T(x0 - 52, y0 + ph / 2, ylab, 11.5, "middle", fill=INK2).replace(
        "<text", f'<text transform="rotate(-90 {x0 - 52} {y0 + ph / 2})"')
    return b


def fig_reports():
    c, steady, five, per, _ = budget()
    left = five - steady
    floor = c["psm_floor"]
    W, H, x0, y0, pw, ph = 760, 380, 90, 24, 600, 260
    nmax, ymax = 12, 110
    sx = lambda n: x0 + (n - 0.5) * pw / nmax
    sy = lambda v: y0 + ph - v * ph / ymax
    b = chart_axes(x0, y0, pw, ph, [(n, sx(n)) for n in range(1, 13)],
                   [(v, sy(v)) for v in range(0, ymax + 1, 20)],
                   "reports a day, each with a cold GPS fix",
                   "modem and GPS, average (µA)")
    b += L(x0, sy(left), x0 + pw, sy(left), sw=1.4, dash=True)
    b += T(x0 + pw - 4, sy(left) - 6, f"{left:.1f} µA left for the modem "
           "and GPS", 11.5, "end")
    for n in range(1, nmax + 1):
        v = floor + n * per
        fits = v <= left
        b += f'<circle cx="{sx(n):.1f}" cy="{sy(v):.1f}" r="5" '
        b += f'fill="{INK if fits else "#fff"}" stroke="{INK}" '
        b += 'stroke-width="1.6"/>\n'
        if n == 4:
            b += T(sx(n) + 10, sy(v) + 18, f"{n} a day: {v:.1f} µA", 11.5,
                   weight="bold")
        if n == 5:
            b += T(sx(n) - 10, sy(v) - 12, f"{n} a day: {v:.1f} µA", 11.5,
                   "end", weight="bold")
    b += T(x0, H - 30, f"Calculated from datasheets, not measured. The cell's "
           f"{CELL_MAH / 1000:.2f} Ah over five years is {five:.1f} µA; "
           f"steady draws and the MCU take {steady:.1f} µA.", 11,
           fill=INK2)
    b += T(x0, H - 14, f"Each report from PSM plus a cold fix is "
           f"{per:.2f} µA for one a day, on top of the modem's "
           f"{floor:.2f} µA PSM floor.", 11, fill=INK2)
    save("fig-16-9-reports", W, H, b)


def fig_lifetime():
    c, steady, five, per_fix, per_none = budget()
    base = steady + c["psm_floor"] + per_none  # one daily, no fix
    W, H, x0, y0, pw, ph = 760, 380, 90, 24, 600, 260
    ymax = 12
    sx = lambda h: x0 + h * pw / 24
    sy = lambda yr: y0 + ph - yr * ph / ymax
    years = lambda ua: CELL_MAH * 1000 / ua / YEAR_H
    b = chart_axes(x0, y0, pw, ph, [(h, sx(h)) for h in range(0, 25, 4)],
                   [(v, sy(v)) for v in range(0, ymax + 1, 2)],
                   "hours moving a day (one report an hour while moving)",
                   "lifetime (years)")
    b += L(x0, sy(5), x0 + pw, sy(5), sw=1.2, stroke=INK2)
    b += T(x0 + pw - 4, sy(5) - 6, "five years", 11.5, "end", fill=INK2)
    for per, dash, label in ((per_fix, False, "a cold fix each report"),
                             (per_none, True, "no fix")):
        pts = [(h / 4, years(base + h / 4 * per)) for h in range(0, 97)]
        d = "M" + " L".join(f"{sx(h):.1f},{sy(min(y, ymax)):.1f}"
                            for h, y in pts)
        b += path(d, sw=2, dash=dash)
        h5 = (CELL_MAH * 1000 / (5 * YEAR_H) - base) / per
        b += f'<circle cx="{sx(h5):.1f}" cy="{sy(5):.1f}" r="4.5" '
        b += f'fill="{INK}"/>\n'
        if dash:  # above the dashed line, right of the point
            b += T(sx(h5) + 8, sy(5) - 10, f"{h5:.1f} h", 11.5,
                   weight="bold")
        else:     # under the solid line, left of the point
            b += T(sx(h5) - 8, sy(5) + 20, f"{h5:.1f} h", 11.5, "end",
                   weight="bold")
        b += T(sx(24) - 4, sy(pts[-1][1]) - 8, label, 11.5, "end")
    b += T(sx(0) + 8, sy(years(base)) + 4, f"{years(base):.1f} years at "
           "rest", 11.5)
    b += T(x0, H - 30, "Calculated from datasheets, not measured. One report "
           "a day at rest, without a fix; the MCU as modeled on "
           "the bench.", 11, fill=INK2)
    b += T(x0, H - 14, "Self-discharge, cold, and the 10-minute readings are "
           f"not counted. Cell: {CELL_MAH / 1000:.2f} Ah.", 11, fill=INK2)
    save("fig-16-10-lifetime", W, H, b)


# --- H6 ----------------------------------------------------------------------

def fig_mpu():
    dregion = one(r"DREGION = 0x([0-9a-f]+)", read(OUTS, "mpu-type.txt"),
                  lambda v: int(v, 16))
    used = len(regions())
    fence = read(P3, "firmware", "cairn-kernel", "src", "fence.rs")
    smallest = one(r"r\.size >= (\d+)", fence, int)
    W = 760
    b = T(30, 26, "An MMU: a page table per task", 14, weight="bold")
    vx, px, y0 = 40, 250, 46
    for i in range(5):
        b += R(vx, y0 + i * 30, 110, 24, fill=PALE)
        b += T(vx + 55, y0 + i * 30 + 16, f"page {i}", 11, "middle")
    b += R(px, y0, 110, 24 * 6 + 6, fill="#fff")
    for i, j in enumerate([3, 0, 5, 1, 4]):
        b += R(px + 6, y0 + 4 + j * 24, 98, 18, fill=LIGHT)
        b += path(f"M{vx + 110},{y0 + i * 30 + 12} C{vx + 160},"
                  f"{y0 + i * 30 + 12} {px - 50},{y0 + 13 + j * 24} "
                  f"{px + 6},{y0 + 13 + j * 24}", arrow=True, sw=1)
    b += T(vx + 55, y0 + 166, "virtual", 11, "middle", fill=INK2)
    b += T(px + 55, y0 + 166, "physical", 11, "middle", fill=INK2)
    b += T(30, y0 + 192, "Every address is translated, and each", 11.5)
    b += T(30, y0 + 208, "task can see only its own pages.", 11.5)

    x1 = 420
    b += T(x1, 26, f"The MPU: {dregion} regions, no translation", 14,
           weight="bold")
    b += R(x1 + 40, y0, 40, 24 * 6 + 6, fill="#fff")
    b += T(x1 + 60, y0 + 166, "physical", 11, "middle", fill=INK2)
    spans = [(4, 40), (48, 22), (74, 10), (88, 10), (102, 30), (136, 8)]
    for i, (o, h) in enumerate(spans[:used]):
        b += R(x1 + 44, y0 + o, 32, h, fill=LIGHT if i % 2 else MID)
        b += L(x1 + 80, y0 + o + h / 2, x1 + 100, y0 + o + h / 2, sw=0.8)
        b += T(x1 + 104, y0 + o + h / 2 + 4, f"region {i}", 10.5)
    b += T(x1 + 170, y0 + 50, f"{used} of {dregion} used by", 11.5)
    b += T(x1 + 170, y0 + 66, "cairn-kernel, one per", 11.5)
    b += T(x1 + 170, y0 + 82, "V1 module", 11.5)
    b += T(x1, y0 + 192, "Addresses are physical. A region is a power of",
           11.5)
    b += T(x1, y0 + 208, f"two, {smallest} bytes or more, at a multiple of "
           "its size.", 11.5)
    save("fig-16-11-mpu", W, y0 + 222, b)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    for f in (fig_overrun, fig_brick, fig_regions, fig_doors, fig_unwind,
              fig_breaker, fig_isolation, fig_loop, fig_reports,
              fig_lifetime, fig_mpu):
        f()
