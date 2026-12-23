import sys
# One line per D0 (PA8) rise: ns to the next D1 (PB5) rise, ns to its fall.
RATE = 24e6
for name in sys.argv[1:]:
    prev = None; t_in = None; t_up = None; n = 0; out = []
    for line in open(f"lp-{name}.csv"):
        if line[0] in ";l": continue
        d0, d1 = line[0] == "1", line[2] == "1"
        if prev is not None:
            if d0 and not prev[0]: t_in = n
            if d1 and not prev[1] and t_in is not None: t_up = n
            if not d1 and prev[1] and t_up is not None:
                out.append(f"{(t_up-t_in)/RATE*1e9:.1f} {(n-t_in)/RATE*1e9:.1f}")
                t_in = t_up = None
        prev = (d0, d1); n += 1
    open(f"edges-{name}.txt", "w").write("\n".join(out) + "\n")
    print(name, len(out))
