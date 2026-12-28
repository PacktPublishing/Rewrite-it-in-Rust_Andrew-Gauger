/* Over-the-air update. The new image is staged in a second flash
 * region, then copied over the only application slot. Where the
 * regions are, and how flash is erased and written, belongs to the
 * board, in its flash.c. */
#include "ota.h"

#include "board_regs.h"
#include "flash.h"

typedef struct {
    uint32_t write_addr; /* where the next chunk goes */
    uint32_t received;
    uint32_t active;
} ota_state_t;

ota_state_t ota_state;

void ota_handle(const uint8_t *msg, size_t len)
{
    if (len == 0) {
        return;
    }
    switch (msg[0]) {
    case 'B':
        flash_unlock();
        flash_erase_staging();
        ota_state.write_addr = STAGING_BASE;
        ota_state.received = 0;
        ota_state.active = 1;
        break;
    case 'D':
        if (ota_state.active) {
            flash_program(ota_state.write_addr, msg + 1, len - 1);
            ota_state.write_addr += len - 1;
            ota_state.received += len - 1;
        }
        break;
    case 'E':
        if (ota_state.active && ota_state.received > 0
            && ota_state.received <= STAGING_SIZE) {
            flash_apply_image(ota_state.received);
        }
        break;
    default:
        break;
    }
}
