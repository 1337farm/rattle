#!/bin/sh
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Two-way headless Mac <-> dev git signal bridge over a dedicated branch (default: mac-signal).
# Zero Python. Zero GitHub REST API credits (polls via `git ls-remote`).
# Stores commands verbatim in `cmd.sh` (no JSON quote-escaping bugs).
# Streams live `progress.json` + `progress.tail` heartbeats while long jobs run.
#
# Subcommands:
#   dispatch --target-sha <sha> --cmd "<command>" [--remote origin] [--signal-branch mac-signal] [--target-branch feat/wasm-target]
#   daemon   [--remote origin] [--signal-branch mac-signal] [--interval 30] [--progress-interval 30] [--once]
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
PROGRESS_INTERVAL="30"
ONCE="0"
STATE_FILE=".mac_bridge_last_seq"

need_val() {
  [ "$2" -ge 2 ] || { echo "error: $1 requires a value" >&2; exit 2; }
}

while [ "$#" -gt 0 ]; do
  case "$1" in
    --remote) need_val "$1" "$#"; REMOTE="$2"; shift 2 ;;
    --signal-branch) need_val "$1" "$#"; SIGNAL_BRANCH="$2"; shift 2 ;;
    --target-branch) need_val "$1" "$#"; TARGET_BRANCH="$2"; shift 2 ;;
    --target-sha) need_val "$1" "$#"; TARGET_SHA="$2"; shift 2 ;;
    --cmd) need_val "$1" "$#"; JOB_CMD="$2"; shift 2 ;;
    --interval) need_val "$1" "$#"; INTERVAL="$2"; shift 2 ;;
    --progress-interval) need_val "$1" "$#"; PROGRESS_INTERVAL="$2"; shift 2 ;;
    --state-file) need_val "$1" "$#"; STATE_FILE="$2"; shift 2 ;;
    --once) ONCE="1"; shift ;;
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

json_escape() {
  printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g' | tr '\n\r\t' '   ' | tr -s ' '
}

json_get() {
  sed -n "s/.*\"$2\"[[:space:]]*:[[:space:]]*\"\([^\"]*\)\".*/\1/p" "$1" | head -n 1
}

init_or_fetch_signal_dir() {
  SIG_DIR="$1"
  REMOTE_URL="$(git remote get-url "$REMOTE")"
  git init "$SIG_DIR" >/dev/null 2>&1
  git -C "$SIG_DIR" remote add origin "$REMOTE_URL"
  git -C "$SIG_DIR" config user.name "mac-git-bridge"
  git -C "$SIG_DIR" config user.email "mac-git-bridge@users.noreply.github.com"
  if git -C "$SIG_DIR" ls-remote --heads origin "$SIGNAL_BRANCH" | grep -Fq "refs/heads/$SIGNAL_BRANCH"; then
    git -C "$SIG_DIR" fetch --depth 1 origin "$SIGNAL_BRANCH" >/dev/null 2>&1
    git -C "$SIG_DIR" checkout -B "$SIGNAL_BRANCH" FETCH_HEAD >/dev/null 2>&1
  else
    git -C "$SIG_DIR" checkout --orphan "$SIGNAL_BRANCH" >/dev/null 2>&1
  fi
}

push_with_retry() {
  SIG_DIR="$1"
  ATTEMPT=1
  while [ "$ATTEMPT" -le 3 ]; do
    if git -C "$SIG_DIR" push origin "HEAD:refs/heads/$SIGNAL_BRANCH" >/dev/null 2>&1; then
      return 0
    fi
    git -C "$SIG_DIR" fetch --depth 1 origin "$SIGNAL_BRANCH" >/dev/null 2>&1 || true
    git -C "$SIG_DIR" rebase FETCH_HEAD >/dev/null 2>&1 || git -C "$SIG_DIR" rebase --abort >/dev/null 2>&1 || true
    ATTEMPT="$((ATTEMPT + 1))"
    sleep 1
  done
  return 1
}

push_progress() {
  SIG_DIR="$1"
  P_SEQ="$2"
  P_SHA="$3"
  P_T0="$4"
  P_HOST="$5"
  P_NOW="$(date +%s)"
  P_ELAPSED="$((P_NOW - P_T0))"
  P_TS="$(date -u +%Y%m%dT%H%M%SZ)"
  P_STAGE="running"
  if [ -f "$SIG_DIR/result.log" ]; then
    tail -n 30 "$SIG_DIR/result.log" > "$SIG_DIR/progress.tail"
    LAST_PROG="$(grep '^PROGRESS ' "$SIG_DIR/result.log" | tail -n 1 || true)"
    if [ -n "$LAST_PROG" ]; then
      P_STAGE="$(json_escape "$LAST_PROG")"
    fi
  else
    : > "$SIG_DIR/progress.tail"
  fi
  printf '{"seq":"%s","target_sha":"%s","status":"running","elapsed_s":"%s","host":"%s","heartbeat_at":"%s","last_progress":"%s"}\n' \
    "$(json_escape "$P_SEQ")" "$(json_escape "$P_SHA")" "$P_ELAPSED" "$(json_escape "$P_HOST")" "$P_TS" "$P_STAGE" > "$SIG_DIR/progress.json"
  git -C "$SIG_DIR" add progress.json progress.tail
  if ! git -C "$SIG_DIR" diff --cached --quiet; then
    git -C "$SIG_DIR" commit -m "progress: $P_SEQ (${P_ELAPSED}s)" >/dev/null 2>&1 || true
    git -C "$SIG_DIR" push origin "HEAD:refs/heads/$SIGNAL_BRANCH" >/dev/null 2>&1 || true
  fi
}

case "$CMD" in
  dispatch)
    [ -n "$TARGET_SHA" ] || TARGET_SHA="$(git rev-parse HEAD)"
    [ -n "$JOB_CMD" ] || { echo "error: --cmd is required" >&2; exit 2; }
    SEQ="$(date -u +%Y%m%dT%H%M%SZ)"
    TMP="$(mktemp -d /tmp/mac_bridge_disp_XXXXXX)"
    trap 'rm -rf "$TMP"' EXIT INT TERM
    init_or_fetch_signal_dir "$TMP/sig"
    printf '{"seq":"%s","target_branch":"%s","target_sha":"%s"}\n' \
      "$(json_escape "$SEQ")" "$(json_escape "$TARGET_BRANCH")" "$(json_escape "$TARGET_SHA")" > "$TMP/sig/request.json"
    printf '#!/bin/sh\nset -eu\n%s\n' "$JOB_CMD" > "$TMP/sig/cmd.sh"
    chmod +x "$TMP/sig/cmd.sh"
    git -C "$TMP/sig" add request.json cmd.sh
    git -C "$TMP/sig" commit -m "dispatch: $SEQ ($TARGET_SHA)" >/dev/null 2>&1
    push_with_retry "$TMP/sig"
    echo "DISPATCHED seq=$SEQ branch=$SIGNAL_BRANCH target_sha=$TARGET_SHA"
    ;;

  status)
    TMP="$(mktemp -d /tmp/mac_bridge_stat_XXXXXX)"
    trap 'rm -rf "$TMP"' EXIT INT TERM
    init_or_fetch_signal_dir "$TMP/sig"
    REQ_SEQ=""
    RES_SEQ=""
    PROG_SEQ=""
    echo "=== request.json ==="
    if [ -f "$TMP/sig/request.json" ]; then
      cat "$TMP/sig/request.json"
      REQ_SEQ="$(json_get "$TMP/sig/request.json" "seq")"
    else
      echo "(none)"
    fi
    echo "=== result.json ==="
    if [ -f "$TMP/sig/result.json" ]; then
      cat "$TMP/sig/result.json"
      RES_SEQ="$(json_get "$TMP/sig/result.json" "seq")"
    else
      echo "(none)"
    fi
    if [ -f "$TMP/sig/progress.json" ]; then
      PROG_SEQ="$(json_get "$TMP/sig/progress.json" "seq")"
      if [ -n "$REQ_SEQ" ] && [ "$PROG_SEQ" = "$REQ_SEQ" ] && [ "$RES_SEQ" != "$REQ_SEQ" ]; then
        echo "=== progress.json (LIVE) ==="
        cat "$TMP/sig/progress.json"
        if [ -f "$TMP/sig/progress.tail" ]; then
          echo "=== progress.tail (last 30) ==="
          cat "$TMP/sig/progress.tail"
        fi
      fi
    fi
    if [ -f "$TMP/sig/result.log" ]; then
      echo "=== result.log (tail 40) ==="
      tail -n 40 "$TMP/sig/result.log"
    fi
    ;;

  daemon)
    REPO_ROOT="$(git rev-parse --show-toplevel)"
    echo "MAC_BRIDGE_DAEMON listening remote=$REMOTE signal_branch=$SIGNAL_BRANCH interval=${INTERVAL}s progress_interval=${PROGRESS_INTERVAL}s"
    LAST_REMOTE_SHA=""
    TMP=""
    trap '[ -n "$TMP" ] && rm -rf "$TMP"' EXIT INT TERM
    while :; do
      CUR_REMOTE_SHA="$(git ls-remote "$REMOTE" "refs/heads/$SIGNAL_BRANCH" | awk '{print $1}' | head -n 1 || true)"
      if [ -n "$CUR_REMOTE_SHA" ] && [ "$CUR_REMOTE_SHA" != "$LAST_REMOTE_SHA" ]; then
        LAST_REMOTE_SHA="$CUR_REMOTE_SHA"
        TMP="$(mktemp -d /tmp/mac_bridge_run_XXXXXX)"
        JOB_PID=""
        trap '[ -n "$JOB_PID" ] && kill "$JOB_PID" 2>/dev/null || true; git -C "$REPO_ROOT" worktree remove --force "$TMP/job" >/dev/null 2>&1 || true; rm -rf "$TMP"' EXIT INT TERM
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
            HOST="$(hostname -s 2>/dev/null || hostname)"
            set +e
            case "$REQ_SHA" in
              ''|*[!0-9a-fA-F]*) WORK_RC=2 ;;
              *)
                if [ "${#REQ_SHA}" -ge 7 ] && [ "${#REQ_SHA}" -le 40 ]; then
                  FETCH_BR="${REQ_BRANCH:-$TARGET_BRANCH}"
                  case "$FETCH_BR" in
                    -*|*..*|*[[:space:]]*) WORK_RC=2 ;;
                    *) git -C "$REPO_ROOT" fetch "$REMOTE" -- "$FETCH_BR" >/dev/null 2>&1 ;;
                  esac
                  git -C "$REPO_ROOT" worktree add --detach "$TMP/job" "$REQ_SHA" >/dev/null 2>&1
                  WORK_RC=$?
                else
                  WORK_RC=2
                fi
                ;;
            esac
            if [ "$WORK_RC" -eq 0 ]; then
              : > "$TMP/sig/result.log"
              push_progress "$TMP/sig" "$REQ_SEQ" "$REQ_SHA" "$T0" "$HOST"
              (cd "$TMP/job" && sh "$TMP/sig/cmd.sh") > "$TMP/sig/result.log" 2>&1 &
              JOB_PID=$!
              while kill -0 "$JOB_PID" 2>/dev/null; do
                sleep "$PROGRESS_INTERVAL"
                if kill -0 "$JOB_PID" 2>/dev/null; then
                  push_progress "$TMP/sig" "$REQ_SEQ" "$REQ_SHA" "$T0" "$HOST"
                fi
              done
              wait "$JOB_PID"
              JOB_RC=$?
              JOB_PID=""
            else
              echo "failed to checkout target_sha=$REQ_SHA in worktree" > "$TMP/sig/result.log"
              JOB_RC=$WORK_RC
            fi
            git -C "$REPO_ROOT" worktree remove --force "$TMP/job" >/dev/null 2>&1 || true
            set -e
            T1="$(date +%s)"
            ELAPSED="$((T1 - T0))"
            FIN="$(date -u +%Y%m%dT%H%M%SZ)"
            printf '{"seq":"%s","target_sha":"%s","exit_code":"%s","elapsed_s":"%s","host":"%s","finished_at":"%s"}\n' \
              "$(json_escape "$REQ_SEQ")" "$(json_escape "$REQ_SHA")" "$JOB_RC" "$ELAPSED" "$(json_escape "$HOST")" "$FIN" > "$TMP/sig/result.json"
            git -C "$TMP/sig" add result.json result.log
            git -C "$TMP/sig" commit -m "result: $REQ_SEQ rc=$JOB_RC (${ELAPSED}s)" >/dev/null 2>&1
            if push_with_retry "$TMP/sig"; then
              printf '%s\n' "$REQ_SEQ" > "$STATE_FILE"
              LAST_REMOTE_SHA="$(git -C "$TMP/sig" rev-parse HEAD)"
              echo "[bridge] Pushed result seq=$REQ_SEQ rc=$JOB_RC elapsed=${ELAPSED}s"
            else
              echo "[bridge] WARN: failed to push result seq=$REQ_SEQ after 3 retries" >&2
            fi
          fi
        fi
        rm -rf "$TMP"
        trap '[ -n "$TMP" ] && rm -rf "$TMP"' EXIT INT TERM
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
