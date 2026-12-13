/* Raw sensor values to engineering units, and the shock rule. */
#ifndef SAMPLE_H
#define SAMPLE_H

#include <stdbool.h>
#include <stdint.h>

/* The customer's two shock settings, defaults until settings arrive:
 * the floor a peak must clear to be recorded at all, and the shock
 * that sets the reading's flag. V1 programs the floor into the
 * accelerometer's wake-up threshold (iis2dlpc.c). */
#define SHOCK_FLOOR_MG 500u
#define SHOCK_LIMIT_MG 2500u

int16_t  sample_temp_cc(int32_t centi_c);
void     sample_shock_init(void);
void     sample_accel(const int16_t xyz[3]);
uint16_t sample_take_peak(void);
bool     sample_take_shock(void);
#ifdef ACCEL_WAKE
bool     sample_take_wake(void);
uint16_t sample_peak(void);
#endif

#endif
