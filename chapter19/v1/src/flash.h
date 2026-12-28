/* Flash for the update path. One implementation per board. */
#ifndef FLASH_H
#define FLASH_H

#include <stddef.h>
#include <stdint.h>

void flash_unlock(void);
void flash_erase_staging(void);
void flash_program(uint32_t addr, const uint8_t *p, size_t n);

/* Erases the application slot, copies the staged image over it, and
 * resets. It runs from RAM, because it erases the flash it lives in. */
void flash_apply_image(uint32_t len) __attribute__((noreturn));

#endif
