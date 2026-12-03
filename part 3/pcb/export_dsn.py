"""Export the board to Specctra DSN for Freerouting.

The SHT40 footprint's keep-out (no copper under the sensor) is dropped from
the router's copy only: Freerouting pads keep-outs with its trace
clearance, which leaves no way into the SHT40's pads. KiCad's DRC on the
real board still enforces the keep-out after the routes come back.

usage: <KiCad's python3> export_dsn.py
"""
import os
import pcbnew

HERE = os.path.dirname(os.path.abspath(__file__))
board = pcbnew.LoadBoard(os.path.join(HERE, "cairn-sensor.kicad_pcb"))
MM = pcbnew.FromMM

# In its place, five blocks the router does respect, each at least 0.15 mm
# from the SHT40's pads and stubs: under the body, in the two gaps between
# pads, and bands above and below. The only way in is along a stub.
# (Footprint coordinates: pads at x = +/-0.7, y = +/-0.4, 0.5 x 0.3 mm.)
BLOCKS = [(-0.30, -0.85, 0.30, 0.85),
          (-0.95, -0.10, -0.45, 0.10), (0.45, -0.10, 0.95, 0.10),
          (-0.75, -0.95, 0.75, -0.70), (-0.75, 0.70, 0.75, 0.95)]
for fp in board.GetFootprints():
    if fp.GetReference() != "U5":
        continue
    assert fp.GetOrientationDegrees() == 0, "blocks assume U5 is unrotated"
    c = fp.GetPosition()
    for z in list(fp.Zones()):
        fp.Remove(z)
    for x0, y0, x1, y1 in BLOCKS:
        k = pcbnew.ZONE(board)
        k.SetIsRuleArea(True)
        k.SetDoNotAllowTracks(True)
        k.SetDoNotAllowVias(True)
        k.SetDoNotAllowZoneFills(True)
        k.SetLayer(pcbnew.F_Cu)
        ol = k.Outline(); ol.NewOutline()
        for px, py in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]:
            ol.Append(c.x + MM(px), c.y + MM(py))
        board.Add(k)
if not pcbnew.ExportSpecctraDSN(board, os.path.join(HERE, "cairn-sensor.dsn")):
    raise SystemExit("DSN export failed")
print("exported cairn-sensor.dsn (router copy: SHT40 keep-out as five blocks)")
