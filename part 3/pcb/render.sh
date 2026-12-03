#!/bin/sh
# Render the board's top side (copper, silk, courtyards) to layout.png.
cd "$(dirname "$0")"
K=~/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli
$K pcb export svg --layers F.Cu,F.SilkS,F.Courtyard,Edge.Cuts,F.Fab --mode-single \
  --exclude-drawing-sheet --fit-page-to-board -o layout.svg cairn-sensor.kicad_pcb 2>/dev/null
rsvg-convert -z 8 -b white layout.svg -o layout.png
