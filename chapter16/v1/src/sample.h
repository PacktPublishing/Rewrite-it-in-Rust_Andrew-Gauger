/* Raw sensor values to engineering units, and the shock rule. */
#ifndef SAMPLE_H
#define SAMPLE_H

#include <stdbool.h>
#include <stdint.h>

#define SHOCK_LIMIT_MG 2500u

int16_t  sample_temp_cc(int32_t centi_c);
void     sample_shock_init(void);
void     sample_accel(const int16_t xyz[3]);
uint16_t sample_take_peak(void);
bool     sample_take_shock(void);

#endif
