/* V1's application: what the superloop does, apart from the loop.
 * main.c runs it on the bare board; a kernel can call it instead. */
#include "app.h"

#include "board.h"
#include "iis2dlpc.h"
#include "nmea.h"
#include "power.h"
#include "radio.h"
#include "reading.h"
#include "ringlog.h"
#include "sample.h"
#include "sht40.h"

#define ACCEL_MS   20u
#define REPORT_MS  10000u
#define STALE_MIN  10u

static void report(void)
{
    const nmea_fix_t *fix = nmea_fix();
    reading_t r = { 0 };

    r.timestamp = millis() / 1000;
    sht40_read(&r.temp_cc, &r.rh_cp);
    r.peak_mg = sample_take_peak();
    r.batt_20mv = power_battery_20mv();
    r.lat_e7 = fix->lat_e7;
    r.lon_e7 = fix->lon_e7;
    r.sats = fix->sats;
    r.fix_age_min = 255;
    if (fix->ever) {
        uint32_t age = (millis() - fix->at_ms) / 60000;
        r.fix_age_min = age > 254 ? 254 : (uint8_t)age;
    }
    if (sample_take_shock()) {
        r.flags |= FLAG_SHOCK;
    }
    if (power_battery_low()) {
        r.flags |= FLAG_LOW_BATTERY;
    }
    if (r.fix_age_min > STALE_MIN) {
        r.flags |= FLAG_GPS_STALE;
    }
    ringlog_push(&r);
}

void sensor_poll(void)
{
    static uint32_t last_accel, last_report;

    nmea_poll();
    if (millis() - last_accel >= ACCEL_MS) {
        int16_t xyz[3];
        last_accel = millis();
        if (iis2dlpc_read_mg(xyz)) {
            sample_accel(xyz);
        }
    }
    if (millis() - last_report >= REPORT_MS) {
        last_report = millis();
        report();
    }
}

void app_init(void)
{
    power_init();
    nmea_init();
    iis2dlpc_init();
    sample_shock_init();
}
