/* GPS: NMEA sentences on UART4, keeping the last fix. */
#include "nmea.h"

#include <stdlib.h>
#include <string.h>

#ifndef HOST_TEST
#include "board.h"
#include "board_regs.h"
#endif

#define LINE_MAX 96

static struct {
    char       field[16]; /* the field being converted */
    nmea_fix_t last;
} nm;

const nmea_fix_t *nmea_fix(void)
{
    return &nm.last;
}

/* The next comma-separated field, copied into nm.field. */
static const char *next_field(char **cursor)
{
    char *tok = strsep(cursor, ",");
    strcpy(nm.field, tok ? tok : "");
    return nm.field;
}

/* ddmm.mmmm (or dddmm.mmmm) to degrees * 1e7. */
static int32_t to_e7(double v)
{
    int deg = (int)(v / 100.0);
    double minutes = v - deg * 100.0;
    return (int32_t)((deg + minutes / 60.0) * 1e7);
}

static void parse_position(char **cursor)
{
    int32_t lat = to_e7(atof(next_field(cursor)));
    if (next_field(cursor)[0] == 'S') {
        lat = -lat;
    }
    int32_t lon = to_e7(atof(next_field(cursor)));
    if (next_field(cursor)[0] == 'W') {
        lon = -lon;
    }
    nm.last.lat_e7 = lat;
    nm.last.lon_e7 = lon;
}

void nmea_parse(char *line, uint32_t now_ms)
{
    char *cursor = line;
    const char *type = next_field(&cursor);

    if (strcmp(type, "$GPGGA") == 0) {
        next_field(&cursor);                 /* time */
        parse_position(&cursor);
        next_field(&cursor);                 /* quality */
        nm.last.sats = (uint8_t)atoi(next_field(&cursor));
    } else if (strcmp(type, "$GPRMC") == 0) {
        next_field(&cursor);                 /* time */
        next_field(&cursor);                 /* status */
        parse_position(&cursor);
    } else {
        return;
    }
    nm.last.at_ms = now_ms;
    nm.last.ever = 1;
}

#ifndef HOST_TEST
static char          rx_line[LINE_MAX];
static char          ready_line[LINE_MAX];
static unsigned      rx_len;
static volatile int  line_ready;

/* UART4 receive on PA1, 9600 baud. */
void nmea_init(void)
{
    uart4_init();
}

void UART4_IRQHandler(void)
{
    if (!uart_rx_pending(UART4)) {
        return;
    }
    char c = (char)uart_rx_byte(UART4);
    if (c == '\r' || c == '\n') {
        if (rx_len > 0 && !line_ready) {
            memcpy(ready_line, rx_line, rx_len);
            ready_line[rx_len] = '\0';
            line_ready = 1;
        }
        rx_len = 0;
    } else if (rx_len < LINE_MAX - 1) {
        rx_line[rx_len++] = c;
    }
}

void nmea_poll(void)
{
    if (line_ready) {
        nmea_parse(ready_line, millis());
        line_ready = 0;
    }
}
#endif
