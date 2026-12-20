/* V1's application, without its superloop. */
#ifndef APP_H
#define APP_H

void app_init(void);    /* everything board_init leaves to the modules */
void sensor_poll(void); /* GPS, accelerometer every 20 ms, a report every 10 s */

#endif
