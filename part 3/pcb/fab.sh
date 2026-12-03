#!/bin/sh
# Manufacturing outputs and renders from the routed board.
set -e
cd "$(dirname "$0")"
K=~/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli
q() { "$@" 2>&1 | grep -v -e Fontconfig -e "Debug:" | grep -E "Error|error|Done|Created|Saved|Plotted" || true; }
rm -rf fab && mkdir -p fab/gerbers render
q $K pcb export gerbers -o fab/gerbers/ \
  --layers F.Cu,In1.Cu,In2.Cu,B.Cu,F.Paste,B.Paste,F.Silkscreen,B.Silkscreen,F.Mask,B.Mask,Edge.Cuts \
  --subtract-soldermask cairn-sensor.kicad_pcb
q $K pcb export drill -o fab/gerbers/ --format excellon --excellon-separate-th \
  --generate-map --map-format gerberx2 cairn-sensor.kicad_pcb
q $K pcb export pos -o fab/cairn-sensor-cpl.csv --format csv --units mm --side front \
  --exclude-dnp cairn-sensor.kicad_pcb
q $K sch export bom -o fab/cairn-sensor-bom.csv \
  --fields "Reference,Value,Rating,Footprint,Manufacturer,MPN,LCSC,\${QUANTITY}" \
  --labels "Designator,Value,Rating,Footprint,Manufacturer,MPN,LCSC,Qty" \
  --group-by "Value,Footprint,MPN" --exclude-dnp cairn-sensor.kicad_sch
q $K pcb export pdf -o fab/cairn-sensor-assembly.pdf --layers F.Fab,Edge.Cuts \
  --mode-single cairn-sensor.kicad_pcb
q $K sch export pdf -o cairn-sensor-schematic.pdf cairn-sensor.kicad_sch
(cd fab && zip -qr cairn-sensor-gerbers.zip gerbers)
python3 jlc.py
q $K pcb render --side top --rotate "-35,0,-20" --perspective --quality high --background opaque \
  -w 2400 -h 1600 --zoom 0.95 -o render/iso.png cairn-sensor.kicad_pcb
q $K pcb render --side top --quality high --background opaque -w 2400 -h 1800 \
  -o render/top.png cairn-sensor.kicad_pcb
q $K pcb render --side bottom --quality high --background opaque -w 2400 -h 1800 \
  -o render/bottom.png cairn-sensor.kicad_pcb
q $K pcb export svg --layers F.Cu,B.Cu,Edge.Cuts,F.Fab --mode-single --exclude-drawing-sheet \
  --fit-page-to-board -o render/routing.svg cairn-sensor.kicad_pcb
rsvg-convert -z 8 -b white render/routing.svg -o render/routing.png
ls fab fab/gerbers | head -40
