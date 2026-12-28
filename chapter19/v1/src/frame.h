/* The 32-byte radio frame. Big-endian, CRC-16/CCITT. */
#ifndef FRAME_H
#define FRAME_H

#include <stdint.h>
#include "reading.h"

#define FRAME_LEN 32

void frame_pack(const reading_t *r, uint16_t seq,
                uint8_t out[FRAME_LEN]);

#endif
