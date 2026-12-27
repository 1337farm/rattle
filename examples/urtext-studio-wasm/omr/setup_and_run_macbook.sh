#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# All-in-one MacBook (Apple Silicon MPS) bootstrap & OMR v2 training launcher.
#
# Usage (from an existing checkout):
#   ./examples/urtext-studio-wasm/omr/setup_and_run_macbook.sh
#   ./examples/urtext-studio-wasm/omr/setup_and_run_macbook.sh --dataset-scale 1m
#   ./examples/urtext-studio-wasm/omr/setup_and_run_macbook.sh --probe
#
# Usage (standalone on a fresh MacBook):
#   RATTLE_DIR="$HOME/rattle" bash setup_and_run_macbook.sh [--dataset-scale 1m]
#
# Flags handled by this wrapper:
#   --no-pull            Skip git fetch/pull before running
#   --repo-dir DIR       Clone/use rattle at DIR (default: current checkout or ~/rattle)
#   --branch BRANCH      Git branch to checkout/pull (default: feat/wasm-target)
#   -h | --help          Show this help
# All other flags (e.g. --dataset-scale 1m, --profile 500mb, --distill-from ..., --probe)
# are forwarded directly to run_omr_v2_auto.sh.

set -euo pipefail

export NONINTERACTIVE=1
export HOMEBREW_NO_AUTO_UPDATE=1
export DEBIAN_FRONTEND=noninteractive
export CI=1

REPO_URL="${RATTLE_REPO_URL:-https://github.com/1337farm/rattle.git}"
BRANCH="${RATTLE_BRANCH:-feat/wasm-target}"
REPO_DIR="${RATTLE_DIR:-}"
NO_PULL=0
FORWARD_ARGS=()

while [[ $# -gt 0 ]]; do
  case "$1" in
    --no-pull)
      NO_PULL=1
      shift
      ;;
    --repo-dir)
      REPO_DIR="$2"
      shift 2
      ;;
    --repo-dir=*)
      REPO_DIR="${1#*=}"
      shift
      ;;
    --branch)
      BRANCH="$2"
      shift 2
      ;;
    --branch=*)
      BRANCH="${1#*=}"
      shift
      ;;
    -h|--help)
      sed -n '2,23p' "$0"
      exit 0
      ;;
    *)
      FORWARD_ARGS+=("$1")
      shift
      ;;
  esac
done

# 1. Basic prerequisite checks
if ! command -v git >/dev/null 2>&1; then
  echo "ERROR: git is required. On macOS, run: xcode-select --install" >&2
  exit 1
fi
if ! command -v python3 >/dev/null 2>&1; then
  echo "ERROR: python3 is required. Install Python 3.11+ via Homebrew (brew install python) or python.org." >&2
  exit 1
fi

# 2. Locate existing checkout or clone into ~/rattle
if [[ -z "${REPO_DIR}" ]]; then
  SCRIPT_PATH="${BASH_SOURCE[0]:-}"
  if [[ -n "${SCRIPT_PATH}" && -f "${SCRIPT_PATH}" ]]; then
    CANDIDATE_ROOT="$(cd "$(dirname "${SCRIPT_PATH}")/../../.." 2>/dev/null && pwd || true)"
    if [[ -n "${CANDIDATE_ROOT}" && -f "${CANDIDATE_ROOT}/examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh" ]]; then
      REPO_DIR="${CANDIDATE_ROOT}"
    fi
  fi
fi
if [[ -z "${REPO_DIR}" ]]; then
  REPO_DIR="${HOME}/rattle"
fi

if [[ -d "${REPO_DIR}/.git" ]]; then
  echo "[setup] Using existing rattle repo at ${REPO_DIR}"
  if [[ ${NO_PULL} -eq 0 ]]; then
    if [[ -n "$(git -C "${REPO_DIR}" status --porcelain -uno)" ]]; then
      echo "[setup] Tracked files have local edits; skipping git pull (pass --no-pull to silence)."
    else
      echo "[setup] Syncing ${BRANCH} from origin..."
      git -C "${REPO_DIR}" fetch origin "${BRANCH}"
      git -C "${REPO_DIR}" checkout "${BRANCH}"
      git -C "${REPO_DIR}" pull --ff-only origin "${BRANCH}"
    fi
    echo "[setup] Active commit: $(git -C "${REPO_DIR}" rev-parse --short HEAD) ($(git -C "${REPO_DIR}" log -1 --pretty=%s))"
  fi
else
  echo "[setup] Cloning ${REPO_URL} (${BRANCH}) into ${REPO_DIR}..."
  git clone -b "${BRANCH}" "${REPO_URL}" "${REPO_DIR}"
fi

AUTO_SCRIPT="${REPO_DIR}/examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh"
if [[ ! -f "${AUTO_SCRIPT}" ]]; then
  echo "ERROR: Expected launcher not found at ${AUTO_SCRIPT}" >&2
  exit 1
fi
chmod +x "${AUTO_SCRIPT}"

# 3. Run auto-hardware bootstrap + training (prevent macOS sleep with caffeinate)
cd "${REPO_DIR}"
if [[ "$(uname -s)" == "Darwin" ]] && command -v caffeinate >/dev/null 2>&1; then
  echo "[setup] Launching run_omr_v2_auto.sh under caffeinate -dims (sleep inhibited)..."
  exec caffeinate -dims "${AUTO_SCRIPT}" ${FORWARD_ARGS[@]+"${FORWARD_ARGS[@]}"}
else
  echo "[setup] Launching run_omr_v2_auto.sh..."
  exec "${AUTO_SCRIPT}" ${FORWARD_ARGS[@]+"${FORWARD_ARGS[@]}"}
fi
