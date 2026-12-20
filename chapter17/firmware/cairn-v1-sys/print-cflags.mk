# Read after V1's Makefile (`make -f Makefile -f print-cflags.mk`),
# so bindgen parses V1's files with the flags `make clang-check` uses,
# without a line of V1 changing.
print-cflags:
	@echo $(filter-out -g -Os,$(CFLAGS)) -isystem $(CLANGLIB)
