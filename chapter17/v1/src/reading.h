/* One reading, as it moves from the sensors to the radio frame. */
#ifndef READING_H
#define READING_H

#include <stdint.h>

#define FLAG_SHOCK       0x01u
#define FLAG_LOW_BATTERY 0x02u
#define FLAG_GPS_STALE   0x04u

typedef struct {
    uint32_t timestamp;   /* seconds since boot */
    int16_t  temp_cc;     /* 0.01 degrees C */
    uint16_t rh_cp;       /* 0.01 %RH */
    uint16_t peak_mg;     /* largest shock since last report */
    uint8_t  flags;
    uint8_t  batt_20mv;   /* millivolts / 20 */
    int32_t  lat_e7;
    int32_t  lon_e7;
    uint8_t  fix_age_min; /* 255 = never had a fix */
    uint8_t  sats;
} reading_t;

#endif
