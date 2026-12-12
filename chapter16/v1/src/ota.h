/* Over-the-air update: 'B' begin, 'D' data, 'E' end. */
#ifndef OTA_H
#define OTA_H

#include <stddef.h>
#include <stdint.h>

#define OTA_MSG_MAX 128 /* longest message the protocol allows */

void ota_handle(const uint8_t *msg, size_t len);

#endif
