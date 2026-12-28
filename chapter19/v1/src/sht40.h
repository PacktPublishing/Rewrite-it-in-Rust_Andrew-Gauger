/* Sensirion SHT40 thermometer and hygrometer on I2C1. */
#ifndef SHT40_H
#define SHT40_H

#include <stdint.h>

void sht40_read(int16_t *temp_cc, uint16_t *rh_cp);

#endif
