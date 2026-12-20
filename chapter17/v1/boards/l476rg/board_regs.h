/* What the modules need from the NUCLEO-L476RG's registers. */
#ifndef BOARD_REGS_H
#define BOARD_REGS_H

#include "stm32l4xx.h"

#define APP_BASE      0x08000000u   /* bank 1, pages 0-127 */
#define STAGING_BASE  0x08080000u   /* bank 2, pages 0-63 */
#define STAGING_SIZE  0x00020000u

static inline int uart_rx_pending(USART_TypeDef *u)
{
    return (u->ISR & (USART_ISR_RXNE | USART_ISR_ORE)) != 0;
}

/* Reading RDR clears RXNE. An overrun needs its own clear. */
static inline uint8_t uart_rx_byte(USART_TypeDef *u)
{
    uint8_t c = (uint8_t)u->RDR;
    u->ICR = USART_ICR_ORECF;
    return c;
}

#endif
