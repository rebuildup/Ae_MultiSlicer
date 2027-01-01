# Reference harness for the legacy MultiSlicer render kernel.
#
#   make -C ref            build the harness (-O2, deterministic FP flags)
#   make -C ref golden     regenerate verify/golden (inputs, expected, manifest)
#   make -C ref check      regenerate into .tmp/golden-check and byte-compare
#                          against the committed verify/golden
#
# Determinism flags:
#   -fwrapv            the legacy RNG hash relies on signed wraparound
#   -ffp-contract=off  forbid FMA contraction that no legacy target used
#   (-O2, no fast-math: matches the legacy release build assumptions)

CXX ?= g++
CXXFLAGS ?= -O2 -std=c++17 -fwrapv -ffp-contract=off -Wall
INCLUDES := -I. -I../core/render-ffi/include
GOLDEN_DIR ?= ../verify/golden

HARNESS := harness
SRCS := harness.cpp shim.cpp sha256.cpp

.PHONY: all golden check clean

all: $(HARNESS)

$(HARNESS): $(SRCS) multislicer_kernel.inc ae_stub/kernel_defs.inc ae_stub/ae_types.h sha256.h ../core/render-ffi/include/multislicer_render.h
	$(CXX) $(CXXFLAGS) $(INCLUDES) -o $(HARNESS) $(SRCS)

golden: $(HARNESS)
	./$(HARNESS) "$(GOLDEN_DIR)"

check: $(HARNESS)
	$(MAKE) golden GOLDEN_DIR=../.tmp/golden-check
	@echo "byte-comparing regenerated golden against $(GOLDEN_DIR) (comparison-report.json is a Rust-test artifact, excluded)"
	diff -r -x comparison-report.json "$(GOLDEN_DIR)" ../.tmp/golden-check
	@echo "OK: verify/golden reproduces bit-for-bit"

clean:
	rm -f $(HARNESS)
