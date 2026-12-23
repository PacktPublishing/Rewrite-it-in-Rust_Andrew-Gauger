/* Clocks, pins, SysTick, I2C1 and USART2. One implementation per
 * board, in boards/. */
#ifndef BOARD_H
#define BOARD_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

void     board_init(void);
uint32_t millis(void);
void     delay_ms(uint32_t ms);

bool i2c_write(uint8_t addr, const uint8_t *buf, size_t n);
bool i2c_read(uint8_t addr, uint8_t *buf, size_t n);
bool i2c_write_reg(uint8_t addr, uint8_t reg, uint8_t value);

void uart2_write(const uint8_t *buf, size_t n);

/* The GPS port, the shock interrupt, and the battery divider. */
void     uart4_init(void);
void     exti8_init(void);
void     exti8_clear(void);
void     adc_init(void);
uint16_t adc_read(void);

#endif
