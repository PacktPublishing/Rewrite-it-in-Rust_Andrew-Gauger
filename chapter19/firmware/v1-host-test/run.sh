#!/bin/sh
# V1's test/host_test.c, unchanged, against V1's C (`make test`) and
# against the Rust ports. Each check prints "ok" when V1's bug is
# present, so "FAIL" on a D-numbered line means the port fixed it.
# The modules not yet ported are still V1's C.
set -e
cd "$(dirname "$0")"
V1=../../v1
HOST=$(rustc -vV | sed -n 's/host: //p')
CC=${HOSTCC:-cc}
C_STILL=""

echo "== V1 (make test)"
make -s -C "$V1" test || true

echo "== the port"
cargo build -q --release --target "$HOST"
mkdir -p target/bin
$CC -std=gnu11 -Wall -DHOST_TEST -D_FORTIFY_SOURCE=0 -I"$V1/src" \
    "$V1/test/host_test.c" $C_STILL \
    "target/$HOST/release/libv1_host_test.a" -o target/bin/host_test
target/bin/host_test || true

# The chaos log through V1's nmea.c and through the port, with the
# same driver: chapter19/outputs/v1-nmea-host.c.
LOG=../../captures/nmea-route-24h-chaos.txt
DRIVER=../../../chapter19/outputs/v1-nmea-host.c
echo "== the chaos log, V1"
$CC -std=gnu11 -Wall -DHOST_TEST -D_FORTIFY_SOURCE=0 -I"$V1/src" \
    "$DRIVER" "$V1/src/nmea.c" -o target/bin/nmea-v1
target/bin/nmea-v1 < "$LOG"
echo "== the chaos log, the port"
$CC -std=gnu11 -Wall -I"$V1/src" "$DRIVER" \
    "target/$HOST/release/libv1_host_test.a" -o target/bin/nmea-port
target/bin/nmea-port < "$LOG"
