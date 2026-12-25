#!/usr/bin/env bash
# Fail if the ggml CPU backend in a build is not an AVX2-baseline build
# without AVX-512.
#
# SubCraft ships one binary per OS that must run on any AVX2-capable x86-64
# CPU (Intel Haswell 2013+ / AMD Excavator 2015+). ggml is built with
# GGML_NATIVE=OFF, AVX-512 disabled, and the explicit AVX2 baseline ISA flags
# (see .cargo/config.toml). This script verifies:
#   1. Every GGML ISA option matches that baseline in CMakeCache.txt.
#   2. libggml-cpu*.a contains no AVX-512 instructions (any EVEX-encoded
#      instruction, %zmm registers, or %k0-%k7 mask registers), which would
#      SIGILL on CPUs without AVX-512.
#
# Usage: scripts/verify-portable-ggml.sh [target-dir]   (default: src-tauri/target)
set -euo pipefail

TARGET_DIR="${1:-src-tauri/target}"
found_cache=0
found_lib=0

# AVX-512 instructions are EVEX-encoded (starts with byte 0x62), may use
# 512-bit %zmm registers, and/or opmask registers %k0-%k7.
avx512_chunk='^[[:space:]]*[0-9a-f]+:[[:space:]]+62[[:space:]]'
avx512_operands='%zmm|%k[0-7]'
avx512_pattern="${avx512_chunk}|${avx512_operands}"

while IFS= read -r -d '' cache; do
  found_cache=1
  build_dir="$(dirname "$cache")"

  for opt in GGML_SSE42 GGML_AVX GGML_AVX2 GGML_FMA GGML_F16C GGML_BMI2; do
    if ! grep -qx "${opt}:BOOL=ON" "$cache"; then
      echo "ERROR: ${cache}: expected ${opt}:BOOL=ON" >&2
      exit 1
    fi
  done
  for opt in GGML_NATIVE GGML_AVX512 GGML_AVX512_VBMI GGML_AVX512_VNNI \
             GGML_AVX512_BF16; do
    if ! grep -qx "${opt}:BOOL=OFF" "$cache"; then
      echo "ERROR: ${cache}: expected ${opt}:BOOL=OFF" >&2
      exit 1
    fi
  done

  while IFS= read -r -d '' lib; do
    found_lib=1
    disasm="$(objdump -d "$lib")"
    if printf '%s\n' "$disasm" | grep -qE "$avx512_pattern"; then
      echo "ERROR: ${lib}: found AVX-512 instructions in ggml-cpu:" >&2
      printf '%s\n' "$disasm" | grep -m5 -E "$avx512_pattern" >&2 || true
      exit 1
    fi
    echo "OK: ${lib}: no AVX-512 instructions"
  done < <(find "$build_dir" -name 'libggml-cpu*.a' -print0 2>/dev/null)
done < <(find "$TARGET_DIR" -path '*/build/whisper-rs-sys/*/out/build/CMakeCache.txt' -print0 2>/dev/null)

if [ "$found_cache" -eq 0 ] || [ "$found_lib" -eq 0 ]; then
  echo "ERROR: no whisper-rs-sys ggml build artifacts found under ${TARGET_DIR}" >&2
  exit 1
fi

echo "OK: ggml CPU backend is portable (AVX2 baseline, no AVX-512)"
