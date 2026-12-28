#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Lightweight git push/signal wrapper for zero-cost update detection (zero Python).
# Decouples dev branch pushes from the update signal ref listeners watch.
#
# Commands:
#   push   [--remote origin] [--branch HEAD] [--signal-ref refs/heads/update-signal]
#          Push branch and advance the lightweight signal ref (only when explicitly signaled).
#   check  [--remote origin] [--signal-ref refs/heads/update-signal] [--state-file .update_signal_sha]
#          Poll signal ref via `git ls-remote` (0 GitHub REST API credits). Exit 0 + prints NEW_SHA if updated.
#   listen [--remote origin] [--signal-ref refs/heads/update-signal] [--interval 60] [--on-update "cmd"]
#          Loop-poll the signal ref and invoke `--on-update` whenever SHA changes.

set -eu

CMD="${1:-}"
[ -n "$CMD" ] && shift || true

REMOTE="origin"
BRANCH="HEAD"
SIGNAL_REF="refs/heads/update-signal"
STATE_FILE=".update_signal_sha"
INTERVAL="60"
ON_UPDATE=""

while [ "$#" -gt 0 ]; do
  case "$1" in
    --remote) REMOTE="$2"; shift 2 ;;
    --branch) BRANCH="$2"; shift 2 ;;
    --signal-ref) SIGNAL_REF="$2"; shift 2 ;;
    --state-file) STATE_FILE="$2"; shift 2 ;;
    --interval) INTERVAL="$2"; shift 2 ;;
    --on-update) ON_UPDATE="$2"; shift 2 ;;
    -h|--help)
      sed -n '6,15p' "$0"
      exit 0
      ;;
    *)
      echo "unknown arg: $1" >&2
      exit 2
      ;;
  esac
done

case "$CMD" in
  push)
    SHA="$(git rev-parse "$BRANCH")"
    git push "$REMOTE" "$BRANCH"
    # Advance the decoupled signal ref so listeners only wake on signaled updates.
    git push "$REMOTE" "${SHA}:${SIGNAL_REF}"
    echo "SIGNAL_PUSHED ref=$SIGNAL_REF sha=$SHA remote=$REMOTE"
    ;;
  check)
    LINE="$(git ls-remote "$REMOTE" "$SIGNAL_REF" | head -n 1 || true)"
    REMOTE_SHA="$(printf '%s' "$LINE" | awk '{print $1}')"
    if [ -z "$REMOTE_SHA" ]; then
      echo "NO_SIGNAL ref=$SIGNAL_REF remote=$REMOTE"
      exit 3
    fi
    LOCAL_SHA=""
    [ -f "$STATE_FILE" ] && LOCAL_SHA="$(cat "$STATE_FILE")"
    if [ "$REMOTE_SHA" != "$LOCAL_SHA" ]; then
      printf '%s\n' "$REMOTE_SHA" > "$STATE_FILE"
      echo "UPDATE_AVAILABLE ref=$SIGNAL_REF prev=${LOCAL_SHA:-none} next=$REMOTE_SHA"
      exit 0
    fi
    echo "UP_TO_DATE ref=$SIGNAL_REF sha=$REMOTE_SHA"
    exit 10
    ;;
  listen)
    echo "LISTENING remote=$REMOTE ref=$SIGNAL_REF interval=${INTERVAL}s"
    while :; do
      if OUT="$("$0" check --remote "$REMOTE" --signal-ref "$SIGNAL_REF" --state-file "$STATE_FILE")"; then
        echo "$OUT"
        if [ -n "$ON_UPDATE" ]; then
          NEW_SHA="$(cat "$STATE_FILE")"
          UPDATE_SHA="$NEW_SHA" UPDATE_REF="$SIGNAL_REF" sh -c "$ON_UPDATE"
        fi
      else
        RC=$?
        [ "$RC" -eq 10 ] || echo "$OUT" >&2
      fi
      sleep "$INTERVAL"
    done
    ;;
  *)
    echo "usage: $0 <push|check|listen> [options]" >&2
    exit 2
    ;;
esac
