/* Clocks, pins, SysTick, I2C1 and USART2 on the NUCLEO-L476RG.
 * The core runs from the 16 MHz internal oscillator (HSI16), as the
 * F446RE build does, so every timing constant carries over. The L4
 * resets onto its 4 MHz MSI, so the clock is switched here. */
#include "board.h"
#include "board_regs.h"

#define PCLK_HZ        16000000u
#define I2C_TIMEOUT_MS 10u

/* 100 kHz at a 16 MHz I2C clock: PRESC 3, SCLDEL 4, SDADEL 2,
 * SCLH 0xF, SCLL 0x13 (RM0351 Rev 11, Table 241). */
#define I2C_TIMING     0x30420F13u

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

static void clock_init(void)
{
    RCC->CR |= RCC_CR_HSION;
    while (!(RCC->CR & RCC_CR_HSIRDY)) {
    }
    RCC->CFGR = (RCC->CFGR & ~RCC_CFGR_SW) | RCC_CFGR_SW_HSI;
    while ((RCC->CFGR & RCC_CFGR_SWS) != RCC_CFGR_SWS_HSI) {
    }
}

static void i2c1_init(void)
{
    RCC->APB1ENR1 |= RCC_APB1ENR1_I2C1EN;
    GPIOB->OTYPER |= (1u << 8) | (1u << 9); /* open drain */
    pin_af(GPIOB, 8, 4);                    /* SCL */
    pin_af(GPIOB, 9, 4);                    /* SDA */

    I2C1->CR1 &= ~I2C_CR1_PE;
    I2C1->TIMINGR = I2C_TIMING;
    I2C1->CR1 |= I2C_CR1_PE;
}

static void usart2_init(void)
{
    RCC->APB1ENR1 |= RCC_APB1ENR1_USART2EN;
    pin_af(GPIOA, 2, 7);
    pin_af(GPIOA, 3, 7);
    USART2->BRR = (PCLK_HZ + 115200u / 2u) / 115200u;
    USART2->CR1 = USART_CR1_UE | USART_CR1_TE | USART_CR1_RE
                | USART_CR1_RXNEIE;
    NVIC_EnableIRQ(USART2_IRQn);
}

void board_init(void)
{
    clock_init();
    RCC->AHB2ENR |= RCC_AHB2ENR_GPIOAEN | RCC_AHB2ENR_GPIOBEN;
    SysTick_Config(PCLK_HZ / 1000u);
    i2c1_init();
    usart2_init();
}

void uart2_write(const uint8_t *buf, size_t n)
{
    for (size_t i = 0; i < n; i++) {
        while (!(USART2->ISR & USART_ISR_TXE)) {
        }
        USART2->TDR = buf[i];
    }
}

/* Wait for a flag in ISR. False on a NACK or a timeout. */
static bool i2c_wait(uint32_t flag)
{
    uint32_t start = millis();
    while (!(I2C1->ISR & flag)) {
        if ((I2C1->ISR & I2C_ISR_NACKF)
            || millis() - start > I2C_TIMEOUT_MS) {
            I2C1->CR2 |= I2C_CR2_STOP;
            while (millis() - start <= I2C_TIMEOUT_MS
                   && !(I2C1->ISR & I2C_ISR_STOPF)) {
            }
            I2C1->ICR = I2C_ICR_STOPCF | I2C_ICR_NACKCF;
            I2C1->ISR = I2C_ISR_TXE; /* flush a byte left in TXDR */
            return false;
        }
    }
    return true;
}

/* The L4 counts bytes in hardware and ends the transfer by itself
 * (AUTOEND), so write and read are one sequence each. */
static bool i2c_end(void)
{
    if (!i2c_wait(I2C_ISR_STOPF)) {
        return false;
    }
    I2C1->ICR = I2C_ICR_STOPCF;
    return true;
}

bool i2c_write(uint8_t addr, const uint8_t *buf, size_t n)
{
    I2C1->CR2 = ((uint32_t)addr << 1)
              | ((uint32_t)n << I2C_CR2_NBYTES_Pos)
              | I2C_CR2_AUTOEND | I2C_CR2_START;
    for (size_t i = 0; i < n; i++) {
        if (!i2c_wait(I2C_ISR_TXIS)) {
            return false;
        }
        I2C1->TXDR = buf[i];
    }
    return i2c_end();
}

bool i2c_write_reg(uint8_t addr, uint8_t reg, uint8_t value)
{
    uint8_t buf[2] = { reg, value };
    return i2c_write(addr, buf, sizeof buf);
}

bool i2c_read(uint8_t addr, uint8_t *buf, size_t n)
{
    I2C1->CR2 = ((uint32_t)addr << 1) | I2C_CR2_RD_WRN
              | ((uint32_t)n << I2C_CR2_NBYTES_Pos)
              | I2C_CR2_AUTOEND | I2C_CR2_START;
    for (size_t i = 0; i < n; i++) {
        if (!i2c_wait(I2C_ISR_RXNE)) {
            return false;
        }
        buf[i] = (uint8_t)I2C1->RXDR;
    }
    return i2c_end();
}

/* UART4 receive on PA1, 9600 baud. */
void uart4_init(void)
{
    RCC->APB1ENR1 |= RCC_APB1ENR1_UART4EN;
    pin_af(GPIOA, 1, 8);
    UART4->BRR = (PCLK_HZ + 9600u / 2u) / 9600u;
    UART4->CR1 = USART_CR1_UE | USART_CR1_RE | USART_CR1_RXNEIE;
    NVIC_EnableIRQ(UART4_IRQn);
}

/* INT1 from the accelerometer on PA8. */
void exti8_init(void)
{
    RCC->APB2ENR |= RCC_APB2ENR_SYSCFGEN;
    GPIOA->MODER &= ~(3u << 16);                /* input: L4 pins reset analog */
    SYSCFG->EXTICR[2] &= ~SYSCFG_EXTICR3_EXTI8; /* port A */
    EXTI->IMR1 |= EXTI_IMR1_IM8;
    EXTI->RTSR1 |= EXTI_RTSR1_RT8;
    NVIC_EnableIRQ(EXTI9_5_IRQn);
}

void exti8_clear(void)
{
    EXTI->PR1 = EXTI_PR1_PIF8;
}

/* The battery divider on PA4, ADC1 channel 9. */
void adc_init(void)
{
    RCC->AHB2ENR |= RCC_AHB2ENR_ADCEN;
    RCC->CCIPR |= RCC_CCIPR_ADCSEL;          /* clock from SYSCLK */
    GPIOA->ASCR |= GPIO_ASCR_ASC4;           /* PA4 to the ADC (L47x) */
    ADC1->CR &= ~ADC_CR_DEEPPWD;
    ADC1->CR |= ADC_CR_ADVREGEN;
    delay_ms(1);                             /* regulator start-up */
    ADC1->CR |= ADC_CR_ADCAL;
    while (ADC1->CR & ADC_CR_ADCAL) {
    }
    ADC1->ISR = ADC_ISR_ADRDY;
    ADC1->CR |= ADC_CR_ADEN;
    while (!(ADC1->ISR & ADC_ISR_ADRDY)) {
    }
    ADC1->SMPR1 |= 7u << ADC_SMPR1_SMP9_Pos; /* longest sample */
    ADC1->SQR1 = 9u << ADC_SQR1_SQ1_Pos;     /* one conversion */
}

uint16_t adc_read(void)
{
    ADC1->CR |= ADC_CR_ADSTART;
    while (!(ADC1->ISR & ADC_ISR_EOC)) {
    }
    return (uint16_t)ADC1->DR;
}
