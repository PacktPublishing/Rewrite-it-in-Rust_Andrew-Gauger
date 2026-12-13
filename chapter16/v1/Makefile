# Cairn Systems sensor firmware, V1.
#
#   make                  the L476RG bench board (default)
#   make BOARD=f446re     the F446RE it shipped on (builds, no bench)
#   make TIMELINE=1       adds the bench's timeline over RTT (not V1;
#                         see src/timeline.h), in its own build folder
#   make REPORT_MS=600000 reads and reports every 10 minutes, as Cairn's
#                         units do (the bench's default is 10 s)
#   make ACCEL_MS=20000   polls the accelerometer every 20 s, not 20 ms
#   make ACCEL_WAKE=1     no poll: the accelerometer's wake-up interrupt,
#                         from the shock floor, ratcheted past each peak
BOARD ?= l476rg
include boards/$(BOARD)/board.mk

TOOLCHAIN ?= $(HOME)/.local/arm-gnu-toolchain/bin/arm-none-eabi-
CC      = $(TOOLCHAIN)gcc
SIZE    = $(TOOLCHAIN)size
NM      = $(TOOLCHAIN)nm
AR      = $(TOOLCHAIN)ar
HOSTCC ?= cc

BUILD = build/$(BOARD)
ifdef TIMELINE
BUILD := $(BUILD)-timeline
DEFS  += -DTIMELINE
endif
ifdef REPORT_MS
BUILD := $(BUILD)-report$(REPORT_MS)
DEFS  += -DREPORT_MS=$(REPORT_MS)u
endif
ifdef ACCEL_MS
BUILD := $(BUILD)-accel$(ACCEL_MS)
DEFS  += -DACCEL_MS=$(ACCEL_MS)u
endif
ifdef ACCEL_WAKE
BUILD := $(BUILD)-wake$(ACCEL_WAKE)
DEFS  += -DACCEL_WAKE
endif
ELF   = $(BUILD)/cairn-v1.elf

vpath %.c src boards/$(BOARD)
vpath %.s boards/$(BOARD)

CPU     = -mcpu=cortex-m4 -mthumb -mfloat-abi=hard -mfpu=fpv4-sp-d16
CFLAGS  = $(CPU) -std=gnu11 -Os -g -Wall -Wextra \
          -ffunction-sections -fdata-sections \
          $(DEFS) -Isrc -Iboards/$(BOARD) \
          -Iboards/$(BOARD)/include -Ivendor/include
LDFLAGS = $(CPU) -T$(LDSCRIPT) -Wl,--gc-sections \
          --specs=nano.specs --specs=nosys.specs

# The modules: everything but main.c and the board.
MODS = app iis2dlpc sample nmea sht40 frame ringlog radio power ota
SRCS = main $(MODS) $(if $(TIMELINE),timeline)
OBJS = $(SRCS:%=$(BUILD)/%.o) $(BOARD_C:%=$(BUILD)/%.o) \
       $(BUILD)/$(STARTUP).o

all: $(ELF)
	$(SIZE) $(ELF)

# The modules alone, for a kernel that brings its own board, startup,
# and vector table (Chapter 16's cairn-kernel).
LIB = $(BUILD)/libcairn_v1.a
lib: $(LIB)

$(LIB): $(MODS:%=$(BUILD)/%.o)
	rm -f $@
	$(AR) rcs $@ $^

$(ELF): $(OBJS) $(LDSCRIPT)
	$(CC) $(LDFLAGS) $(OBJS) -o $@

# The frame is a wire format, so its file packs its structs.
$(BUILD)/frame.o: CFLAGS += -fpack-struct

$(BUILD)/%.o: %.c $(wildcard src/*.h boards/$(BOARD)/*.h) | $(BUILD)
	$(CC) $(CFLAGS) -c $< -o $@

$(BUILD)/%.o: %.s | $(BUILD)
	$(CC) $(CFLAGS) -c $< -o $@

$(BUILD):
	mkdir -p $@

# The same modules under clang, -Wall -Wextra: D1 compiles clean.
CLANG    ?= clang
CLANGLIB ?= $(dir $(TOOLCHAIN))../arm-none-eabi/include
clang-check:
	$(CLANG) --target=arm-none-eabi $(filter-out -g -Os,$(CFLAGS)) \
	    -isystem $(CLANGLIB) -fsyntax-only \
	    $(MODS:%=src/%.c)

# Where the two variables behind the incident ended up.
layout: $(ELF)
	$(NM) -n $(ELF) | grep -E ' (rx_buf|ota_state)$$'

# The defects that are plain logic, shown on this computer.
test: | build
	$(HOSTCC) -std=gnu11 -Wall -DHOST_TEST -D_FORTIFY_SOURCE=0 -Isrc \
	    test/host_test.c src/sample.c src/nmea.c \
	    -o build/host_test
	build/host_test

build:
	mkdir -p $@

flash: $(ELF)
	probe-rs run --chip $(CHIP) $(ELF)

clean:
	rm -rf build

.PHONY: all lib clang-check layout test flash clean
