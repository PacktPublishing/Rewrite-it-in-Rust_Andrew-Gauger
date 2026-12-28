/* GPS: NMEA sentences on UART4, keeping the last fix. */
#ifndef NMEA_H
#define NMEA_H

#include <stdint.h>

typedef struct {
    int32_t  lat_e7;
    int32_t  lon_e7;
    uint8_t  sats;
    uint8_t  ever;     /* non-zero once any fix arrived */
    uint32_t at_ms;
} nmea_fix_t;

void              nmea_init(void);
void              nmea_poll(void);
void              nmea_parse(char *line, uint32_t now_ms);
const nmea_fix_t *nmea_fix(void);

#endif
