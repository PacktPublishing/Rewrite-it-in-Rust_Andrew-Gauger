/* cairn-kernel on the STM32L476RG. */
MEMORY
{
  /* Bank 1. Bank 2, at 0x08080000, is V1's update staging area. */
  FLASH : ORIGIN = 0x08000000, LENGTH = 512K
  /* 64 KB of SRAM1, as the book's device has. The
     first 2 KB hold V1's modules, and the last 256 bytes of
     those the panic record; the rest is the kernel's. */
  V1RAM : ORIGIN = 0x20000000, LENGTH = 1792
  PANIC : ORIGIN = 0x20000700, LENGTH = 256
  RAM   : ORIGIN = 0x20000800, LENGTH = 62K
}

/* One MPU region per V1 module, at the addresses src/fence.rs
   names. A region's size is a power of two, and it starts at a
   multiple of its size (PM0214, 4.2). The kernel zeroes them. */
SECTIONS
{
  .v1_ringlog 0x20000000 (NOLOAD) : {
    *libcairn_v1.a:ringlog.o(.bss .bss.*)
  } > V1RAM
  .v1_nmea 0x20000200 (NOLOAD) : {
    *libcairn_v1.a:nmea.o(.bss .bss.*)
  } > V1RAM
  .v1_sensor 0x20000300 (NOLOAD) : {
    *libcairn_v1.a:app.o(.bss .bss.*)
    *libcairn_v1.a:sample.o(.bss .bss.*)
    *libcairn_v1.a:iis2dlpc.o(.bss .bss.*)
    *libcairn_v1.a:sht40.o(.bss .bss.*)
    *libcairn_v1.a:frame.o(.bss .bss.*)
  } > V1RAM
  .v1_power 0x20000320 (NOLOAD) : {
    *libcairn_v1.a:power.o(.bss .bss.*)
  } > V1RAM
  /* rx_buf is the last 64 bytes of radio's region, and ota's region
     starts at the next byte: V1's layout, kept on purpose. */
  .v1_rx_buf 0x200003C0 (NOLOAD) : {
    *libcairn_v1.a:radio.o(.bss.rx_buf)
  } > V1RAM
  .v1_radio 0x20000380 (NOLOAD) : {
    *libcairn_v1.a:radio.o(.bss .bss.*)
  } > V1RAM
  .v1_ota 0x20000400 (NOLOAD) : {
    *libcairn_v1.a:ota.o(.bss .bss.*)
  } > V1RAM
}

/* The panic record (src/panic.rs). NOLOAD and outside .bss: the
   startup code never zeroes it, so it outlives a reset. One fixed
   address, so a different image still finds it. */
SECTIONS
{
  .panic (NOLOAD) : { KEEP(*(.panic)) } > PANIC
}

ASSERT(SIZEOF(.v1_ringlog) <= 512, "ringlog outgrew its region")
ASSERT(SIZEOF(.v1_nmea) <= 256, "nmea outgrew its region")
ASSERT(SIZEOF(.v1_sensor) <= 32, "the sensor modules outgrew theirs")
ASSERT(SIZEOF(.v1_power) <= 32, "power outgrew its region")
ASSERT(SIZEOF(.v1_radio) <= 64, "radio's data runs into rx_buf")
ASSERT(SIZEOF(.v1_ota) <= 32, "ota outgrew its region")
ASSERT(ota_state == rx_buf + 64, "ota_state must follow rx_buf")
