/* Clocks, pins, SysTick, I2C1 and USART2 on the NUCLEO-F446RE.
 * The core runs from the 16 MHz internal oscillator (reset default),
 * so APB1 is 16 MHz too. */
#include "board.h"
#include "board_regs.h"

#define PCLK_HZ    16000000u
#define I2C_TIMEOUT_MS 10u

static volatile uint32_t ticks;

void SysTick_Handler(void)
{
    ticks++;
}

uint32_t millis(void)
{
    return ticks;
}

void delay_ms(uint32_t ms)
{
    uint32_t start = ticks;
    while (ticks - start < ms) {
    }
}

static void pin_af(GPIO_TypeDef *port, unsigned pin, unsigned af)
{
    port->MODER &= ~(3u << (pin * 2));
    port->MODER |= 2u << (pin * 2);
    port->AFR[pin / 8] &= ~(0xFu << ((pin % 8) * 4));
    port->AFR[pin / 8] |= af << ((pin % 8) * 4);
}

static void i2c1_init(void)
{
    RCC->APB1ENR |= RCC_APB1ENR_I2C1EN;
    GPIOB->OTYPER |= (1u << 8) | (1u << 9); /* open drain */
    pin_af(GPIOB, 8, 4);                    /* SCL */
    pin_af(GPIOB, 9, 4);                    /* SDA */

    I2C1->CR1 = I2C_CR1_SWRST;
    I2C1->CR1 = 0;
    I2C1->CR2 = PCLK_HZ / 1000000u;
    I2C1->CCR = PCLK_HZ / (2u * 100000u);   /* 100 kHz */
    I2C1->TRISE = PCLK_HZ / 1000000u + 1u;
    I2C1->CR1 = I2C_CR1_PE;
}

static void usart2_init(void)
{
    RCC->APB1ENR |= RCC_APB1ENR_USART2EN;
    pin_af(GPIOA, 2, 7);
    pin_af(GPIOA, 3, 7);
    USART2->BRR = (PCLK_HZ + 115200u / 2u) / 115200u;
    USART2->CR1 = USART_CR1_UE | USART_CR1_TE | USART_CR1_RE
                | USART_CR1_RXNEIE;
    NVIC_EnableIRQ(USART2_IRQn);
}

void board_init(void)
{
    RCC->AHB1ENR |= RCC_AHB1ENR_GPIOAEN | RCC_AHB1ENR_GPIOBEN;
    SysTick_Config(PCLK_HZ / 1000u);
    i2c1_init();
    usart2_init();
}

void uart2_write(const uint8_t *buf, size_t n)
{
    for (size_t i = 0; i < n; i++) {
        while (!(USART2->SR & USART_SR_TXE)) {
        }
        USART2->DR = buf[i];
    }
}

/* Wait for a flag in SR1. False on a NACK or a timeout. */
static bool i2c_wait(uint32_t flag)
{
    uint32_t start = millis();
    while (!(I2C1->SR1 & flag)) {
        if ((I2C1->SR1 & I2C_SR1_AF)
            || millis() - start > I2C_TIMEOUT_MS) {
            I2C1->SR1 &= ~I2C_SR1_AF;
            I2C1->CR1 |= I2C_CR1_STOP;
            return false;
        }
    }
    return true;
}

static bool i2c_start(uint8_t addr_rw)
{
    I2C1->CR1 |= I2C_CR1_START;
    if (!i2c_wait(I2C_SR1_SB)) {
        return false;
    }
    I2C1->DR = addr_rw;
    return i2c_wait(I2C_SR1_ADDR);
}

static void i2c_clear_addr(void)
{
    (void)I2C1->SR1;
    (void)I2C1->SR2;
}

bool i2c_write(uint8_t addr, const uint8_t *buf, size_t n)
{
    if (!i2c_start((uint8_t)(addr << 1))) {
        return false;
    }
    i2c_clear_addr();
    for (size_t i = 0; i < n; i++) {
        if (!i2c_wait(I2C_SR1_TXE)) {
            return false;
        }
        I2C1->DR = buf[i];
    }
    if (!i2c_wait(I2C_SR1_BTF)) {
        return false;
    }
    I2C1->CR1 |= I2C_CR1_STOP;
    return true;
}

bool i2c_write_reg(uint8_t addr, uint8_t reg, uint8_t value)
{
    uint8_t buf[2] = { reg, value };
    return i2c_write(addr, buf, sizeof buf);
}

/* The F4's receive sequence differs for 1, 2 and 3+ bytes
 * (reference manual, "master receiver"). */
bool i2c_read(uint8_t addr, uint8_t *buf, size_t n)
{
    I2C1->CR1 &= ~I2C_CR1_POS;
    I2C1->CR1 |= I2C_CR1_ACK;
    if (!i2c_start((uint8_t)((addr << 1) | 1u))) {
        return false;
    }

    if (n == 1) {
        I2C1->CR1 &= ~I2C_CR1_ACK;
        i2c_clear_addr();
        I2C1->CR1 |= I2C_CR1_STOP;
        if (!i2c_wait(I2C_SR1_RXNE)) {
            return false;
        }
        buf[0] = (uint8_t)I2C1->DR;
        return true;
    }

    if (n == 2) {
        I2C1->CR1 |= I2C_CR1_POS;
        i2c_clear_addr();
        I2C1->CR1 &= ~I2C_CR1_ACK;
        if (!i2c_wait(I2C_SR1_BTF)) {
            return false;
        }
        I2C1->CR1 |= I2C_CR1_STOP;
        buf[0] = (uint8_t)I2C1->DR;
        buf[1] = (uint8_t)I2C1->DR;
        return true;
    }

    i2c_clear_addr();
    size_t i = 0;
    while (n - i > 3) {
        if (!i2c_wait(I2C_SR1_RXNE)) {
            return false;
        }
        buf[i++] = (uint8_t)I2C1->DR;
    }
    if (!i2c_wait(I2C_SR1_BTF)) {
        return false;
    }
    I2C1->CR1 &= ~I2C_CR1_ACK;
    buf[i++] = (uint8_t)I2C1->DR;
    if (!i2c_wait(I2C_SR1_BTF)) {
        return false;
    }
    I2C1->CR1 |= I2C_CR1_STOP;
    buf[i++] = (uint8_t)I2C1->DR;
    buf[i] = (uint8_t)I2C1->DR;
    return true;
}

/* UART4 receive on PA1, 9600 baud. */
void uart4_init(void)
{
    RCC->APB1ENR |= RCC_APB1ENR_UART4EN;
    GPIOA->MODER &= ~(3u << 2);
    GPIOA->MODER |= 2u << 2;
    GPIOA->AFR[0] &= ~(0xFu << 4);
    GPIOA->AFR[0] |= 8u << 4;
    UART4->BRR = (PCLK_HZ + 9600u / 2u) / 9600u;
    UART4->CR1 = USART_CR1_UE | USART_CR1_RE | USART_CR1_RXNEIE;
    NVIC_EnableIRQ(UART4_IRQn);
}

/* INT1 from the accelerometer on PA8. */
void exti8_init(void)
{
    RCC->APB2ENR |= RCC_APB2ENR_SYSCFGEN;
    SYSCFG->EXTICR[2] &= ~SYSCFG_EXTICR3_EXTI8; /* port A */
    EXTI->IMR |= EXTI_IMR_MR8;
    EXTI->RTSR |= EXTI_RTSR_TR8;
    NVIC_EnableIRQ(EXTI9_5_IRQn);
}

void exti8_clear(void)
{
    EXTI->PR = EXTI_PR_PR8;
}

/* The battery divider on PA4, ADC1 channel 4. */
void adc_init(void)
{
    RCC->APB2ENR |= RCC_APB2ENR_ADC1EN;
    ADC1->SMPR2 = 7u << 12;        /* channel 4, longest sample */
    ADC1->SQR3 = 4u;
    ADC1->CR2 = ADC_CR2_ADON;
}

uint16_t adc_read(void)
{
    ADC1->CR2 |= ADC_CR2_SWSTART;
    while (!(ADC1->SR & ADC_SR_EOC)) {
    }
    return (uint16_t)ADC1->DR;
}
