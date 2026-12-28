/* Heartbeat LED and battery voltage. */
#ifndef POWER_H
#define POWER_H

#include <stdint.h>

void    power_init(void);
void    power_poll(void);
uint8_t power_battery_20mv(void);
int     power_battery_low(void);

#endif
