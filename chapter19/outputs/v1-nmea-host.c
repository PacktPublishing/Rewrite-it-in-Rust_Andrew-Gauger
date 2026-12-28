/* V1's nmea.c, built for the host, fed a generated NMEA log one line
 * at a time, as nmea_poll would. Prints the fix V1 holds at each
 * 10-minute report: what the frame would carry.
 *
 *   clang -Wall -Wextra -DHOST_TEST -U_FORTIFY_SOURCE \
 *       -D_FORTIFY_SOURCE=0 -I"part 3/v1/src" \
 *       "part 3/v1/src/nmea.c" chapter19/outputs/v1-nmea-host.c \
 *       -o /tmp/v1-nmea-host
 *   /tmp/v1-nmea-host < "part 3/captures/nmea-route-24h-chaos.txt"
 */
#include <stdio.h>
#include <string.h>

#include "nmea.h"

static unsigned tod(const char *line)
{
    /* "$GPxxx," then hhmmss: a line that lost its first comma has
     * no time of its own, and belongs to the second before it. */
    const char *c = strchr(line, ',');
    unsigned h, m, s;
    if (!c || c - line != 6 || sscanf(c + 1, "%2u%2u%2u", &h, &m, &s) != 3) {
        return ~0u;
    }
    return h * 3600 + m * 60 + s;
}

int main(void)
{
    char line[256];
    unsigned first = ~0u, last = 0, now = 0, next_report = 0, days = 0;
    while (fgets(line, sizeof line, stdin)) {
        line[strcspn(line, "\r\n")] = '\0';
        if (line[0] != '$') {
            continue;
        }
        unsigned t = tod(line);
        if (t != ~0u) {
            if (first == ~0u) {
                first = t;
            } else if (t < last) {
                days++;
            }
            last = t;
            now = days * 86400 + t - first;
        }
        while (now >= next_report) {
            const nmea_fix_t *f = nmea_fix();
            printf("t=%5us lat=%11.7f lon=%11.7f sats=%3u ever=%u "
                   "age=%us\n",
                   next_report, f->lat_e7 / 1e7, f->lon_e7 / 1e7,
                   f->sats, f->ever,
                   f->ever ? next_report - f->at_ms / 1000 : 0);
            next_report += 600;
        }
        nmea_parse(line, now * 1000);
        if (next_report > 4 * 3600) {
            break;
        }
    }
    return 0;
}
