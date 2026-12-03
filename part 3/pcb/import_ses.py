"""Bring the router's routes into the board, clean them up, tie the ground
pours together, and save. Each stage runs in its own process: KiCad's
Python bindings go stale for the rest of a process once anything has been
removed from a board, so a stage that removes decides everything first,
removes, saves, and exits.

usage: <KiCad's python3> import_ses.py import [cairn-sensor.ses]
       <KiCad's python3> import_ses.py clean
       <KiCad's python3> import_ses.py stitch
"""
import os, sys
import pcbnew

HERE = os.path.dirname(os.path.abspath(__file__))
PCB = os.path.join(HERE, "cairn-sensor.kicad_pcb")
MM = pcbnew.FromMM


def load():
    board = pcbnew.LoadBoard(PCB)
    board.BuildConnectivity()
    return board


def save(board):
    board.BuildConnectivity()
    pcbnew.ZONE_FILLER(board).Fill(board.Zones())
    pcbnew.SaveBoard(PCB, board)


def stage_import(ses):
    board = load()
    if not pcbnew.ImportSpecctraSES(board, ses):
        raise SystemExit(f"could not import {ses}")
    save(board)
    tracks = list(board.GetTracks())
    vias = [t for t in tracks if t.Type() == pcbnew.PCB_VIA_T]
    print(f"imported {os.path.basename(ses)}: {len(tracks) - len(vias)} track segments, {len(vias)} vias")


def stage_clean():
    """Two kinds of leftovers the router sometimes leaves:
    - a via with tracks on only one layer and no pad under it;
    - a short track segment lying wholly inside one other piece of copper
      (a track or pad) of its own net."""
    board = load()
    tracks = list(board.GetTracks())
    segs = [t for t in tracks if t.Type() == pcbnew.PCB_TRACE_T]
    vias = [t for t in tracks if t.Type() == pcbnew.PCB_VIA_T]
    pads = [p for fp in board.GetFootprints() for p in fp.Pads()]
    doomed = []
    for via in vias:
        if via.IsLocked() or via.GetNetname() == "/GND":
            continue
        pt, r = via.GetPosition(), via.GetWidth(pcbnew.F_Cu) // 2
        layers = {t.GetLayer() for t in segs
                  if t.GetNetCode() == via.GetNetCode() and t.HitTest(pt, r)}
        on_pad = any(p.GetNetCode() == via.GetNetCode() and p.HitTest(pt) for p in pads)
        if len(layers) <= 1 and not on_pad:
            doomed.append(via)
    n_vias = len(doomed)
    for t in segs:
        if t.IsLocked() or t.GetLength() >= MM(0.5):
            continue
        same = [o for o in segs if o is not t and o not in doomed
                and o.GetNetCode() == t.GetNetCode() and o.GetLayer() == t.GetLayer()]
        mine = [p for p in pads if p.GetNetCode() == t.GetNetCode() and p.IsOnLayer(t.GetLayer())]

        # Wholly inside one other piece of copper: both ends on the same item.
        a, z = t.GetStart(), t.GetEnd()
        if (any(o.HitTest(a, 0) and o.HitTest(z, 0) for o in same)
                or any(p.HitTest(a) and p.HitTest(z) for p in mine)):
            doomed.append(t)
    for item in doomed:
        board.Remove(item)
    pcbnew.SaveBoard(PCB, board)
    print(f"removed {n_vias} one-layer vias, {len(doomed) - n_vias} buried track scraps")


def stage_stitch():
    """One ground via inside every outer-layer ground fragment that has
    none, tying it to the inner planes. A via goes through every layer, so
    its spot must be clear of other nets' tracks, vias, and pads on all of
    them, by the via's radius plus 0.2 mm."""
    board = load()
    pcbnew.ZONE_FILLER(board).Fill(board.Zones())
    keep = MM(0.225 + 0.2)
    tracks = list(board.GetTracks())
    others = [t for t in tracks if t.GetNetname() != "/GND"]
    pads = [p for fp in board.GetFootprints() for p in fp.Pads() if p.GetNetname() != "/GND"]
    gvias = [t.GetPosition() for t in tracks
             if t.Type() == pcbnew.PCB_VIA_T and t.GetNetname() == "/GND"]

    def clear(pt):
        return (not any(t.HitTest(pt, keep) for t in others)
                and not any(p.HitTest(pt, keep) for p in pads))

    added = 0
    for z in list(board.Zones()):
        if z.GetNetname() != "/GND" or z.GetLayer() not in (pcbnew.F_Cu, pcbnew.B_Cu):
            continue
        polys = z.GetFilledPolysList(z.GetLayer())
        for i in range(polys.OutlineCount()):
            frag = pcbnew.SHAPE_POLY_SET()
            frag.AddOutline(polys.Outline(i))
            if any(frag.Contains(v) for v in gvias):
                continue
            core = pcbnew.SHAPE_POLY_SET(frag)
            core.Deflate(MM(0.25), pcbnew.CORNER_STRATEGY_ROUND_ALL_CORNERS, MM(0.01))
            bb = frag.BBox()
            cands = []
            for k in range(core.OutlineCount()):
                ol = core.Outline(k)
                cands += [ol.CPoint(n) for n in range(ol.PointCount())]
            step = MM(0.25)
            for x in range(bb.GetX(), bb.GetRight(), step):
                for y in range(bb.GetY(), bb.GetBottom(), step):
                    cands.append(pcbnew.VECTOR2I(x, y))
            for pt in cands:
                pt = pcbnew.VECTOR2I(pt.x, pt.y)
                if core.Contains(pt) and clear(pt):
                    via = pcbnew.PCB_VIA(board)
                    via.SetPosition(pt)
                    via.SetWidth(MM(0.45)); via.SetDrill(MM(0.25))
                    via.SetNet(z.GetNet())
                    board.Add(via)
                    gvias.append(pt)
                    added += 1
                    break
            else:
                print(f"  no room for a via in the fragment at "
                      f"({pcbnew.ToMM(bb.GetX()):.1f}, {pcbnew.ToMM(bb.GetY()):.1f})")
    save(board)
    print(f"stitching vias added: {added}")


if __name__ == "__main__":
    stage = sys.argv[1] if len(sys.argv) > 1 else "import"
    if stage == "import":
        stage_import(sys.argv[2] if len(sys.argv) > 2 else os.path.join(HERE, "cairn-sensor.ses"))
    elif stage == "clean":
        stage_clean()
    elif stage == "stitch":
        stage_stitch()
    else:
        raise SystemExit(__doc__)
