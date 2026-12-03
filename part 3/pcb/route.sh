#!/bin/sh
# Rebuild from design.py, route with Freerouting, import, check.
set -e
cd "$(dirname "$0")"
P=~/Applications/KiCad/KiCad.app/Contents/Frameworks/Python.framework/Versions/Current/bin/python3
K=~/Applications/KiCad/KiCad.app/Contents/MacOS/kicad-cli
FR=~/Applications/freerouting-cli/freerouting-cli
./build.sh
$P export_dsn.py 2>&1 | grep -v -e Fontconfig -e wxApp
$FR -de cairn-sensor.dsn -do cairn-sensor.ses -mp ${PASSES:-100} > route.log 2>&1
grep -E "Auto-routing stage completed|unrouted connection" route.log | sed 's/^.*INFO *//'
for stage in import clean stitch; do
  $P import_ses.py $stage 2>&1 | grep -v -e Fontconfig -e wxApp -e "Debug:" -e "memory leak" -e GetWidth
done
$K pcb drc --schematic-parity --severity-all -o drc.rpt cairn-sensor.kicad_pcb 2>/dev/null | grep Found
grep -E "^\[" drc.rpt | sed 's/\].*/]/' | sort | uniq -c
