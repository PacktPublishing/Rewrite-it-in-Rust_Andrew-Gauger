"""Decode a cairn-gateway capture (host time, 32-byte frame in hex) and
print one line per run of frames whose position is of the same kind,
at the host's time from the first frame and at the frame's own t:
on the route, Null Island (D8), the noisy 11 deg N line (D8), or the
brown-out's overrun (D9). Usage: python3 decode-frames.py FILE"""
import sys

def kind(lat, lon):
    if lat == 0 and lon == 0:
        return "null-island"
    if 11 < lat < 13:
        return "lat-11"
    if lat > 80:
        return "overrun"
    return "route"

rows = [l.split() for l in open(sys.argv[1])]
h0 = int(rows[0][0])
prev = None
for host, hexs in rows:
    b = bytes.fromhex(hexs)
    lat = int.from_bytes(b[20:24], "big", signed=True) / 1e7
    lon = int.from_bytes(b[24:28], "big", signed=True) / 1e7
    k = kind(lat, lon)
    stale = b[18] & 0x04
    if (k, stale) != prev:
        t = int.from_bytes(b[8:12], "big")
        print(f"+{int(host) - h0:4d}s t={t:4d}s "
              f"seq={int.from_bytes(b[6:8], 'big'):3d} "
              f"{k:11s} {lat:11.7f} {lon:11.7f} age={b[28]:2d}min "
              f"sats={b[29]:2d} flags=0x{b[18]:02x}")
        prev = (k, stale)
print(f"{len(rows)} frames over {int(rows[-1][0]) - h0} s")
