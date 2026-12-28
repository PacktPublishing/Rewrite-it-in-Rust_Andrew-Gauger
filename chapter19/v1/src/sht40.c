/* Sensirion SHT40: high-repeatability measurement. */
#include "sht40.h"
#include "board.h"
#include "sample.h"

#define ADDR          0x44u
#define CMD_MEASURE   0xFDu
#define MEASURE_MS    10u  /* datasheet: 8.3 ms max */

void sht40_read(int16_t *temp_cc, uint16_t *rh_cp)
{
    uint8_t cmd = CMD_MEASURE;
    uint8_t b[6] = { 0 };

    i2c_write(ADDR, &cmd, 1);
    delay_ms(MEASURE_MS);
    i2c_read(ADDR, b, sizeof b);

    uint16_t t = (uint16_t)((b[0] << 8) | b[1]);
    uint16_t h = (uint16_t)((b[3] << 8) | b[4]);

    int32_t cc = -4500 + (int32_t)((17500u * (uint32_t)t) / 65535u);
    int32_t rh = -600 + (int32_t)((12500u * (uint32_t)h) / 65535u);
    if (rh < 0) {
        rh = 0;
    }
    if (rh > 10000) {
        rh = 10000;
    }
    *temp_cc = sample_temp_cc(cc);
    *rh_cp = (uint16_t)rh;
}
