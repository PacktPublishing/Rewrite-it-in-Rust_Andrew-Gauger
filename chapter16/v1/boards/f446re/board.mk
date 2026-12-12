# NUCLEO-F446RE: the board Cairn shipped V1 on.
CHIP      = STM32F446RETx
DEFS      = -DSTM32F446xx
LDSCRIPT  = boards/f446re/stm32f446re.ld
BOARD_C   = board flash system_stm32f4xx
STARTUP   = startup_stm32f446xx
