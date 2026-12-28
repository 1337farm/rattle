#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Two-way headless Mac <-> dev git signal bridge over a dedicated branch (default: mac-signal).
# Zero Python. Zero GitHub REST API credits (polls via `git ls-remote`).
# Stores commands verbatim in `cmd.sh` (no JSON quote-escaping bugs).
#
# Subcommands:
#   dispatch --target-sha <sha> --cmd "<command>" [--remote origin] [--signal-branch mac-signal] [--target-branch feat/wasm-target]
#   daemon   [--remote origin] [--signal-branch mac-signal] [--interval 30] [--once]
#   status   [--remote origin] [--signal-branch mac-signal]

set -eu

CMD="${1:-}"
[ -n "$CMD" ] && shift || true

REMOTE="origin"
SIGNAL_BRANCH="mac-signal"
TARGET_BRANCH="feat/wasm-target"
TARGET_SHA=""
JOB_CMD=""
INTERVAL="30"
ONCE="0"
STATE_FILE=".mac_bridge_last_seq"

while [ "$#" -gt 0 ]; do
  case "$1" in
    --remote) REMOTE="$2"; shift 2 ;;
    --signal-branch) SIGNAL_BRANCH="$2"; shift 2 ;;
    --target-branch) TARGET_BRANCH="$2"; shift 2 ;;
    --target-sha) TARGET_SHA="$2"; shift 2 ;;
    --cmd) JOB_CMD="$2"; shift 2 ;;
    --interval) INTERVAL="$2"; shift 2 ;;
    --state-file) STATE_FILE="$2"; shift 2 ;;
    --once) ONCE="1"; shift ;;
    -h|--help)
      sed -n '6,14p' "$0"
      exit 0
      ;;
    *)
      echo "unknown arg: $1" >&2
      exit 2
      ;;
  esac
done

json_get() {
  # Extract flat string field from our own single-line request.json / result.json
  sed -n "s/.*\"$2\"[[:space:]]*:[[:space:]]*\"\([^\"]*\)\".*/\1/p" "$1" | head -n 1
}

init_or_fetch_signal_dir() {
  SIG_DIR="$1"
  REMOTE_URL="$(git remote get-url "$REMOTE")"
  git init "$SIG_DIR" >/dev/null 2>&1
  git -C "$SIG_DIR" remote add origin "$REMOTE_URL"
  git -C "$SIG_DIR" config user.name "mac-git-bridge"
  git -C "$SIG_DIR" config user.email "mac-git-bridge@users.noreply.github.com"
  if git -C "$SIG_DIR" ls-remote --heads origin "$SIGNAL_BRANCH" | grep -q "$SIGNAL_BRANCH"; then
    git -C "$SIG_DIR" fetch --depth 1 origin "$SIGNAL_BRANCH" >/dev/null 2>&1
    git -C "$SIG_DIR" checkout -B "$SIGNAL_BRANCH" FETCH_HEAD >/dev/null 2>&1
  else
    git -C "$SIG_DIR" checkout --orphan "$SIGNAL_BRANCH" >/dev/null 2>&1
  fi
}

case "$CMD" in
  dispatch)
    [ -n "$TARGET_SHA" ] || TARGET_SHA="$(git rev-parse HEAD)"
    [ -n "$JOB_CMD" ] || { echo "error: --cmd is required" >&2; exit 2; }
    SEQ="$(date -u +%Y%m%dT%H%M%SZ)"
    TMP="$(mktemp -d /tmp/mac_bridge_disp_XXXXXX)"
    trap 'rm -rf "$TMP"' EXIT
    init_or_fetch_signal_dir "$TMP/sig"
    printf '{"seq":"%s","target_branch":"%s","target_sha":"%s"}\n' \
      "$SEQ" "$TARGET_BRANCH" "$TARGET_SHA" > "$TMP/sig/request.json"
    printf '#!/bin/sh\nset -eu\n%s\n' "$JOB_CMD" > "$TMP/sig/cmd.sh"
    chmod +x "$TMP/sig/cmd.sh"
    git -C "$TMP/sig" add request.json cmd.sh
    git -C "$TMP/sig" commit -m "dispatch: $SEQ ($TARGET_SHA)" >/dev/null 2>&1
    git -C "$TMP/sig" push origin "HEAD:refs/heads/$SIGNAL_BRANCH" >/dev/null 2>&1
    echo "DISPATCHED seq=$SEQ branch=$SIGNAL_BRANCH target_sha=$TARGET_SHA"
    ;;

  status)
    TMP="$(mktemp -d /tmp/mac_bridge_stat_XXXXXX)"
    trap 'rm -rf "$TMP"' EXIT
    init_or_fetch_signal_dir "$TMP/sig"
    echo "=== request.json ==="
    [ -f "$TMP/sig/request.json" ] && cat "$TMP/sig/request.json" || echo "(none)"
    echo "=== result.json ==="
    [ -f "$TMP/sig/result.json" ] && cat "$TMP/sig/result.json" || echo "(none)"
    if [ -f "$TMP/sig/result.log" ]; then
      echo "=== result.log (tail 40) ==="
      tail -n 40 "$TMP/sig/result.log"
    fi
    ;;

  daemon)
    REPO_ROOT="$(git rev-parse --show-toplevel)"
    echo "MAC_BRIDGE_DAEMON listening remote=$REMOTE signal_branch=$SIGNAL_BRANCH interval=${INTERVAL}s"
    LAST_REMOTE_SHA=""
    while :; do
      CUR_REMOTE_SHA="$(git ls-remote "$REMOTE" "refs/heads/$SIGNAL_BRANCH" | awk '{print $1}' | head -n 1 || true)"
      if [ -n "$CUR_REMOTE_SHA" ] && [ "$CUR_REMOTE_SHA" != "$LAST_REMOTE_SHA" ]; then
        LAST_REMOTE_SHA="$CUR_REMOTE_SHA"
        TMP="$(mktemp -d /tmp/mac_bridge_run_XXXXXX)"
        init_or_fetch_signal_dir "$TMP/sig"
        if [ -f "$TMP/sig/request.json" ] && [ -f "$TMP/sig/cmd.sh" ]; then
          REQ_SEQ="$(json_get "$TMP/sig/request.json" "seq")"
          REQ_SHA="$(json_get "$TMP/sig/request.json" "target_sha")"
          REQ_BRANCH="$(json_get "$TMP/sig/request.json" "target_branch")"
          LAST_SEQ=""
          [ -f "$STATE_FILE" ] && LAST_SEQ="$(cat "$STATE_FILE")"
          if [ -n "$REQ_SEQ" ] && [ "$REQ_SEQ" != "$LAST_SEQ" ]; then
            echo "[bridge] Running seq=$REQ_SEQ target_sha=$REQ_SHA"
            T0="$(date +%s)"
            set +e
            git -C "$REPO_ROOT" fetch "$REMOTE" "${REQ_BRANCH:-$TARGET_BRANCH}" >/dev/null 2>&1
            git -C "$REPO_ROOT" worktree add --detach "$TMP/job" "$REQ_SHA" >/dev/null 2>&1
            WORK_RC=$?
            if [ "$WORK_RC" -eq 0 ]; then
              (cd "$TMP/job" && sh "$TMP/sig/cmd.sh") > "$TMP/sig/result.log" 2>&1
              JOB_RC=$?
              git -C "$REPO_ROOT" worktree remove --force "$TMP/job" >/dev/null 2>&1 || true
            else
              echo "failed to checkout target_sha=$REQ_SHA in worktree" > "$TMP/sig/result.log"
              JOB_RC=$WORK_RC
            fi
            set -e
            T1="$(date +%s)"
            ELAPSED="$((T1 - T0))"
            FIN="$(date -u +%Y%m%dT%H%M%SZ)"
            HOST="$(hostname -s 2>/dev/null || hostname)"
            printf '{"seq":"%s","target_sha":"%s","exit_code":"%s","elapsed_s":"%s","host":"%s","finished_at":"%s"}\n' \
              "$REQ_SEQ" "$REQ_SHA" "$JOB_RC" "$ELAPSED" "$HOST" "$FIN" > "$TMP/sig/result.json"
            git -C "$TMP/sig" add result.json result.log
            git -C "$TMP/sig" commit -m "result: $REQ_SEQ rc=$JOB_RC (${ELAPSED}s)" >/dev/null 2>&1
            git -C "$TMP/sig" push origin "HEAD:refs/heads/$SIGNAL_BRANCH" >/dev/null 2>&1
            printf '%s\n' "$REQ_SEQ" > "$STATE_FILE"
            LAST_REMOTE_SHA="$(git -C "$TMP/sig" rev-parse HEAD)"
            echo "[bridge] Pushed result seq=$REQ_SEQ rc=$JOB_RC elapsed=${ELAPSED}s"
          fi
        fi
        rm -rf "$TMP"
      fi
      [ "$ONCE" = "1" ] && break
      sleep "$INTERVAL"
    done
    ;;

  *)
    echo "usage: $0 <dispatch|daemon|status> [options]" >&2
    exit 2
    ;;
esac
