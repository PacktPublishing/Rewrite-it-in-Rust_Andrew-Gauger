/* Raw sensor values to engineering units, and the shock rule. */
#include "sample.h"

#ifndef HOST_TEST
#include "board.h"
#endif

#define TEMP_FLOOR_CC  5000  /* table starts at -50.00 C */
#define TEMP_SPAN_CC  17500  /* and ends at +125.00 C */

/* Shared with the EXTI8 interrupt. */
static volatile uint16_t last_mg;
static volatile uint16_t peak_mg;
static volatile uint16_t shock_count;
#ifdef ACCEL_WAKE
static volatile bool woke;
#endif

/* Clamp a temperature to the range the cloud accepts. */
int16_t sample_temp_cc(int32_t centi_c)
{
    uint16_t above_floor = (uint16_t)(centi_c + TEMP_FLOOR_CC);
    if (above_floor > TEMP_SPAN_CC) {
        above_floor = TEMP_SPAN_CC;
    }
    return (int16_t)(above_floor - TEMP_FLOOR_CC);
}

static uint16_t magnitude(int16_t v)
{
    return (uint16_t)(v < 0 ? -v : v);
}

void sample_accel(const int16_t xyz[3])
{
    uint16_t mg = 0;
    for (int i = 0; i < 3; i++) {
        if (magnitude(xyz[i]) > mg) {
            mg = magnitude(xyz[i]);
        }
    }
    last_mg = mg;
    if (mg > peak_mg) {
        peak_mg = mg;
    }
    if (mg > SHOCK_LIMIT_MG) {
        shock_count++;
    }
}

/* Read the peak for this report and start a new window. */
uint16_t sample_take_peak(void)
{
    uint16_t p = peak_mg;
    peak_mg = 0;
    return p;
}

bool sample_take_shock(void)
{
    bool shocked = shock_count > 0;
    shock_count = 0;
    return shocked;
}

#ifdef ACCEL_WAKE
/* INT1 fired since the last call: a sample above the threshold. */
bool sample_take_wake(void)
{
    bool w = woke;
    woke = false;
    return w;
}

uint16_t sample_peak(void)
{
    return peak_mg;
}
#endif

#ifndef HOST_TEST
/* INT1 from the accelerometer on PA8. */
void sample_shock_init(void)
{
    exti8_init();
}

void EXTI9_5_IRQHandler(void)
{
    exti8_clear();
#ifdef ACCEL_WAKE
    /* The task reads the sample: I2C belongs to sensor_poll. A
     * shock is then counted at SHOCK_LIMIT_MG, by sample_accel. */
    woke = true;
    return;
#endif
    shock_count++;
    if (last_mg > peak_mg) {
        peak_mg = last_mg;
    }
}
#endif
