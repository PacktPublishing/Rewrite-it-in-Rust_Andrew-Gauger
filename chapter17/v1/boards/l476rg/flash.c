/* Flash on the STM32L476RG: two banks of 2 KB pages, programmed 64
 * bits at a time. The application is bank 1 pages 0-127, staging is
 * the first 64 pages of bank 2. A chunk's length must be a multiple
 * of 8 bytes, except the last (the gateway sends 120). */
#include "flash.h"

#include <string.h>

#include "board_regs.h"

#define APP_PAGES      128u
#define STAGING_PAGES  64u

#define SR_ERRORS (FLASH_SR_PROGERR | FLASH_SR_WRPERR | FLASH_SR_PGAERR \
                 | FLASH_SR_SIZERR | FLASH_SR_PGSERR | FLASH_SR_MISERR \
                 | FLASH_SR_FASTERR | FLASH_SR_OPERR | FLASH_SR_EOP)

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
    for (uint32_t pg = 0; pg < STAGING_PAGES; pg++) {
        flash_wait();
        FLASH->SR = SR_ERRORS;
        FLASH->CR = FLASH_CR_PER | FLASH_CR_BKER
                  | (pg << FLASH_CR_PNB_Pos);
        FLASH->CR |= FLASH_CR_STRT;
    }
    flash_wait();
    FLASH->CR &= ~(FLASH_CR_PER | FLASH_CR_BKER);
}

void flash_program(uint32_t addr, const uint8_t *p, size_t n)
{
    flash_wait();
    FLASH->SR = SR_ERRORS;
    FLASH->CR = FLASH_CR_PG;
    for (size_t i = 0; i < n; i += 8) {
        uint32_t w[2] = { 0xFFFFFFFFu, 0xFFFFFFFFu };
        memcpy(w, p + i, n - i < 8 ? n - i : 8);
        *(volatile uint32_t *)(addr + i) = w[0];
        *(volatile uint32_t *)(addr + i + 4) = w[1];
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
    for (uint32_t pg = 0; pg < APP_PAGES; pg++) {
        while (FLASH->SR & FLASH_SR_BSY) {
        }
        FLASH->CR = FLASH_CR_PER | (pg << FLASH_CR_PNB_Pos);
        FLASH->CR |= FLASH_CR_STRT;
    }
    while (FLASH->SR & FLASH_SR_BSY) {
    }
    FLASH->CR = FLASH_CR_PG;
    volatile const uint32_t *from = (const uint32_t *)STAGING_BASE;
    volatile uint32_t *to = (uint32_t *)APP_BASE;
    for (uint32_t i = 0; i < (len + 3) / 4; i += 2) {
        to[i] = from[i];
        to[i + 1] = from[i + 1];
        while (FLASH->SR & FLASH_SR_BSY) {
        }
    }
    __DSB();
    SCB->AIRCR = (0x5FAu << SCB_AIRCR_VECTKEY_Pos)
               | SCB_AIRCR_SYSRESETREQ_Msk;
    for (;;) {
    }
}
