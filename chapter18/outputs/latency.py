import sys, statistics
# CH1=D0 is PA8 (EXTI input), CH2=D1 is PB5 (handler marker), CH3=D2 is PB4 (PWM)
RATE = 24e6
for name in sys.argv[1:]:
    prev = None; t_in = None; lat = []; n = 0; pend = 0
    with open(f"lp-{name}.csv") as f:
        for line in f:
            if line[0] in ";l": continue
            d0, d1 = line[0] == "1", line[2] == "1"
            if prev is not None:
                if d0 and not prev[0]: t_in = n
                if d1 and not prev[1] and t_in is not None:
                    lat.append((n - t_in) / RATE * 1e9); t_in = None
            prev = (d0, d1); n += 1
    lat.sort()
    q = lambda p: lat[min(len(lat)-1, int(p*len(lat)))]
    print(f"{name}: {len(lat)} edges in {n/RATE:.3f} s; latency ns "
          f"min {lat[0]:.0f} median {statistics.median(lat):.0f} "
          f"p99 {q(0.99):.0f} max {lat[-1]:.0f}")
    with open(f"latency-{name}.txt","w") as o:
        o.write("\n".join(f"{x:.1f}" for x in lat)+"\n")
