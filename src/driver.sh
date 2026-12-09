#!/usr/bin/env bash
# Driver which runs all CogShell blocks of a single source file, in order, in one shell (so that variables and
# functions defined by the prologue or earlier blocks are visible to later blocks).
#
# Invoked as: bash -c "<this script>" SOURCE PROLOGUE_TERMINATOR TERMINATOR_1 ... TERMINATOR_N
#
# "\n<PROLOGUE_TERMINATOR>\n" is printed once the prologue (if any) has run, and each block's stdout is followed by
# "\n<TERMINATOR_i>\n", so that the caller can tell where each stage's output ends (and which stage failed, if any).
set -euo pipefail

__cogsh_prologue_terminator=$1
shift
__cogsh_terminators=("$@")
set -- # don't expose terminators to block code as positional args

if [[ -n "${COGSH_PROLOGUE:-}" ]]; then
  source "$COGSH_PROLOGUE" >&2
fi
printf '\n%s\n' "$__cogsh_prologue_terminator"

for ((__cogsh_i = 1; __cogsh_i <= COGSH_NUM_BLOCKS; __cogsh_i++)); do
  for __cogsh_var in PROG LINE COL OFFSET OUTPUT_PFX OUTPUT_PREV; do
    __cogsh_src="COGSH_BLOCK_${__cogsh_var}_${__cogsh_i}"
    export "COGSH_BLOCK_${__cogsh_var}=${!__cogsh_src}"
  done
  export COGSH_BLOCK_NUM=$__cogsh_i

  source "$COGSH_BLOCK_PROG"
  printf '\n%s\n' "${__cogsh_terminators[__cogsh_i - 1]}"
done
