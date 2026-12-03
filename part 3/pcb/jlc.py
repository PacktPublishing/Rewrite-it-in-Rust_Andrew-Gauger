"""JLCPCB's upload format, from the BOM and placement files fab.sh wrote:
fab/jlcpcb-bom.csv (Comment, Designator, Footprint, LCSC Part #) and
fab/jlcpcb-cpl.csv (Designator, Mid X, Mid Y, Layer, Rotation).

Rotations are KiCad's. JLCPCB's preview shows where its library
orientation differs; check every part there before ordering.

usage: python3 jlc.py
"""
import csv, os

HERE = os.path.dirname(os.path.abspath(__file__))
FAB = os.path.join(HERE, "fab")

with open(os.path.join(FAB, "cairn-sensor-bom.csv")) as f, \
        open(os.path.join(FAB, "jlcpcb-bom.csv"), "w", newline="") as out:
    w = csv.writer(out)
    w.writerow(["Comment", "Designator", "Footprint", "LCSC Part #"])
    for row in csv.DictReader(f):
        refs = []
        for part in row["Designator"].split(","):
            if "-" in part:   # KiCad writes ranges, C20-C24
                a, b = part.split("-")
                p, lo, hi = a.rstrip("0123456789"), int(a.lstrip("CRUQJYH")), int(b.lstrip("CRUQJYH"))
                refs += [f"{p}{i}" for i in range(lo, hi + 1)]
            else:
                refs.append(part)
        w.writerow([row["MPN"] or row["Value"], ",".join(refs),
                    row["Footprint"].split(":")[-1], row["LCSC"]])

with open(os.path.join(FAB, "cairn-sensor-cpl.csv")) as f, \
        open(os.path.join(FAB, "jlcpcb-cpl.csv"), "w", newline="") as out:
    w = csv.writer(out)
    w.writerow(["Designator", "Mid X", "Mid Y", "Layer", "Rotation"])
    for row in csv.DictReader(f):
        w.writerow([row["Ref"], f'{row["PosX"]}mm', f'{row["PosY"]}mm',
                    "Top" if row["Side"] == "top" else "Bottom", row["Rot"]])
print("wrote fab/jlcpcb-bom.csv and fab/jlcpcb-cpl.csv")
