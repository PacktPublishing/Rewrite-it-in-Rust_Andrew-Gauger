/* Heartbeat on LD2 (PA5), battery through a divider on PA4. */
#include "power.h"

#include "board.h"
#include "board_regs.h"

#define LOW_MV 3200u

static uint16_t battery_mv;

void power_init(void)
{
    GPIOA->MODER &= ~(3u << 10);
    GPIOA->MODER |= 1u << 10;      /* PA5 output */
    GPIOA->MODER |= 3u << 8;       /* PA4 analog */
    adc_init();
}

static uint16_t read_battery_mv(void)
{
    return (uint16_t)((adc_read() * 3300u * 2u) / 4095u);
}

void power_poll(void)
{
    static uint32_t last;
    if (millis() - last >= 500) {
        last = millis();
        GPIOA->ODR ^= 1u << 5;
        battery_mv = read_battery_mv();
    }
}

uint8_t power_battery_20mv(void)
{
    uint16_t v = battery_mv / 20;
    return v > 255 ? 255 : (uint8_t)v;
}

int power_battery_low(void)
{
    return battery_mv < LOW_MV;
}
