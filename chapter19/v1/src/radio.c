/* The "modem" on USART2: frames out, update messages in.
 * Incoming data arrives as  +IPD,<length>:<bytes>  */
#include "radio.h"
#include "timeline.h"

#include <stdint.h>

#include "board.h"
#include "frame.h"
#include "ota.h"
#include "ringlog.h"
#include "board_regs.h"

#define RX_BUF_LEN 64

volatile uint8_t rx_buf[RX_BUF_LEN] __attribute__((aligned(4)));

static volatile unsigned rx_len;
static volatile int      rx_ready;

static void radio_rx_byte(uint8_t c)
{
    static const char prefix[] = "+IPD,";
    static unsigned matched, expect, index;
    static int in_data;

    if (rx_ready) {
        return; /* the last message hasn't been handled yet */
    }
    if (in_data) {
        if (index < OTA_MSG_MAX) {
            rx_buf[index] = c;
        }
        if (++index == expect) {
            in_data = 0;
            rx_len = expect;
            rx_ready = 1;
        }
    } else if (matched < sizeof prefix - 1) {
        matched = (c == prefix[matched]) ? matched + 1
                : (c == prefix[0]);
        expect = 0;
    } else if (c >= '0' && c <= '9' && expect <= OTA_MSG_MAX) {
        expect = expect * 10 + (c - '0');
    } else {
        in_data = (c == ':' && expect > 0 && expect <= OTA_MSG_MAX);
        index = 0;
        matched = 0;
    }
}

void USART2_IRQHandler(void)
{
    if (uart_rx_pending(USART2)) {
        radio_rx_byte(uart_rx_byte(USART2));
    }
}

void radio_poll(void)
{
    static uint16_t sequence;
    reading_t r;
    uint8_t frame[FRAME_LEN];

    if (rx_ready) {
        ota_handle((const uint8_t *)rx_buf, rx_len);
        rx_ready = 0;
        uart2_write((const uint8_t *)"OK\r\n", 4);
    }
    if (ringlog_pop(&r)) {
        frame_pack(&r, sequence++, frame);
        uart2_write(frame, sizeof frame);
        tl_event("report");
    }
}
