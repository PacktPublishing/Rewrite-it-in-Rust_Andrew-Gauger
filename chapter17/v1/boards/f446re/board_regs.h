/* What the modules need from the NUCLEO-F446RE's registers. */
#ifndef BOARD_REGS_H
#define BOARD_REGS_H

#include "stm32f4xx.h"

#define APP_BASE      0x08000000u   /* sectors 0-5, 256 KB */
#define STAGING_BASE  0x08040000u   /* sector 6 */
#define STAGING_SIZE  0x00020000u

static inline int uart_rx_pending(USART_TypeDef *u)
{
    return (u->SR & (USART_SR_RXNE | USART_SR_ORE)) != 0;
}

static inline uint8_t uart_rx_byte(USART_TypeDef *u)
{
    return (uint8_t)u->DR;
}

#endif
