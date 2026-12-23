/* Flash on the STM32F446RE: 128 KB sectors at the top, byte
 * programming. The application is sectors 0-5, staging is sector 6. */
#include "flash.h"

#include "board_regs.h"

#define APP_SECTORS   6u
#define STAGING_SECT  6u

static void flash_wait(void)
{
    while (FLASH->SR & FLASH_SR_BSY) {
    }
}

void flash_unlock(void)
{
    if (FLASH->CR & FLASH_CR_LOCK) {
        FLASH->KEYR = 0x45670123u;
        FLASH->KEYR = 0xCDEF89ABu;
    }
}

void flash_erase_staging(void)
{
    flash_wait();
    FLASH->CR = FLASH_CR_SER | (STAGING_SECT << FLASH_CR_SNB_Pos);
    FLASH->CR |= FLASH_CR_STRT;
    flash_wait();
    FLASH->CR &= ~FLASH_CR_SER;
}

void flash_program(uint32_t addr, const uint8_t *p, size_t n)
{
    flash_wait();
    FLASH->CR = FLASH_CR_PG; /* one byte at a time */
    for (size_t i = 0; i < n; i++) {
        *(volatile uint8_t *)(addr + i) = p[i];
        flash_wait();
    }
    FLASH->CR &= ~FLASH_CR_PG;
}

/* Runs from RAM, because it erases the flash the program is in.
 * It must not call anything that lives in flash. */
__attribute__((section(".RamFunc"), noinline, long_call, noreturn))
void flash_apply_image(uint32_t len)
{
    __disable_irq();
    for (uint32_t s = 0; s < APP_SECTORS; s++) {
        while (FLASH->SR & FLASH_SR_BSY) {
        }
        FLASH->CR = FLASH_CR_SER | (s << FLASH_CR_SNB_Pos);
        FLASH->CR |= FLASH_CR_STRT;
    }
    while (FLASH->SR & FLASH_SR_BSY) {
    }
    FLASH->CR = FLASH_CR_PG;
    volatile const uint8_t *from = (const uint8_t *)STAGING_BASE;
    volatile uint8_t *to = (uint8_t *)APP_BASE;
    for (uint32_t i = 0; i < len; i++) {
        to[i] = from[i];
        while (FLASH->SR & FLASH_SR_BSY) {
        }
    }
    __DSB();
    SCB->AIRCR = (0x5FAu << SCB_AIRCR_VECTKEY_Pos)
               | SCB_AIRCR_SYSRESETREQ_Msk;
    for (;;) {
    }
}
