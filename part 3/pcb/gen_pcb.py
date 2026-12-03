"""Build cairn-sensor.kicad_pcb from design.py: footprints placed, pads on
their nets, footprints linked to their schematic symbols, a 4-layer board
with ground pours. Routing is a separate step (see README.md).

usage: <KiCad's python3> gen_pcb.py
"""
import json, os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import subprocess, tempfile

import pcbnew
from design import PARTS, PLACE, BOARD, MODELS, source
from gen_sch import uid, NAME
from sexp import parse, find, first

KICAD_CLI = os.path.expanduser(
    "~/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli")


def schematic_nets():
    """{(ref, pad): net} from the schematic's own netlist, so the board
    carries exactly the schematic's net names."""
    out = os.path.join(tempfile.mkdtemp(), "net.net")
    subprocess.run([KICAD_CLI, "sch", "export", "netlist", "-o", out,
                    os.path.join(HERE, f"{NAME}.kicad_sch")],
                   check=True, capture_output=True)
    nl = parse(open(out).read())
    pads = {}
    for n in find(first(nl, "nets"), "net"):
        name = first(n, "name")[1]
        for node in find(n, "node"):
            pads[(first(node, "ref")[1], first(node, "pin")[1])] = name
    return pads

FPDIR = os.path.expanduser(
    "~/Applications/KiCad/KiCad.app/Contents/SharedSupport/footprints")
MM = pcbnew.FromMM


def v(x, y):
    return pcbnew.VECTOR2I(MM(x), MM(y))


def build():
    board = pcbnew.CreateEmptyBoard()
    board.SetCopperLayerCount(4)

    nets = {}
    sch = schematic_nets()

    def net(name):
        if name not in nets:
            ni = pcbnew.NETINFO_ITEM(board, name)
            board.Add(ni)
            nets[name] = ni
        return nets[name]

    for ref, (lib_id, value, fp_id, pinnets) in PARTS.items():
        lib, name = fp_id.split(":")
        libdir = os.path.join(HERE, "cairn.pretty") if lib == "cairn" else f"{FPDIR}/{lib}.pretty"
        fp = pcbnew.FootprintLoad(libdir, name)
        if fp is None:
            raise SystemExit(f"{ref}: footprint {fp_id} not found")
        fp.SetFPID(pcbnew.LIB_ID(lib, name))
        fp.SetReference(ref)
        fp.SetValue(value)
        # A dense board: reference designators go on the assembly drawing
        # (F.Fab), not the silkscreen, where they would land on pads.
        fp.Reference().SetLayer(pcbnew.F_Fab)
        fp.SetPath(pcbnew.KIID_PATH(f"/{uid('sym', ref)}"))
        # the schematic's sourcing fields, so the board and BOM agree
        maker, mpn, lcsc, note = source(ref)
        sheet = note.split(" ")[0] if ".pdf" in note else ""
        for k, val in (("Manufacturer", maker), ("MPN", mpn), ("LCSC", lcsc),
                       ("Rating", "" if sheet else note)):
            fp.SetField(k, val)
            fp.GetField(k).SetVisible(False)
        fp.GetField("Datasheet").SetText(f"${{KIPRJMOD}}/../../datasheets/{sheet}" if sheet else "")
        if ref in MODELS:
            # KiCad has no model for this part; use ours (models.py)
            fp.Models().clear()
            m = pcbnew.FP_3DMODEL()
            m.m_Filename = f"${{KIPRJMOD}}/3dmodels/{MODELS[ref]}.wrl"
            fp.Models().push_back(m)
        x, y, rot = PLACE[ref]
        fp.SetPosition(v(x, y))
        fp.SetOrientationDegrees(rot)
        for pad in fp.Pads():
            n = pad.GetNumber()
            if (ref, n) in sch:
                pad.SetNet(net(sch[(ref, n)]))
        board.Add(fp)

    # The SHT40 footprint keeps copper out from under the sensor
    # (Sensirion's guidance), wrapping each pad on three sides. Escape each
    # pad straight out past the keep-out with a short locked stub; pad 4
    # (GND) drops to the planes through a via at its stub's end.
    sht = next(f for f in board.GetFootprints() if f.GetReference() == "U5")
    for pad in sht.Pads():
        p = pad.GetPosition()
        side = 1 if p.x > sht.GetPosition().x else -1
        end = pcbnew.VECTOR2I(p.x + side * MM(1.0), p.y)
        t = pcbnew.PCB_TRACK(board)
        t.SetStart(p); t.SetEnd(end); t.SetWidth(MM(0.2))
        t.SetLayer(pcbnew.F_Cu); t.SetNet(pad.GetNet()); t.SetLocked(True)
        board.Add(t)
        if pad.GetNetname() == "/GND":
            via = pcbnew.PCB_VIA(board)
            via.SetPosition(end); via.SetWidth(MM(0.45)); via.SetDrill(MM(0.25))
            via.SetNet(pad.GetNet()); via.SetLocked(True)
            board.Add(via)

    # U1's ground pins each get a locked stub inward, under the package
    # body, and a via to the ground planes there. Left to the pour alone,
    # the router's own tracks can pinch a pin's only ground path.
    mcu = next(f for f in board.GetFootprints() if f.GetReference() == "U1")
    c = mcu.GetPosition()
    for pad in mcu.Pads():
        if pad.GetNetname() != "/GND":
            continue
        p = pad.GetPosition()
        dx, dy = c.x - p.x, c.y - p.y
        if abs(dx) > abs(dy):
            end = pcbnew.VECTOR2I(p.x + (MM(1.6) if dx > 0 else -MM(1.6)), p.y)
        else:
            end = pcbnew.VECTOR2I(p.x, p.y + (MM(1.6) if dy > 0 else -MM(1.6)))
        t = pcbnew.PCB_TRACK(board)
        t.SetStart(p); t.SetEnd(end); t.SetWidth(MM(0.25))
        t.SetLayer(pcbnew.F_Cu); t.SetNet(pad.GetNet()); t.SetLocked(True)
        board.Add(t)
        via = pcbnew.PCB_VIA(board)
        via.SetPosition(end); via.SetWidth(MM(0.45)); via.SetDrill(MM(0.25))
        via.SetNet(pad.GetNet()); via.SetLocked(True)
        board.Add(via)

    # outline
    x0, y0, x1, y1 = BOARD
    edge = pcbnew.PCB_SHAPE(board)
    edge.SetShape(pcbnew.SHAPE_T_RECT)
    edge.SetStart(v(x0, y0)); edge.SetEnd(v(x1, y1))
    edge.SetLayer(pcbnew.Edge_Cuts)
    edge.SetWidth(MM(0.1))
    board.Add(edge)

    # ground on every copper layer. The inner two are plane layers, so the
    # router keeps signals on the outside and reaches ground through vias.
    board.SetLayerType(pcbnew.In1_Cu, pcbnew.LT_POWER)
    board.SetLayerType(pcbnew.In2_Cu, pcbnew.LT_POWER)
    for layer in (pcbnew.F_Cu, pcbnew.In1_Cu, pcbnew.In2_Cu, pcbnew.B_Cu):
        z = pcbnew.ZONE(board)
        z.SetLayer(layer)
        z.SetNet(net("/GND"))
        z.SetLocalClearance(MM(0.2))
        z.SetMinThickness(MM(0.2))
        z.SetPadConnection(pcbnew.ZONE_CONNECTION_FULL)   # reflow assembly
        z.SetAssignedPriority(0)
        z.SetIslandRemovalMode(pcbnew.ISLAND_REMOVAL_MODE_ALWAYS)
        ol = z.Outline(); ol.NewOutline()
        for px, py in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]:
            ol.Append(MM(px), MM(py))
        board.Add(z)

    t = pcbnew.PCB_TEXT(board)
    t.SetText("CAIRN SENSOR rev A")
    t.SetPosition(v(163, 139))
    t.SetLayer(pcbnew.F_SilkS)
    t.SetTextSize(v(1.2, 1.2))
    board.Add(t)
    return board


if __name__ == "__main__":
    pro_path = os.path.join(HERE, f"{NAME}.kicad_pro")
    ours = json.load(open(pro_path))
    board = build()
    pcbnew.ZONE_FILLER(board).Fill(board.Zones())
    out = os.path.join(HERE, f"{NAME}.kicad_pcb")
    pcbnew.SaveBoard(out, board)
    # SaveBoard rewrites the project file; put our rules and net classes back
    pro = json.load(open(pro_path))
    pro.setdefault("board", {}).setdefault("design_settings", {}).setdefault(
        "rules", {}).update(ours["board"]["design_settings"]["rules"])
    pro["net_settings"] = ours["net_settings"]
    json.dump(pro, open(pro_path, "w"), indent=2)
    print(f"wrote {out}: {len(PARTS)} footprints, {board.GetNetCount()} nets")
