/* Cairn Systems sensor firmware, V1. */
#include "app.h"
#include "board.h"
#include "power.h"
#include "radio.h"
#include "timeline.h"

void HardFault_Handler(void)
{
    while (1) {
    }
}

int main(void)
{
    board_init();
    app_init();
    tl_state("run16");      /* HSI16, and nothing ever changes it (D5) */

    while (1) {
        sensor_poll();
        radio_poll();
        power_poll();
        tl_loop();
    }
}
