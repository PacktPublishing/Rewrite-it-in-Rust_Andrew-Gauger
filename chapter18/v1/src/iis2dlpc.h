/* ST IIS2DLPC accelerometer on I2C1. */
#ifndef IIS2DLPC_H
#define IIS2DLPC_H

#include <stdbool.h>
#include <stdint.h>

bool iis2dlpc_init(void);
bool iis2dlpc_read_mg(int16_t xyz[3]);
#ifdef ACCEL_WAKE
bool iis2dlpc_wake_at(uint16_t mg);
#endif

#endif
