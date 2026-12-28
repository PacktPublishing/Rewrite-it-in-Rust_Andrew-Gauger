/* Shows the planted logic defects on the host. Each check passes
 * when the BUG is present. */
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "nmea.h"
#include "sample.h"

static int failures;

static void check(int ok, const char *what)
{
    printf("%s  %s\n", ok ? "ok  " : "FAIL", what);
    failures += !ok;
}

/* Within one unit of 1e-7 degrees (truncation). */
static int near_48_1173(void)
{
    return labs((long)nmea_fix()->lat_e7 - 481173000) <= 1;
}

static void parse(const char *sentence)
{
    char line[96];
    snprintf(line, sizeof line, "%s", sentence);
    nmea_parse(line, 1000);
}

int main(void)
{
    check(sample_temp_cc(2150) == 2150, "21.50 C reads 21.50 C");
    check(sample_temp_cc(-4500) == -4500, "-45.00 C reads -45.00 C");
    check(sample_temp_cc(-5100) == 12500,
          "D7: -51.00 C reads +125.00 C");

    parse("$GPGGA,120000,4807.038,N,01131.000,E,1,08");
    check(near_48_1173(), "a good fix parses");

    parse("$GPGGA,120001,,,,,0,00");
    check(nmea_fix()->lat_e7 == 0 && nmea_fix()->lon_e7 == 0
          && nmea_fix()->ever,
          "D8: a lost fix becomes a fresh fix at 0 N, 0 E");

    parse("$GPGGA,120002,4807.038,N,01131.000,E,1,08");
    parse("$GPGGAAAAAAAAAAAAAAAAAAAA,1");
    check(!near_48_1173(),
          "D9: a long field overwrites the last good fix");

    return failures != 0;
}
