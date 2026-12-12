/* The 32-byte radio frame. Big-endian, CRC-16/CCITT.
 * This file is built with -fpack-struct (see the Makefile). */
#include "frame.h"

#include <string.h>

#define DEVICE_ID 0x00C41201u
#define MAGIC     0xCAu
#define VERSION   1u

typedef struct __attribute__((packed)) {
    uint8_t  magic;
    uint8_t  version;
    uint32_t device_id;
    uint16_t sequence;
    uint32_t timestamp;
    int16_t  temp_cc;
    uint16_t rh_cp;
    uint16_t peak_mg;
    uint8_t  flags;
    uint8_t  batt_20mv;
    int32_t  lat_e7;
    int32_t  lon_e7;
    uint8_t  fix_age_min;
    uint8_t  sats;
    uint16_t crc;
} wire_frame_t;

_Static_assert(sizeof(wire_frame_t) == FRAME_LEN, "frame size");

static uint16_t crc16(const uint8_t *p, size_t n)
{
    uint16_t crc = 0xFFFF;
    while (n--) {
        crc ^= (uint16_t)(*p++ << 8);
        for (int i = 0; i < 8; i++) {
            crc = (crc & 0x8000)
                ? (uint16_t)((crc << 1) ^ 0x1021)
                : (uint16_t)(crc << 1);
        }
    }
    return crc;
}

void frame_pack(const reading_t *r, uint16_t seq,
                uint8_t out[FRAME_LEN])
{
    reading_t v;
    memcpy(&v, r, sizeof v);

    wire_frame_t f = {
        .magic = MAGIC,
        .version = VERSION,
        .device_id = __builtin_bswap32(DEVICE_ID),
        .sequence = __builtin_bswap16(seq),
        .timestamp = __builtin_bswap32(v.timestamp),
        .temp_cc = (int16_t)__builtin_bswap16((uint16_t)v.temp_cc),
        .rh_cp = __builtin_bswap16(v.rh_cp),
        .peak_mg = __builtin_bswap16(v.peak_mg),
        .flags = v.flags,
        .batt_20mv = v.batt_20mv,
        .lat_e7 = (int32_t)__builtin_bswap32((uint32_t)v.lat_e7),
        .lon_e7 = (int32_t)__builtin_bswap32((uint32_t)v.lon_e7),
        .fix_age_min = v.fix_age_min,
        .sats = v.sats,
    };
    memcpy(out, &f, FRAME_LEN);

    uint16_t crc = crc16(out, FRAME_LEN - 2);
    out[30] = (uint8_t)(crc >> 8);
    out[31] = (uint8_t)crc;
}
