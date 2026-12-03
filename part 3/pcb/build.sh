#!/bin/sh
# Regenerate schematic and board from design.py, then check both.
set -e
cd "$(dirname "$0")"
K=~/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli
P=~/Applications/KiCad/KiCad.app/Contents/Frameworks/Python.framework/Versions/Current/bin/python3
python3 models.py
python3 gen_sch.py
$P gen_pcb.py 2>&1 | grep -v -e Fontconfig -e "create wxApp"
$K sch erc --severity-error --severity-warning -o erc.rpt cairn-sensor.kicad_sch 2>/dev/null | grep Found
$K pcb drc --schematic-parity --severity-all -o drc.rpt cairn-sensor.kicad_pcb 2>/dev/null | grep Found
grep -E "^\[" drc.rpt | sed 's/\].*/]/' | sort | uniq -c
