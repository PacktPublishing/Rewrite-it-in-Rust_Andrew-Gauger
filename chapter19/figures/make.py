"""Figures for Chapter 19. What can be read from the repository is
read, never typed: the regions and their sizes from fence.rs, the
calls into C from the kernel's `call_c` lines, and the calls back from
V1's own .c files, matched against the kernel's #[no_mangle] exports.
The boxes' places are typed.

fig-19-1-calls   H2  the call graph at ch19-port: which way each edge
                     crosses, and the regions left around the C

usage: python3 make.py [out dir]   (default: this folder)
needs: rsvg-convert or resvg (`cargo install resvg`)
"""
import os, re, shutil, subprocess, sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
# part 3/firmware and part 3/v1 here; firmware/ and v1/ in the
# companion repo.
FIRM = os.path.join(ROOT, "part 3", "firmware")
FIRM = FIRM if os.path.isdir(FIRM) else os.path.join(ROOT, "firmware")
V1 = os.path.join(os.path.dirname(FIRM), "v1", "src")
KSRC = os.path.join(FIRM, "cairn-kernel", "src")
OUT = os.path.abspath(sys.argv[1]) if len(sys.argv) > 1 else HERE

INK, INK2, MID, LIGHT, PALE = (
    "#222", "#52514e", "#8a8a86", "#c9c8c4", "#ecebe8")
HEAD = ('<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
        'viewBox="0 0 {w} {h}" font-family="Arial, Helvetica, sans-serif">\n'
        '<defs>'
        '<marker id="a" viewBox="0 0 10 10" refX="9" refY="5" '
        'markerWidth="7" markerHeight="7" orient="auto">'
        '<path d="M0,0 L10,5 L0,10 z" fill="#222"/></marker>'
        '<marker id="g" viewBox="0 0 10 10" refX="9" refY="5" '
        'markerWidth="7" markerHeight="7" orient="auto">'
        '<path d="M0,0 L10,5 L0,10 z" fill="#8a8a86"/></marker>'
        '</defs>\n'
        '<rect width="{w}" height="{h}" fill="#fff"/>\n')


def esc(s):
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def T(x, y, s, size=12, anchor="start", weight=None, fill=INK, mono=False):
    a = f' font-weight="{weight}"' if weight else ""
    a += ' font-family="Menlo, monospace"' if mono else ""
    return (f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" '
            f'text-anchor="{anchor}" fill="{fill}"{a}>{esc(s)}</text>\n')


def R(x, y, w, h, fill="#fff", stroke=INK, sw=1.2, dash=False):
    d = ' stroke-dasharray="5 4"' if dash else ""
    return (f'<rect x="{x:.1f}" y="{y:.1f}" width="{w:.1f}" height="{h:.1f}" '
            f'fill="{fill}" stroke="{stroke}" stroke-width="{sw}"{d}/>\n')


def path(pts, kind):
    """An edge through `pts`: "c" Rust into C, "back" C into Rust,
    "rust" Rust to Rust, "cc" C to C."""
    d = " ".join(f"{x:.1f},{y:.1f}" for x, y in pts)
    style = {
        "c": f'stroke="{INK}" stroke-width="1.8" marker-end="url(#a)"',
        "back": (f'stroke="{INK}" stroke-width="1.4" '
                 'stroke-dasharray="5 3" marker-end="url(#a)"'),
        "rust": f'stroke="{MID}" stroke-width="1.1" marker-end="url(#g)"',
        "cc": f'stroke="{INK2}" stroke-width="1.2" marker-end="url(#a)"',
    }[kind]
    return f'<polyline points="{d}" fill="none" {style}/>\n'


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


def read(*p):
    return open(os.path.join(*p)).read()


def regions():
    """[(name, size)] in fence.rs's REGIONS order."""
    src = read(KSRC, "fence.rs")
    rx = r'name:\s*"(\w+)",\s*base:\s*0x[0-9A-Fa-f_]+,\s*size:\s*(\d+)'
    return [(n, int(s)) for n, s in re.findall(rx, src)]


def calls_into_c():
    """{v1 function: True} for every `call_c(.., v1::f)` in the kernel,
    and the kernel functions that `call_c` runs and that call v1::."""
    src = "".join(read(KSRC, f) for f in os.listdir(KSRC)
                  if f.endswith(".rs"))
    direct = set(re.findall(r"call_c\([^;]*?v1::(\w+)\)", src, re.S))
    # read_power: a Rust fn call_c runs in power's fence, calling v1::
    shims = re.findall(r"call_c\([^;]*?,\s*(\w+)\)", src, re.S)
    via = {}
    for s in set(shims) - {"v1"}:
        m = re.search(rf"fn {s}\(\)\s*\{{(.*?)\n\}}", src, re.S)
        if m:
            via[s] = sorted(set(re.findall(r"v1::(\w+)", m.group(1))))
    return direct, via


def calls_back():
    """{c file: [kernel exports it calls]}: the kernel's #[no_mangle]
    functions, found by name in V1's radio.c, power.c and ota.c."""
    src = "".join(read(KSRC, f) for f in os.listdir(KSRC)
                  if f.endswith(".rs"))
    exports = re.findall(
        r"#\[unsafe\(no_mangle\)\]\s*(?:pub(?:\(crate\))?\s+)?(?:unsafe\s+)?"
        r'(?:extern "C"\s+)?fn (\w+)', src)
    out = {}
    for c in ("radio.c", "power.c", "ota.c"):
        body = read(V1, c)
        # tl_event is the timeline build's hook (idle.rs), not V1's.
        out[c] = [e for e in exports if e != "tl_event"
                  and re.search(rf"\b{e}\s*\(", body)]
    return out


def fig_calls():
    regs = dict(regions())
    direct, via = calls_into_c()
    back = calls_back()
    for f in ("radio_poll", "power_poll", "USART2_IRQHandler"):
        assert f in direct, f"no call_c for {f}"
    assert "read_power" in via, "read_power no longer runs in a fence"

    W, bw, bh = 840, 176, 34
    xa, xb, xd = 20, 330, 604
    b = ""
    b += T(xa, 30, "The kernel (Rust)", 14, weight="bold")
    b += T(xb, 30, "Ported to Rust, and V1's C", 14, weight="bold")

    def box(x, y, name, note=None, mono=True):
        s = R(x, y, bw, bh)
        if note:
            s += T(x + 10, y + 15, name, 12, mono=mono)
            s += T(x + 10, y + 28, note, 10, fill=INK2)
        else:
            s += T(x + 10, y + 21, name, 12, mono=mono)
        return s

    # The sensor path, all Rust: the kernel's entry points on the
    # left, the ports beside them.
    A = {"EXTI9_5": 60, "UART4": 110, "sensor": 160,
         "power": 370, "radio": 430, "USART2": 490}
    b += box(xa, A["EXTI9_5"], "EXTI9_5", "interrupt")
    b += box(xa, A["UART4"], "UART4", "interrupt")
    b += box(xa, A["sensor"], "sensor task", "app.rs", mono=False)
    b += box(xa, A["power"], "power task", mono=False)
    b += box(xa, A["radio"], "radio task", mono=False)
    b += box(xa, A["USART2"], "USART2", "interrupt")
    B = {"sample": 60, "nmea": 110, "sht40": 160, "accel": 210,
         "log": 260}
    b += box(xb, B["sample"], "cairn-sample")
    b += box(xb, B["nmea"], "cairn-nmea")
    b += box(xb, B["sht40"], "cairn-sht40")
    b += box(xb, B["accel"], "cairn-accel", "ST's iis2dlpc-rs")
    b += box(xb, B["log"], "cairn-log", "the readings in flash")

    # The C left, each module in its region, under the ports.
    C = {"power": 370, "radio": 430, "ota": 510}
    total = sum(regs.values())
    fx, fy, fw, fh = xb - 12, 334, bw + 24, 244
    b += R(fx, fy, fw, fh, fill=PALE, stroke=INK2, sw=1.2, dash=True)
    b += T(fx + 8, fy + fh - 10,
           f"MPU: {len(regs)} regions, {total} bytes", 11, fill=INK2)
    for m in ("power", "radio", "ota"):
        b += box(xb, C[m], f"{m}.c", f"region {regs[m]} B")

    # What C calls back, beside the C.
    D = {"wire": 430, "board": 510}
    b += box(xd, D["wire"], "cairn-wire", "frame_pack, the 32 bytes")
    b += box(xd, D["board"], "board.rs", "the kernel's board.h")

    mid = lambda y: y + bh / 2
    ra, lb, rb = xa + bw, xb, xb + bw

    # Rust to Rust: no fence.
    b += path([(ra, mid(A["EXTI9_5"])), (lb, mid(B["sample"]))], "rust")
    b += path([(ra, mid(A["UART4"])), (lb, mid(B["nmea"]))], "rust")
    for k in ("sample", "nmea", "sht40", "accel", "log"):
        b += path([(ra, mid(A["sensor"])), (lb, mid(B[k]) + 4)], "rust")

    # Rust into C, through call_c.
    def into(m_from, y_to, label):
        y = mid(A[m_from])
        s = path([(ra, y), (lb, y_to)], "c")
        if m_from == "USART2":  # under its slanted line
            s += T(ra + 6, y + 18, label, 10, mono=True)
        else:
            s += T((ra + lb) / 2, y - 6, label, 10, anchor="middle",
                   mono=True)
        return s
    b += into("power", mid(C["power"]), "power_poll")
    b += into("radio", mid(C["radio"]), "radio_poll")
    b += into("USART2", C["radio"] + bh - 6, "USART2_IRQHandler")
    # The sensor task reads the battery: read_power runs in power's
    # fence and calls power.c. Down the gap between the columns.
    gx = ra + 24
    batt = ", ".join(f.replace("power_", "") for f in via["read_power"])
    top = fy - 14
    b += path([(ra, mid(A["sensor"]) + 10), (gx, mid(A["sensor"]) + 10),
               (gx, top), (lb + 30, top), (lb + 30, C["power"])], "c")
    b += T(gx + 6, top - 6, f"read_power: {batt}", 10, mono=True)

    # C into C, inside the fence: radio_poll calls ota_handle.
    assert re.search(r"\bota_handle\s*\(", read(V1, "radio.c"))
    ox = xb + 40
    b += path([(ox, C["radio"] + bh), (ox, C["ota"])], "cc")
    b += T(ox + 8, C["ota"] - 12, "ota_handle", 10, mono=True)

    # C back into Rust: the symbols V1 names.
    rr = back["radio.c"]
    assert "frame_pack" in rr and "ringlog_pop" in rr
    b += path([(rb, mid(C["radio"])), (xd, mid(D["wire"]))], "back")
    vx = rb + 40
    b += path([(rb, C["radio"] + 6), (vx, C["radio"] + 6),
               (vx, mid(B["log"])), (rb, mid(B["log"]))], "back")
    b += T(vx + 6, mid(B["log"]) + 4, "ringlog_pop", 10, mono=True)
    rest = {c: [e for e in back[c] if e not in ("frame_pack",
                                                 "ringlog_pop")]
            for c in back}
    flash = [e for e in rest["ota.c"] if e.startswith("flash_")]
    hx = xd - 30
    # power.c and radio.c down a shared gutter, ota.c straight across.
    b += path([(rb, C["power"] + bh - 6), (hx, C["power"] + bh - 6),
               (hx, D["board"] + 8), (xd, D["board"] + 8)], "back")
    b += path([(rb, C["radio"] + bh - 4), (hx - 10, C["radio"] + bh - 4),
               (hx - 10, D["board"] + 16), (xd, D["board"] + 16)],
              "back")
    b += path([(rb, mid(C["ota"]) + 6), (xd, D["board"] + bh - 6)],
              "back")
    b += T(xd, D["board"] + bh + 16, "power.c: " +
           ", ".join(rest["power.c"]), 10, mono=True)
    b += T(xd, D["board"] + bh + 30, "radio.c: " +
           ", ".join(rest["radio.c"]), 10, mono=True)
    b += T(xd, D["board"] + bh + 44, f"ota.c: {len(flash)} flash_*",
           10, mono=True)

    # Legend.
    y = 648
    b += path([(xa, y), (xa + 44, y)], "c")
    b += T(xa + 54, y + 4, "Rust calls C: call_c opens the module's "
           "region", 12)
    b += path([(xa, y + 24), (xa + 44, y + 24)], "back")
    b += T(xa + 54, y + 28, "C calls Rust, by a name its own source "
           "uses", 12)
    b += path([(xa, y + 48), (xa + 44, y + 48)], "rust")
    b += T(xa + 54, y + 52, "Rust calls Rust: no fence, the compiler "
           "checks it", 12)
    save("fig-19-1-calls", W, y + 72, b)


if __name__ == "__main__":
    fig_calls()
