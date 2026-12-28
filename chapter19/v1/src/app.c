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
#include "timeline.h"

/* The accelerometer poll. The Makefile's ACCEL_MS overrides it. */
#ifndef ACCEL_MS
#define ACCEL_MS   20u
#endif
/* A reading and a frame. Cairn's units read every 10 minutes; the
 * bench builds with 10 s unless the Makefile is given REPORT_MS. */
#ifndef REPORT_MS
#define REPORT_MS  10000u
#endif
#define STALE_MIN  10u

static void report(void)
{
    const nmea_fix_t *fix = nmea_fix();
    reading_t r = { 0 };

    r.timestamp = millis() / 1000;
    sht40_read(&r.temp_cc, &r.rh_cp);
    r.peak_mg = sample_take_peak();
#ifdef ACCEL_WAKE
    iis2dlpc_wake_at(SHOCK_FLOOR_MG); /* a new window: back down */
#endif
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
#ifdef ACCEL_WAKE
    /* The ratchet: no poll. The accelerometer wakes us for a sample
     * at the customer's floor or above the peak so far, and the
     * threshold moves a step (62.5 mg) past each new peak. */
    (void)last_accel;
    if (sample_take_wake()) {
        int16_t xyz[3];
        tl_event("accel_wake");
        if (iis2dlpc_read_mg(xyz)) {
            sample_accel(xyz);
        }
        uint32_t next = sample_peak() + 63u;
        iis2dlpc_wake_at(next < SHOCK_FLOOR_MG ? SHOCK_FLOOR_MG
                                               : (uint16_t)next);
    }
#else
    if (millis() - last_accel >= ACCEL_MS) {
        int16_t xyz[3];
        last_accel = millis();
        if (iis2dlpc_read_mg(xyz)) {
            sample_accel(xyz);
        }
    }
#endif
    if (millis() - last_report >= REPORT_MS) {
#ifdef ACCEL_WAKE
        /* The kernel calls once a second here, so a reading can run
         * up to a second late. Count from when it was due, so the
         * next interval is that much shorter and the lateness never
         * adds up. More than a whole interval behind: start over. */
        last_report += REPORT_MS;
        if (millis() - last_report >= REPORT_MS) {
            last_report = millis();
        }
#else
        last_report = millis();
#endif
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
