#!/bin/sh
# Zero-Python quiet verification gate wrapper.
# Executes the given command, capturing stdout and stderr.
# On exit 0: emits 0 bytes on stdout and 0 bytes on stderr.
# On non-zero exit: dumps captured output to stderr and returns the exact exit code.
set -eu

if [ "$#" -lt 1 ]; then
  printf 'quiet_gate: missing command\n' >&2
  exit 2
fi

TMP_DIR=$(mktemp -d)
trap 'rm -rf "$TMP_DIR"' EXIT

OUT_FILE="$TMP_DIR/stdout"
ERR_FILE="$TMP_DIR/stderr"

rc=0
"$@" >"$OUT_FILE" 2>"$ERR_FILE" || rc=$?

if [ "$rc" -ne 0 ]; then
  [ -s "$OUT_FILE" ] && cat "$OUT_FILE" >&2
  [ -s "$ERR_FILE" ] && cat "$ERR_FILE" >&2
  exit "$rc"
fi

exit 0
