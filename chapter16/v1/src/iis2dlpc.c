/* ST IIS2DLPC accelerometer: 50 Hz, low-power mode 1, +/-4 g,
 * wake-up interrupt on INT1. Register values from DS12249. */
#include "iis2dlpc.h"
#include "board.h"

#define ADDR            0x18u /* SA0 tied to GND */
#define WHO_AM_I        0x0Fu
#define WHO_AM_I_VALUE  0x44u
#define CTRL1           0x20u
#define CTRL2           0x21u
#define CTRL4_INT1      0x23u
#define CTRL6           0x25u
#define OUT_X_L         0x28u
#define WAKE_UP_THS     0x34u
#define CTRL7           0x3Fu

static bool read_regs(uint8_t reg, uint8_t *buf, size_t n)
{
    return i2c_write(ADDR, &reg, 1) && i2c_read(ADDR, buf, n);
}

bool iis2dlpc_init(void)
{
    uint8_t id = 0;
    if (!read_regs(WHO_AM_I, &id, 1) || id != WHO_AM_I_VALUE) {
        return false;
    }
    return i2c_write_reg(ADDR, CTRL2, 0x0C)       /* BDU, auto-inc */
        && i2c_write_reg(ADDR, CTRL6, 0x10)       /* +/-4 g */
        && i2c_write_reg(ADDR, CTRL1, 0x40)       /* 50 Hz, LP1 */
        && i2c_write_reg(ADDR, WAKE_UP_THS, 0x08) /* 500 mg */
        && i2c_write_reg(ADDR, CTRL4_INT1, 0x20)  /* wake-up */
        && i2c_write_reg(ADDR, CTRL7, 0x20);      /* interrupts */
}

bool iis2dlpc_read_mg(int16_t xyz[3])
{
    uint8_t raw[6];
    if (!read_regs(OUT_X_L, raw, sizeof raw)) {
        return false;
    }
    for (int i = 0; i < 3; i++) {
        int16_t v = (int16_t)(raw[2 * i] | (raw[2 * i + 1] << 8));
        /* 12 bits, left justified; 1.952 mg per digit */
        xyz[i] = (int16_t)(((v >> 4) * 1952) / 1000);
    }
    return true;
}
