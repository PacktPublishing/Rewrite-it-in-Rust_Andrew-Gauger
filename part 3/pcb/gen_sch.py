"""Write cairn.kicad_sym, cairn-sensor.kicad_sch, and the project files
from design.py.

The schematic uses net labels on short stubs rather than drawn wires: one
label per connected pin, a no-connect flag on every unused pin, and a
PWR_FLAG on any power net nothing else drives. KiCad's ERC then checks it.

usage: python3 gen_sch.py
"""
import json, math, os, uuid as _uuid

from design import PARTS, NETCLASSES, NOBOM, ERC_ACCEPTED, source
from sexp import Sym, dump, find, first, symbol, pins

HERE = os.path.dirname(os.path.abspath(__file__))
NAME = "cairn-sensor"
NS = _uuid.UUID("6f1c2a52-58a5-4c1e-9d4e-c41e5e3a0b01")


def uid(*key):
    """Stable UUIDs, so regenerating doesn't churn the diff."""
    return str(_uuid.uuid5(NS, "/".join(map(str, key))))


S = Sym
PIN_AT = {}   # (ref, pin) -> (x, y) in mm, filled by write_schematic
FONT = [S("effects"), [S("font"), [S("size"), 1.27, 1.27]]]
HIDE = [S("effects"), [S("font"), [S("size"), 1.27, 1.27]], [S("hide"), S("yes")]]


# ---------------------------------------------------------------- symbols

def prop(name, value, x=0, y=0, hide=False):
    return [S("property"), name, value, [S("at"), x, y, 0], HIDE if hide else FONT]


def pin(kind, x, y, rot, name, number):
    return [S("pin"), S(kind), S("line"), [S("at"), x, y, rot], [S("length"), 2.54],
            [S("name"), name, FONT], [S("number"), str(number), FONT]]


def box_symbol(name, ref, value, fp, ds, desc, left, right, top=(), bottom=(), w=10.16):
    """A rectangle with pins: left/right lists of (number, name, kind)."""
    rows = max(len(left), len(right), 1)
    h = (rows + 1) * 2.54
    top_y = round(h / 2 / 2.54) * 2.54
    body = [S("symbol"), f"{name}_0_1",
            [S("rectangle"), [S("start"), -w / 2, top_y], [S("end"), w / 2, -top_y],
             [S("stroke"), [S("width"), 0.254], [S("type"), S("default")]],
             [S("fill"), [S("type"), S("background")]]]]
    unit = [S("symbol"), f"{name}_1_1"]
    for i, (n, nm, k) in enumerate(left):
        unit.append(pin(k, -w / 2 - 2.54, top_y - 2.54 * (i + 1), 0, nm, n))
    for i, (n, nm, k) in enumerate(right):
        unit.append(pin(k, w / 2 + 2.54, top_y - 2.54 * (i + 1), 180, nm, n))
    for i, (n, nm, k) in enumerate(top):
        unit.append(pin(k, -2.54 * (len(top) - 1) / 2 + 2.54 * i, top_y + 2.54, 270, nm, n))
    for i, (n, nm, k) in enumerate(bottom):
        unit.append(pin(k, -2.54 * (len(bottom) - 1) / 2 + 2.54 * i, -top_y - 2.54, 90, nm, n))
    return [S("symbol"), name, [S("pin_names"), [S("offset"), 1.016]],
            [S("exclude_from_sim"), S("no")], [S("in_bom"), S("yes")], [S("on_board"), S("yes")],
            prop("Reference", ref, 0, top_y + 5.08), prop("Value", value, 0, -top_y - 5.08),
            prop("Footprint", fp, hide=True), prop("Datasheet", ds, hide=True),
            prop("Description", desc, hide=True), body, unit]


LOCAL = [
    box_symbol("IIS2DLPC", "U", "IIS2DLPC", "Package_LGA:LGA-12_2x2mm_P0.5mm",
               "https://www.st.com/resource/en/datasheet/iis2dlpc.pdf",
               "3-axis industrial accelerometer, I2C/SPI, LGA-12 2x2 mm (DS12249 Table 2)",
               left=[(1, "SCL/SPC", "input"), (4, "SDA/SDI/SDO", "bidirectional"),
                     (2, "CS", "input"), (3, "SDO/SA0", "bidirectional"),
                     (5, "NC", "passive")],
               right=[(12, "INT1", "output"), (11, "INT2", "output")],
               top=[(9, "VDD", "power_in"), (10, "VDD_IO", "power_in")],
               bottom=[(6, "GND", "power_in"), (7, "RES", "passive"), (8, "GND", "passive")],
               w=15.24),
    box_symbol("TPS7A0230", "U", "TPS7A0230PDBVR", "Package_TO_SOT_SMD:SOT-23-5",
               "https://www.ti.com/lit/ds/symlink/tps7a02.pdf",
               "200 mA nanopower-IQ LDO, fixed 3.0 V, SOT-23-5 DBV (TPS7A02 Table 5-1)",
               left=[(1, "IN", "power_in"), (3, "EN", "input"), (4, "NC", "no_connect")],
               right=[(5, "OUT", "power_out")],
               bottom=[(2, "GND", "power_in")]),
]


def write_local_lib():
    lib = [S("kicad_symbol_lib"), [S("version"), 20241209], [S("generator"), "cairn_gen"],
           [S("generator_version"), "1.0"]] + LOCAL
    open(os.path.join(HERE, "cairn.kicad_sym"), "w").write(dump(lib) + "\n")


def lib_symbol(lib_id):
    libname, name = lib_id.split(":")
    if libname == "cairn":
        s = next(x for x in LOCAL if x[1] == name)
    else:
        s = symbol(libname, name)
    return s


# ---------------------------------------------------------------- schematic

GRID = 2.54


def snap(v):
    return round(v / GRID) * GRID


def extents(s):
    ps = pins(s)
    if not ps:
        return -5, -5, 5, 5
    xs = [p[2] for p in ps]; ys = [-p[3] for p in ps]
    return min(xs), min(ys), max(xs), max(ys)


def layout(refs):
    """Place symbols left to right in rows, by size."""
    order = sorted(refs, key=lambda r: (not r.startswith(("U", "J")),
                                        r[0], int("".join(c for c in r if c.isdigit()) or 0)))
    x, y, row_h, out = 30.0, 40.0, 0.0, {}
    for ref in order:
        s = lib_symbol(PARTS[ref][0])
        x0, y0, x1, y1 = extents(s)
        w = (x1 - x0) + 2 * 28   # room for labels both sides
        h = (y1 - y0) + 2 * 20
        if x + w > 800:
            x, y, row_h = 30.0, y + row_h, 0.0
        out[ref] = (snap(x - x0 + 28), snap(y - y0 + 20))
        x += w
        row_h = max(row_h, h)
    return out


def write_schematic():
    root = uid("root")
    used = {}
    for ref, (lib_id, *_rest) in PARTS.items():
        used[lib_id] = lib_symbol(lib_id)
    pos = layout(PARTS)

    # which nets need a PWR_FLAG: a power_in pin and no power_out pin
    drive = {}
    for ref, (lib_id, value, fp, nets) in PARTS.items():
        for n, nm, *_, kind, unit in pins(used[lib_id]):
            net = nets.get(n)
            if net:
                d = drive.setdefault(net, set())
                d.add(kind)
    flags = sorted(n for n, k in drive.items() if "power_in" in k and "power_out" not in k)
    flag_sym = symbol("power", "PWR_FLAG")
    used["power:PWR_FLAG"] = flag_sym

    lib_symbols = [S("lib_symbols")]
    for lib_id, s in sorted(used.items()):
        s = [s[0], lib_id] + s[2:]
        lib_symbols.append(s)

    items = []

    def place(ref, lib_id, value, fp, nets, x, y, s):
        sym_uuid = uid("sym", ref)
        inst = [S("symbol"), [S("lib_id"), lib_id], [S("at"), x, y, 0], [S("unit"), 1],
                [S("exclude_from_sim"), S("no")], [S("in_bom"), S("no") if ref.startswith("#") or ref in NOBOM else S("yes")],
                [S("on_board"), S("no") if ref.startswith("#") else S("yes")],
                [S("dnp"), S("no")], [S("uuid"), sym_uuid]]
        x0, y0, x1, y1 = extents(s)
        inst.append(prop("Reference", ref, x, y + y0 - 3.81, hide=ref.startswith("#")))
        inst.append(prop("Value", value, x, y + y1 + 3.81))
        inst.append(prop("Footprint", fp, x, y, hide=True))
        maker, mpn, lcsc, note = source(ref) if not ref.startswith("#") else ("", "", "", "")
        sheet = note.split(" ")[0] if ".pdf" in note else ""
        inst.append(prop("Datasheet", f"${{KIPRJMOD}}/../../datasheets/{sheet}" if sheet else "",
                         x, y, hide=True))
        if not ref.startswith("#"):
            inst.append(prop("Manufacturer", maker, x, y, hide=True))
            inst.append(prop("MPN", mpn, x, y, hide=True))
            inst.append(prop("LCSC", lcsc, x, y, hide=True))
            inst.append(prop("Rating", "" if sheet else note, x, y, hide=True))
        seen = {}
        for n, nm, px, py, rot, ln, kind, unit in pins(s):
            inst.append([S("pin"), n, [S("uuid"), uid("pin", ref, n)]])
            ex, ey = x + px, y - py
            PIN_AT[(ref, n)] = (ex, ey)
            key = (round(ex, 3), round(ey, 3))
            net = nets.get(n)
            if key in seen:
                assert seen[key] == net, f"{ref} pins stacked on different nets at {key}"
                continue
            seen[key] = net
            dx, dy = -math.cos(math.radians(rot)), math.sin(math.radians(rot))
            if net is None:
                if kind != "no_connect":
                    items.append([S("no_connect"), [S("at"), ex, ey], [S("uuid"), uid("nc", ref, n)]])
                continue
            lx, ly = ex + dx * GRID, ey + dy * GRID
            items.append([S("wire"), [S("pts"), [S("xy"), ex, ey], [S("xy"), lx, ly]],
                          [S("stroke"), [S("width"), 0], [S("type"), S("default")]],
                          [S("uuid"), uid("w", ref, n)]])
            ang = {(1, 0): 0, (-1, 0): 180, (0, -1): 90, (0, 1): 270}[(round(dx), round(dy))]
            just = [S("justify"), S("left" if ang in (0, 90) else "right"), S("bottom")]
            items.append([S("label"), net, [S("at"), lx, ly, ang],
                          [S("effects"), [S("font"), [S("size"), 1.27, 1.27]], just],
                          [S("uuid"), uid("l", ref, n)]])
        inst.append([S("instances"), [S("project"), NAME,
                                      [S("path"), f"/{root}", [S("reference"), ref], [S("unit"), 1]]]])
        items.append(inst)

    for ref, (lib_id, value, fp, nets) in PARTS.items():
        x, y = pos[ref]
        place(ref, lib_id, value, fp, nets, x, y, used[lib_id])
    for i, net in enumerate(flags, 1):
        place(f"#FLG{i:02d}", "power:PWR_FLAG", "PWR_FLAG", "", {"1": net},
              snap(40 + 25 * i), snap(560), flag_sym)

    sch = [S("kicad_sch"), [S("version"), 20250114], [S("generator"), "eeschema"],
           [S("generator_version"), "10.0"], [S("uuid"), root], [S("paper"), "A1"],
           [S("title_block"), [S("title"), "Cairn Systems sensor, rev A"],
            [S("date"), "2026-12-01"], [S("rev"), "A"],
            [S("company"), "Rewrite It in Rust, Part III companion"],
            [S("comment"), 1, "Generated by gen_sch.py from design.py. Not production-validated."]],
           lib_symbols] + items + [
           [S("sheet_instances"), [S("path"), "/", [S("page"), "1"]]],
           [S("embedded_fonts"), S("no")]]
    open(os.path.join(HERE, f"{NAME}.kicad_sch"), "w").write(dump(sch) + "\n")
    return flags


def merge(old, new):
    """new's values over old's, key by key, keeping old's other keys."""
    for k, v in new.items():
        old[k] = merge(old[k], v) if isinstance(v, dict) and isinstance(old.get(k), dict) else v
    return old


def erc_exclusions():
    """KiCad 10's serialised ERC marker: check|x|y|main|aux|sheet|main
    sheet|aux sheet, positions in 100 nm units at the main pin."""
    root = f"/{uid('root')}"
    out = []
    for check, (r1, p1), (r2, p2), why in ERC_ACCEPTED:
        x, y = PIN_AT[(r1, p1)]
        key = "|".join([check, str(round(x * 10000)), str(round(y * 10000)),
                        uid("pin", r1, p1), uid("pin", r2, p2), root, root, root])
        out.append([key, why])
    return out


def write_project():
    classes = [{"name": "Default", "clearance": 0.15, "track_width": 0.15,
                "via_diameter": 0.45, "via_drill": 0.25,
                "diff_pair_width": 0.2, "diff_pair_gap": 0.25, "wire_width": 6, "bus_width": 12,
                "line_style": 0, "pcb_color": "rgba(0, 0, 0, 0.000)",
                "schematic_color": "rgba(0, 0, 0, 0.000)", "priority": 2147483647}]
    patterns = []
    for i, (name, (nets, width)) in enumerate(NETCLASSES.items()):
        c = dict(classes[0]); c.update(name=name, track_width=width, priority=i)
        if name == "Power":
            c.update(via_diameter=0.8, via_drill=0.4)
        classes.append(c)
        patterns += [{"netclass": name, "pattern": n} for n in nets]
    pro = {
        "board": {"design_settings": {"rules": {
            "min_clearance": 0.15, "min_track_width": 0.09, "min_via_diameter": 0.45,
            "min_through_hole_diameter": 0.2, "min_copper_edge_clearance": 0.3,
            "min_hole_to_hole": 0.25, "min_hole_clearance": 0.25}}},
        "meta": {"filename": f"{NAME}.kicad_pro", "version": 3},
        "net_settings": {"classes": classes, "meta": {"version": 4},
                         "netclass_patterns": patterns},
        "schematic": {"legacy_lib_dir": "", "legacy_lib_list": []},
        "sheets": [[uid("root"), "Root"]],
        "text_variables": {},
        "erc": {"erc_exclusions": erc_exclusions()},
    }
    # gen_pcb.py and KiCad add their own settings to the project file:
    # keep them, and replace only the keys written here
    path = os.path.join(HERE, f"{NAME}.kicad_pro")
    if os.path.exists(path):
        pro = merge(json.load(open(path)), pro)
    open(path, "w").write(json.dumps(pro, indent=2) + "\n")
    syms = sorted({p[0].split(":")[0] for p in PARTS.values()} | {"power"})
    fps = sorted({p[2].split(":")[0] for p in PARTS.values()})
    rows = []
    for name in syms:
        uri = ("${KIPRJMOD}/cairn.kicad_sym" if name == "cairn"
               else "${KICAD10_SYMBOL_DIR}/" + name + ".kicad_sym")
        rows.append(f'  (lib (name "{name}")(type "KiCad")(uri "{uri}")(options "")(descr ""))')
    open(os.path.join(HERE, "sym-lib-table"), "w").write(
        "(sym_lib_table\n  (version 7)\n" + "\n".join(rows) + "\n)\n")
    rows = [f'  (lib (name "{n}")(type "KiCad")(uri "'
            + ("${KIPRJMOD}/cairn.pretty" if n == "cairn" else f"${{KICAD10_FOOTPRINT_DIR}}/{n}.pretty")
            + '")(options "")(descr ""))' for n in fps]
    open(os.path.join(HERE, "fp-lib-table"), "w").write(
        "(fp_lib_table\n  (version 7)\n" + "\n".join(rows) + "\n)\n")


if __name__ == "__main__":
    write_local_lib()
    flags = write_schematic()
    write_project()
    print(f"wrote {NAME}.kicad_sch ({len(PARTS)} parts), PWR_FLAG on: {', '.join(flags)}")
