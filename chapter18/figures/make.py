"""Figures for Chapter 18. Every number is read from the repository, never
typed: the per-edge timings in chapter18/outputs/, which edges.py wrote
from the logic analyzer's captures (24 MHz, 41.7 ns a sample).

fig-18-1-latency   H2  PA8's edge to the handler's marker, three builds
fig-18-2-record    H3  panic to record to reset to the 0xCB report; sizes
                       from panic.rs, memory.x and report.rs, the report
                       line from panic-report-frame.txt

usage: python3 make.py [out dir]   (default: this folder)
needs: rsvg-convert or resvg (`cargo install resvg`)
"""
import os, re, shutil, statistics, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
# The book repo keeps the captures in chapter18/outputs/; the companion
# repo keeps them in outputs/.
OUTS = os.path.join(ROOT, "chapter18", "outputs")
OUTS = OUTS if os.path.isdir(OUTS) else os.path.join(ROOT, "outputs")
# The firmware: part 3/firmware here, firmware/ in the companion repo.
FIRM = os.path.join(ROOT, "part 3", "firmware")
FIRM = FIRM if os.path.isdir(FIRM) else os.path.join(ROOT, "firmware")
OUT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else HERE

INK, INK2, MID, LIGHT, PALE, GRID = (
    "#222", "#52514e", "#8a8a86", "#c9c8c4", "#ecebe8", "#d9d9d6")
HEAD = ('<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
        'viewBox="0 0 {w} {h}" font-family="Arial, Helvetica, sans-serif">\n'
        '<defs><marker id="a" viewBox="0 0 10 10" refX="9" refY="5" '
        'markerWidth="7" markerHeight="7" orient="auto-start-reverse">'
        '<path d="M0,0 L10,5 L0,10 z" fill="#222"/></marker></defs>\n'
        '<rect width="{w}" height="{h}" fill="#fff"/>\n')


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def T(x, y, s, size=12, anchor="start", weight=None, fill=INK, mono=False):
    a = f' font-weight="{weight}"' if weight else ""
    a += ' font-family="Menlo, monospace"' if mono else ""
    return (f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" '
            f'text-anchor="{anchor}" fill="{fill}"{a}>{esc(s)}</text>\n')


def R(x, y, w, h, fill="#fff", stroke="none", sw=1):
    return (f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" '
            f'fill="{fill}" stroke="{stroke}" stroke-width="{sw}"/>\n')


def L(x1, y1, x2, y2, stroke=INK, sw=1.2, dash=False, arrow=False):
    d = ' stroke-dasharray="3 3"' if dash else ""
    m = ' marker-end="url(#a)" marker-start="url(#a)"' if arrow else ""
    return (f'<line x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}" '
            f'stroke="{stroke}" stroke-width="{sw}"{d}{m}/>\n')


def P(pts, stroke=INK, sw=1.8):
    d = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)
    return (f'<polyline points="{d}" fill="none" stroke="{stroke}" '
            f'stroke-width="{sw}" stroke-linejoin="miter"/>\n')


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


def edges(build):
    """(rise, fall) in ns after each PA8 edge, from edges-<build>.txt."""
    rows = []
    for line in open(os.path.join(OUTS, f"edges-{build}.txt")):
        rise, fall = map(float, line.split())
        rows.append((rise, fall))
    return rows


def ns(v):
    return f"{round(v):,} ns"


# --- fig-18-1-latency ----------------------------------------------------

def fig_latency():
    builds = [("volatile", "volatile (V1)"),
              ("critical", "critical section"),
              ("atomic", "atomic")]
    W, X0, X1 = 660, 150, 630
    T0, T1 = -0.5, 5.5                       # microseconds shown
    sx = lambda us: X0 + (us - T0) / (T1 - T0) * (X1 - X0)
    ROW, TOP = 112, 34
    H = TOP + ROW * len(builds) + 44
    b = ""
    b += T(X0, 20, "Aligned on PA8's rising edge. Grey: the spread of "
           "the marker's edges, earliest to latest.",
           11, fill=INK2)
    # grid, one line a microsecond
    for us in range(0, 6):
        x = sx(us)
        b += L(x, TOP, x, TOP + ROW * len(builds), GRID, 1)
        b += T(x, H - 26, f"{us}", 11, "middle", fill=INK2)
    b += T((X0 + X1) / 2, H - 8, "microseconds after PA8's edge",
           11, "middle", fill=INK2)

    for i, (key, label) in enumerate(builds):
        rows = edges(key)
        rise = [r for r, _ in rows]
        fall = [f for _, f in rows]
        y = TOP + i * ROW
        b += T(14, y + 20, label, 13, weight="bold")
        b += T(14, y + 37, f"{len(rows):,} edges", 11, fill=INK2)
        # PA8: low, then high from 0 for the rest of the window
        ya, ya_hi = y + 30, y + 12
        b += T(X0 - 8, ya - 4, "PA8", 11, "end", fill=INK2, mono=True)
        b += P([(sx(T0), ya), (sx(0), ya), (sx(0), ya_hi), (sx(T1), ya_hi)])
        # PB5: the marker. Bands from earliest to latest edge.
        yb, yb_hi = y + 70, y + 50
        r_lo, r_md, r_hi = min(rise), statistics.median(rise), max(rise)
        f_lo, f_md, f_hi = min(fall), statistics.median(fall), max(fall)
        for lo, hi in ((r_lo, r_hi), (f_lo, f_hi)):
            x = sx(lo / 1000)
            b += R(x - 1, yb_hi - 3, max(sx(hi / 1000) - x, 0) + 2, 26,
                   LIGHT)
        b += T(X0 - 8, yb - 4, "PB5", 11, "end", fill=INK2, mono=True)
        b += P([(sx(T0), yb), (sx(r_md / 1000), yb),
                (sx(r_md / 1000), yb_hi), (sx(f_md / 1000), yb_hi),
                (sx(f_md / 1000), yb), (sx(T1), yb)])
        # the latency, edge to marker
        ym = y + 88
        b += L(sx(0), ym, sx(r_md / 1000), ym, INK, 1, arrow=True)
        b += L(sx(0), ya, sx(0), ym + 4, MID, 0.8, dash=True)
        b += L(sx(r_md / 1000), yb, sx(r_md / 1000), ym + 4, MID, 0.8,
               dash=True)
        txt = (f"median {ns(r_md)}, worst {ns(r_hi)}")
        b += T(sx(r_hi / 1000) + 10, ym + 4, txt, 11)
    save("fig-18-1-latency", W, H, b)


# --- fig-18-2-record -----------------------------------------------------

def read(*parts):
    return open(os.path.join(FIRM, *parts)).read()


def record_size():
    """Bytes in panic.rs's repr(C) Raw, from its fields and consts."""
    src = read("cairn-kernel", "src", "panic.rs")
    consts = {k: int(v) for k, v in
              re.findall(r"const (\w+): usize = (\d+);", src)}
    body = re.search(r"struct Raw \{(.*?)\n\}", src, re.S).group(1)
    size = {"u8": 1, "u16": 2, "u32": 4}
    off = align = 0
    for ty in re.findall(r"\w+: ([^,]+),", body):
        m = re.match(r"\[u8; (\w+)\]", ty)
        n, a = ((consts[m.group(1)], 1) if m else (size[ty], size[ty]))
        off = -(-off // a) * a + n
        align = max(align, a)
    return -(-off // align) * align


def panic_region():
    """(origin, length) of memory.x's PANIC region."""
    m = re.search(r"PANIC : ORIGIN = (0x[0-9A-Fa-f]+), LENGTH = (\d+)",
                  read("cairn-kernel", "memory.x"))
    return m.group(1), int(m.group(2))


def report_layout():
    """[(offset, field)] from the table in cairn-wire's report.rs."""
    rows = re.findall(r"^//! \| (\d+) \| (.+?) \| .+? \|$",
                      read("cairn-wire", "src", "report.rs"), re.M)
    return [(int(o), f) for o, f in rows]


def box(x, y, w, h, lines, fill="#fff"):
    b = R(x, y, w, h, fill, INK, 1)
    for i, (s, mono) in enumerate(lines):
        b += T(x + 10, y + 19 + i * 16, s, 12 if i == 0 else 11,
               weight="bold" if i == 0 else None,
               fill=INK if i == 0 else INK2, mono=mono)
    return b


def fig_record():
    raw = record_size()
    origin, length = panic_region()
    layout = report_layout()
    frame_len = 32
    line = next(l for l in open(os.path.join(OUTS, "panic-report-frame.txt"))
                if l.startswith("report "))
    line = line.strip()
    W, H = 660, 446
    b = ""
    b += T(20, 22, "Before the reset", 13, weight="bold")
    bw, bh, y1 = 190, 84, 34
    xs = [20, 235, 450]
    b += box(xs[0], y1, bw, bh, [
        ("A panic, or a HardFault", False),
        ("#[panic_handler]", True),
        ("#[exception] HardFault", True),
        ("interrupts off", False)])
    b += box(xs[1], y1, bw, bh, [
        ("record()", True),
        (f"{raw} bytes into PANIC,", False),
        (f"{length} B at {origin}", False),
        ("startup never zeroes it", False)], PALE)
    b += box(xs[2], y1, bw, bh, [
        ("SCB::sys_reset()", True),
        ("the core restarts;", False),
        ("RAM keeps the record", False)])
    for a, c in ((xs[0] + bw, xs[1]), (xs[1] + bw, xs[2])):
        b += (f'<line x1="{a + 2}" y1="{y1 + bh / 2}" x2="{c - 3}" '
              f'y2="{y1 + bh / 2}" stroke="{INK}" stroke-width="1.2" '
              f'marker-end="url(#a)"/>\n')
    y2 = 172
    b += T(20, y2 - 12, "After the reset", 13, weight="bold")
    # from sys_reset down and back to the start of the second row
    xm = xs[2] + bw / 2
    yb = y1 + bh
    b += (f'<polyline points="{xm},{yb + 2} {xm},{yb + 18} '
          f'{xs[0] + bw / 2},{yb + 18} {xs[0] + bw / 2},{y2 - 3}" '
          f'fill="none" stroke="{INK}" stroke-width="1.2" '
          f'marker-end="url(#a)"/>\n')
    b += box(xs[0], y2, bw, bh, [
        ("panic::take()", True),
        ("magic and check good:", False),
        ("a record, not power-up", False),
        ("RAM; then cleared", False)])
    b += box(xs[1], y2, bw, bh, [
        ("The defmt log", False),
        ("last reset: ...", True),
        ("file, line, message", False),
        ("or the HardFault's pc", False)])
    b += box(xs[2], y2, bw, bh, [
        ("board::radio_send", True),
        (f"one {frame_len}-byte frame,", False),
        ("magic 0xCB, once", False),
        ("per reset", False)], PALE)
    for a, c in ((xs[0] + bw, xs[1]), (xs[1] + bw, xs[2])):
        b += (f'<line x1="{a + 2}" y1="{y2 + bh / 2}" x2="{c - 3}" '
              f'y2="{y2 + bh / 2}" stroke="{INK}" stroke-width="1.2" '
              f'marker-end="url(#a)"/>\n')
    # the frame, byte by byte
    y3, x0, x1 = 316, 20, 640
    sx = lambda o: x0 + o / frame_len * (x1 - x0)
    short = {"magic": "CB", "version": "ver", "device id": "device id",
             "kind": "kind", "panics in a row": "in a row",
             "line": "line", "PC": "pc", "the file path": "file, last 16 B",
             "CRC-16": "CRC"}
    b += T(x0, y3 - 10, f"The report frame, {frame_len} bytes", 12,
           weight="bold")
    ends = [o for o, _ in layout[1:]] + [frame_len]
    names = [next(v for k, v in short.items() if f.startswith(k))
             for _, f in layout]
    narrow = [(sx(e) - sx(o)) <= 7 * len(nm)
              for (o, _), e, nm in zip(layout, ends, names)]
    for i, ((o, field), e) in enumerate(zip(layout, ends)):
        name = names[i]
        fill = PALE if name in ("kind", "line", "pc", "file, last 16 B") \
            else "#fff"
        b += R(sx(o), y3, sx(e) - sx(o), 30, fill, INK, 1)
        mid = (sx(o) + sx(e)) / 2
        if not narrow[i]:
            b += T(mid, y3 + 19, name, 11, "middle")
        else:  # too narrow: the name goes under, on a leader, and
            # away from a narrow neighbour's
            nb_l = i > 0 and narrow[i - 1]
            nb_r = i + 1 < len(narrow) and narrow[i + 1]
            anchor = "end" if nb_r else "start" if nb_l else "middle"
            dx = {"end": 3, "start": -3, "middle": 0}[anchor]
            b += L(mid, y3 + 30, mid, y3 + 52, MID, 0.8)
            b += T(mid + dx, y3 + 63, name, 11, anchor)
        b += T(sx(o) + 2, y3 + 43, str(o), 9, fill=INK2)
    b += T(sx(frame_len), y3 + 43, str(frame_len), 9, "end", fill=INK2)
    b += T(x0, H - 30, "$ cairn-gateway frames $PORT 65", 10, fill=INK2,
           mono=True)
    b += T(x0, H - 14, line, 10, mono=True)
    save("fig-18-2-record", W, H, b)


def main():
    os.makedirs(OUT, exist_ok=True)
    fig_latency()
    fig_record()


if __name__ == "__main__":
    main()
