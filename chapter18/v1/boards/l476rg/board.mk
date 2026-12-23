# NUCLEO-L476RG: the Part III bench board.
CHIP      = STM32L476RGTx
DEFS      = -DSTM32L476xx
LDSCRIPT  = boards/l476rg/stm32l476rg.ld
BOARD_C   = board flash system_stm32l4xx
STARTUP   = startup_stm32l476xx
