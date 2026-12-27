#!/usr/bin/env bash
# SPDX-License-Identifier: LicenseRef-DanielWhite-Mandatory-Attribution-1.0
# Source: https://github.com/1337farm/licensing
# Copyright (c) 2026 Daniel White
#
# Hardware-Aware Auto-Detecting Launcher for Urtext Studio OMR v2 (Generated-Only).
#
# Automatically detects:
#   - OS & CPU architecture (macOS Apple Silicon arm64 vs Linux x86_64/arm64)
#   - RAM & CPU cores (auto-tunes VM memory, vCPUs, and batch size)
#   - Optimal GPU accelerator:
#       * macOS Apple Silicon (M1-M6+) -> Native macOS PyTorch Metal (MPS) + smolvm arm64 Linux VM for engravers
#       * Linux + NVIDIA GPU           -> Native host CUDA (or --vm-train for smolvm --cuda) + smolvm Linux VM for engravers
#       * CPU-only                     -> CPU training + smolvm (if available) or local engravers
#   - Engraver isolation runtime:
#       * Prefers `smolvm` microVM (zero host OS clutter, 1-second cleanup via --clean)
#       * Falls back to locally installed engravers if smolvm is absent (or use --install-smolvm)
#
# Usage (zero flags = full turnkey bootstrap: smolvm + engravers + PyTorch + 1gb MPBD v5.0 teacher):
#   ./examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh                    # Full teacher run (1gb, MPBD v5.0)
#   ./examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh --profile 100mb    # Smaller/faster 100mb run
#   ./examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh --train-only --profile 250mb \
#     --distill-from examples/urtext-studio-wasm/omr/weights/omr_tree_v2_1gb.pt  # Distill student from 1gb teacher
#   ./examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh --probe            # Hardware/runtime detection only
#   ./examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh --generate-only    # Dataset generation only
#   ./examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh --train-only       # Training only (reuse dataset)
#   ./examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh --clean            # Remove VM + scratch (keep weights)
#
set -euo pipefail
export OMR_RUN_T0="${OMR_RUN_T0:-$(date +%s)}"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../../.." && pwd)"
WORK_DIR="${WORK_DIR:-${REPO_ROOT}/.omr_v2_work}"
VENV_DIR="${VENV_DIR:-${WORK_DIR}/.omr_venv}"
OUT_WEIGHTS_DIR="${OUT_WEIGHTS_DIR:-${SCRIPT_DIR}/weights}"
VM_NAME="${VM_NAME:-omr-v2-gen}"

MODE="all"
INSTALL_SMOLVM=1
FORCE_LOCAL_GEN=0
FORCE_REGEN=0
VM_TRAIN=0
DATASET_SCALE="${DATASET_SCALE:-250k}"
PAGES_PER_BUCKET="${PAGES_PER_BUCKET:-800}"
LILYPOND_PAGES_PER_BUCKET="${LILYPOND_PAGES_PER_BUCKET:-400}"
ABC_PAGES_PER_BUCKET="${ABC_PAGES_PER_BUCKET:-250}"
VEXFLOW_PAGES_PER_BUCKET="${VEXFLOW_PAGES_PER_BUCKET:-250}"
MUSESCORE_PAGES_PER_BUCKET="${MUSESCORE_PAGES_PER_BUCKET:-250}"
URTEXT_SAMPLES_PER_CLASS="${URTEXT_SAMPLES_PER_CLASS:-1500}"
EPOCHS_TREE="${EPOCHS_TREE:-40}"
EPOCHS_T2A="${EPOCHS_T2A:-20}"
NUM_CLASSES="${NUM_CLASSES:-64}"
SEED="${SEED:-1337}"
FETCH_SMUFL_FONTS="${FETCH_SMUFL_FONTS:-1}"
PROFILE="${PROFILE:-1gb}"
QUANT="${QUANT:-mpbd}"
DISTILL_FROM="${DISTILL_FROM:-}"
DISTILL_TEMP="${DISTILL_TEMP:-2.0}"
DISTILL_ALPHA="${DISTILL_ALPHA:-0.5}"
LR="${LR:-0.0005}"

while [[ $# -gt 0 ]]; do
  arg="$1"
  case "$arg" in
    --probe) MODE="probe"; shift ;;
    --all) MODE="all"; shift ;;
    --generate-only) MODE="generate"; shift ;;
    --train-only) MODE="train"; shift ;;
    --clean) MODE="clean"; shift ;;
    --install-smolvm) INSTALL_SMOLVM=1; shift ;;
    --no-install-smolvm) INSTALL_SMOLVM=0; shift ;;
    --install-torch) MODE="install-torch"; shift ;;
    --local-gen) FORCE_LOCAL_GEN=1; shift ;;
    --force-regen) FORCE_REGEN=1; shift ;;
    --vm-train) VM_TRAIN=1; shift ;;
    --profile) PROFILE="$2"; shift 2 ;;
    --profile=*) PROFILE="${1#*=}"; shift ;;
    --lr) LR="$2"; shift 2 ;;
    --lr=*) LR="${1#*=}"; shift ;;
    --quant) QUANT="$2"; shift 2 ;;
    --quant=*) QUANT="${1#*=}"; shift ;;
    --distill-from) DISTILL_FROM="$2"; shift 2 ;;
    --distill-from=*) DISTILL_FROM="${1#*=}"; shift ;;
    --distill-temp) DISTILL_TEMP="$2"; shift 2 ;;
    --distill-temp=*) DISTILL_TEMP="${1#*=}"; shift ;;
    --distill-alpha) DISTILL_ALPHA="$2"; shift 2 ;;
    --distill-alpha=*) DISTILL_ALPHA="${1#*=}"; shift ;;
    --dataset-scale) DATASET_SCALE="$2"; shift 2 ;;
    --dataset-scale=*) DATASET_SCALE="${1#*=}"; shift ;;
    -h|--help)
      sed -n '2,28p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown option: $arg (use --help)" >&2
      exit 2
      ;;
  esac
done

if [[ "${DATASET_SCALE}" == "1m" || "${DATASET_SCALE}" == "1M" ]]; then
  PAGES_PER_BUCKET=3200
  LILYPOND_PAGES_PER_BUCKET=1600
  ABC_PAGES_PER_BUCKET=1000
  VEXFLOW_PAGES_PER_BUCKET=1000
  MUSESCORE_PAGES_PER_BUCKET=1000
  URTEXT_SAMPLES_PER_CLASS=6000
fi

# ---------------------------------------------------------------------------
# 1. Hardware, OS, Accelerator & Runtime Auto-Detection
# ---------------------------------------------------------------------------
HOST_OS="$(uname -s)"
HOST_ARCH="$(uname -m)"
HOST_CPUS=4
HOST_RAM_GB=8

if [[ "${HOST_OS}" == "Darwin" ]]; then
  HOST_CPUS="$(sysctl -n hw.ncpu 2>/dev/null || echo 8)"
  MEM_BYTES="$(sysctl -n hw.memsize 2>/dev/null || echo 17179869184)"
  HOST_RAM_GB="$(( MEM_BYTES / 1073741824 ))"
elif [[ "${HOST_OS}" == "Linux" ]]; then
  HOST_CPUS="$(nproc 2>/dev/null || echo 4)"
  if [[ -r /proc/meminfo ]]; then
    MEM_KB="$(awk '/MemTotal:/ {print $2}' /proc/meminfo)"
    HOST_RAM_GB="$(( MEM_KB / 1048576 ))"
  fi
fi

# Detect optimal hardware accelerator
ACCEL_KIND="cpu"
ACCEL_DETAIL="CPU-only"
if [[ "${HOST_OS}" == "Darwin" && "${HOST_ARCH}" == "arm64" ]]; then
  ACCEL_KIND="mps"
  CHIP_NAME="$(sysctl -n machdep.cpu.brand_string 2>/dev/null || echo "Apple Silicon")"
  ACCEL_DETAIL="Apple Metal (MPS) — ${CHIP_NAME}"
elif command -v nvidia-smi >/dev/null 2>&1 && nvidia-smi -L >/dev/null 2>&1; then
  ACCEL_KIND="cuda"
  GPU_NAME="$(nvidia-smi --query-gpu=name --format=csv,noheader 2>/dev/null | head -n 1 || echo "NVIDIA GPU")"
  ACCEL_DETAIL="NVIDIA CUDA — ${GPU_NAME}"
fi

# Auto-tune VM resources & training batch size from detected RAM/CPUs
VM_CPUS="${HOST_CPUS}"
if (( HOST_RAM_GB >= 32 )); then
  VM_MEM_MB=12288
  if [[ "${PROFILE}" == "1gb" && "${HOST_RAM_GB}" -le 36 ]]; then
    BATCH_SIZE="${BATCH_SIZE:-64}"
  else
    BATCH_SIZE="${BATCH_SIZE:-256}"
  fi
elif (( HOST_RAM_GB >= 16 )); then
  VM_MEM_MB=6144
  BATCH_SIZE="${BATCH_SIZE:-128}"
else
  VM_MEM_MB=3072
  BATCH_SIZE="${BATCH_SIZE:-64}"
fi

export PATH="${HOME}/.local/bin:${HOME}/.smolvm/bin:/opt/homebrew/bin:/usr/local/bin:${PATH}"
HAS_SMOLVM=0
if command -v smolvm >/dev/null 2>&1; then
  HAS_SMOLVM=1
fi

GEN_STRATEGY="local"
if (( FORCE_LOCAL_GEN == 0 && HAS_SMOLVM == 1 )); then
  GEN_STRATEGY="smolvm"
fi

TRAIN_STRATEGY="host_venv"
if [[ ${VM_TRAIN} -eq 1 && ${HAS_SMOLVM} -eq 1 && "${ACCEL_KIND}" == "cuda" ]]; then
  TRAIN_STRATEGY="smolvm_cuda"
fi

print_probe() {
  cat <<EOF
=== Urtext Studio OMR v2 — Hardware & Runtime Auto-Detection ===
  Host OS / Arch      : ${HOST_OS} / ${HOST_ARCH}
  CPU Cores / RAM     : ${HOST_CPUS} cores / ${HOST_RAM_GB} GB
  Optimal Accelerator : ${ACCEL_KIND} (${ACCEL_DETAIL})
  smolvm Installed    : $([[ ${HAS_SMOLVM} -eq 1 ]] && echo "yes ($(command -v smolvm))" || echo "no (auto-installs on run; pass --local-gen to skip)")
  Data-Gen Strategy   : ${GEN_STRATEGY} (VM budget: ${VM_CPUS} vCPUs, ${VM_MEM_MB} MiB RAM)
  Training Strategy   : ${TRAIN_STRATEGY} (device=${ACCEL_KIND}, batch_size=${BATCH_SIZE}, profile=${PROFILE}, quant=${QUANT}$([[ -n "${DISTILL_FROM}" ]] && echo ", distill=${DISTILL_FROM}" || true))
  Scratch / Venv Dir  : ${WORK_DIR}
  Output Weights Dir  : ${OUT_WEIGHTS_DIR}
EOF
}

if [[ "${MODE}" == "probe" ]]; then
  print_probe
  exit 0
fi

# ---------------------------------------------------------------------------
# 2. Clean Mode — Nuke VM + Scratch + Disposable Venv (Keep Only Weights!)
# ---------------------------------------------------------------------------
if [[ "${MODE}" == "clean" ]]; then
  echo "Cleaning up Urtext Studio OMR v2 VM and scratch data..."
  if [[ ${HAS_SMOLVM} -eq 1 ]]; then
    smolvm machine stop --name "${VM_NAME}" >/dev/null 2>&1 || smolvm machine stop "${VM_NAME}" >/dev/null 2>&1 || true
    smolvm machine delete --force --name "${VM_NAME}" >/dev/null 2>&1 || smolvm machine delete --name "${VM_NAME}" >/dev/null 2>&1 || true
    echo "  Deleted smolvm machine: ${VM_NAME}"
  fi
  if [[ -d "${WORK_DIR}" ]]; then
    rm -rf "${WORK_DIR}"
    echo "  Removed scratch & venv dir: ${WORK_DIR}"
  fi
  echo "Done! Trained weights in ${OUT_WEIGHTS_DIR} were preserved."
  exit 0
fi

# ---------------------------------------------------------------------------
# 3. Automatic smolvm Bootstrap (unless --local-gen, --no-install-smolvm, or --train-only/--install-torch)
# ---------------------------------------------------------------------------
if [[ ${INSTALL_SMOLVM} -eq 1 && ${FORCE_LOCAL_GEN} -eq 0 && ${HAS_SMOLVM} -eq 0 && ( "${MODE}" == "all" || "${MODE}" == "generate" || ${VM_TRAIN} -eq 1 ) ]]; then
  echo "[BOOTSTRAP] smolvm not found — installing automatically for isolated microVM engravers..."
  if [[ "${HOST_OS}" == "Darwin" ]] && command -v brew >/dev/null 2>&1; then
    NONINTERACTIVE=1 HOMEBREW_NO_AUTO_UPDATE=1 brew install smol-machines/tap/smolvm </dev/null || true
  else
    _SMOL_TMP="$(mktemp /tmp/install_smolvm.XXXXXX.sh)"
    if curl -sSL https://smolmachines.com/install.sh -o "${_SMOL_TMP}"; then
      yes | bash "${_SMOL_TMP}" || true
    fi
    rm -f "${_SMOL_TMP}"
  fi
  export PATH="${HOME}/.local/bin:${HOME}/.smolvm/bin:/opt/homebrew/bin:/usr/local/bin:${PATH}"
  hash -r 2>/dev/null || true
  if command -v smolvm >/dev/null 2>&1; then
    HAS_SMOLVM=1
    GEN_STRATEGY="smolvm"
    if (( VM_TRAIN == 1 )) && [[ "${ACCEL_KIND}" == "cuda" ]]; then
      TRAIN_STRATEGY="smolvm_cuda"
    fi
  else
    echo "  (Note: smolvm install unavailable in this environment; falling back to local engravers.)"
  fi
fi

if (( VM_TRAIN == 1 )) && [[ "${TRAIN_STRATEGY}" != "smolvm_cuda" ]]; then
  echo "ERROR: --vm-train requires Linux + NVIDIA CUDA + smolvm (detected accel=${ACCEL_KIND}, smolvm=${HAS_SMOLVM}). Omit --vm-train to use native ${ACCEL_KIND} host training." >&2
  exit 2
fi

print_probe
mkdir -p "${WORK_DIR}/dataset" "${OUT_WEIGHTS_DIR}"

# ---------------------------------------------------------------------------
# 4. Stage 0–2: Multi-Engraver Data Generation (smolvm microVM or local)
# ---------------------------------------------------------------------------
run_data_generation() {
  if [[ "${GEN_STRATEGY}" == "smolvm" ]]; then
    echo ""
    echo "[GEN/smolvm] Launching isolated Ubuntu 24.04 microVM '${VM_NAME}' (${VM_CPUS} vCPU, ${VM_MEM_MB} MiB)..."
    # Create persistent-for-run VM if not already present (note: smolvm uses --mem, not --memory)
    if ! (smolvm machine ls --quiet 2>/dev/null | grep -Fxq "${VM_NAME}" || smolvm machine list 2>/dev/null | grep -qw "${VM_NAME}"); then
      smolvm machine create \
        --name "${VM_NAME}" \
        --image ubuntu:24.04 \
        --net \
        --cpus "${VM_CPUS}" \
        --mem "${VM_MEM_MB}" \
        -v "${REPO_ROOT}:/repo" \
        -v "${WORK_DIR}:/work"
    fi
    echo "[GEN/smolvm] Starting microVM '${VM_NAME}'..."
    smolvm machine start --name "${VM_NAME}" >/dev/null 2>&1 || smolvm machine start "${VM_NAME}" >/dev/null 2>&1 || true

    # Provision core engravers + WeasyPrint system deps + optional MuseScore cleanly inside the microVM
    smolvm machine exec --name "${VM_NAME}" -- /bin/bash -lc '
      set -euo pipefail
      if [[ ! -f /opt/.omr_provisioned_v2 ]]; then
        export DEBIAN_FRONTEND=noninteractive
        echo "[GEN/smolvm] First-time VM provisioning (cached after completion):"
        echo "  [1/4] Updating apt package index..."
        apt-get update -qq
        echo "  [2/4] Installing LilyPond, abcm2ps, Node.js, and WeasyPrint system libs..."
        apt-get install -y -qq --no-install-recommends -o Dpkg::Options::="--force-confdef" -o Dpkg::Options::="--force-confold" \
          python3 python3-pip python3-venv curl ca-certificates \
          libpango-1.0-0 libpangoft2-1.0-0 libharfbuzz0b libgdk-pixbuf-2.0-0 libcairo2 libffi8 \
          libgl1 libglib2.0-0 fonts-liberation fonts-dejavu-core \
          lilypond abcm2ps nodejs npm
        # Optional MuseScore CLI (best-effort; package name varies across Ubuntu releases/arches)
        apt-get install -y -qq --no-install-recommends musescore3 2>/dev/null \
          || apt-get install -y -qq --no-install-recommends musescore 2>/dev/null \
          || echo "  (Note: musescore apt package unavailable on this arch; continuing with 5 other engravers)"
        echo "  [3/4] Installing Python engraver packages (verovio, weasyprint, opencv, pillow, pypdfium2)..."
        python3 -m pip install --break-system-packages --quiet \
          verovio weasyprint numpy opencv-python-headless pillow pypdfium2
        echo "  [4/4] Installing VexFlow + jsdom via npm..."
        mkdir -p /opt/omr-node
        npm --prefix /opt/omr-node install --no-audit --no-fund --silent vexflow jsdom
        touch /opt/.omr_provisioned_v2
        echo "[GEN/smolvm] Provisioning complete and cached."
      else
        echo "[GEN/smolvm] Using cached engraver provisioning (/opt/.omr_provisioned_v2)."
      fi
      echo "=== Active Engravers Inside smolvm ==="
      echo "  verovio   : $(python3 -c "import verovio; print(verovio.toolkit().getVersion())")"
      echo "  lilypond  : $(lilypond --version 2>/dev/null | head -n 1 || echo missing)"
      echo "  abcm2ps   : $(abcm2ps -V 2>&1 | head -n 1 || echo missing)"
      echo "  vexflow   : $(NODE_PATH=/opt/omr-node/node_modules node /repo/examples/urtext-studio-wasm/omr/generate_vexflow_omr_tree.mjs --check && echo ready || echo missing)"
      echo "  musescore : $(command -v mscore4 || command -v mscore || command -v musescore3 || command -v musescore || echo unavailable)"
    '

    # Run Stage 0-2 inside the VM (all installed engravers + 10 SIL OFL SMuFL fonts -> /work/dataset)
    # Stream /work/progress.log from the host in real time because smolvm exec buffers VM stdio until exit.
    : > "${WORK_DIR}/progress.log"
    echo "[GEN/smolvm] Streaming live progress from ${WORK_DIR}/progress.log..."
    tail -n 0 -F "${WORK_DIR}/progress.log" 2>/dev/null &
    _TAIL_PID=$!
    _stop_tail() { kill "${_TAIL_PID}" 2>/dev/null || true; wait "${_TAIL_PID}" 2>/dev/null || true; }
    trap _stop_tail EXIT INT TERM
    smolvm machine exec --name "${VM_NAME}" -- /bin/bash -lc "
      set -euo pipefail
      export PYTHONUNBUFFERED=1
      export OMR_PROGRESS_LOG=/work/progress.log
      export OMR_RUN_T0="${OMR_RUN_T0}"
      export NODE_PATH=/opt/omr-node/node_modules
      export QT_QPA_PLATFORM=offscreen
      if [[ '${FETCH_SMUFL_FONTS}' == '1' ]]; then
        echo '[Stage 1/3] Fetching SIL OFL SMuFL fonts...' >> /work/progress.log
        python3 /repo/examples/urtext-studio-wasm/omr/fetch_smufl_ofl_fonts.py \
          --out-dir /work/smufl_fonts --fonts all || true
      fi
      echo '[Stage 2/3] Generating native Urtext glyph crops (${URTEXT_SAMPLES_PER_CLASS}/class)...' >> /work/progress.log
      python3 /repo/examples/urtext-studio-wasm/omr/generate_urtext_glyph_crops.py \
        --out /work/urtext_glyphs.npz \
        --per-class '${URTEXT_SAMPLES_PER_CLASS}' \
        --workers 0 \
        --seed '${SEED}'
      echo '[Stage 3/3] Generating multi-engraver pages & packing NPZ...' >> /work/progress.log
      python3 /repo/examples/urtext-studio-wasm/omr/generate_hierarchical_omr_tree.py \
        --out-dir /work/dataset \
        --pages-per-bucket '${PAGES_PER_BUCKET}' \
        --lilypond-pages-per-bucket '${LILYPOND_PAGES_PER_BUCKET}' \
        --abc-pages-per-bucket '${ABC_PAGES_PER_BUCKET}' \
        --vexflow-pages-per-bucket '${VEXFLOW_PAGES_PER_BUCKET}' \
        --musescore-pages-per-bucket '${MUSESCORE_PAGES_PER_BUCKET}' \
        --smufl-fonts-dir /work/smufl_fonts \
        --urtext-crops-npz /work/urtext_glyphs.npz \
        --workers 0 \
        --emit-npz \
        --seed '${SEED}'
    "
    _stop_tail
    trap - EXIT INT TERM
    echo "[GEN/smolvm] Dataset ready at ${WORK_DIR}/dataset/tier2a_hierarchical_stress.npz"
  else
    echo ""
    echo "[GEN/local] smolvm not detected (or --local-gen set); using local engravers..."
    if [[ "${FETCH_SMUFL_FONTS}" == "1" ]]; then
      python3 "${SCRIPT_DIR}/fetch_smufl_ofl_fonts.py" --out-dir "${WORK_DIR}/smufl_fonts" --fonts all || true
    fi
    python3 "${SCRIPT_DIR}/generate_urtext_glyph_crops.py" \
      --out "${WORK_DIR}/urtext_glyphs.npz" \
      --per-class "${URTEXT_SAMPLES_PER_CLASS}" \
      --seed "${SEED}"
    python3 "${SCRIPT_DIR}/generate_hierarchical_omr_tree.py" \
      --out-dir "${WORK_DIR}/dataset" \
      --pages-per-bucket "${PAGES_PER_BUCKET}" \
      --lilypond-pages-per-bucket "${LILYPOND_PAGES_PER_BUCKET}" \
      --abc-pages-per-bucket "${ABC_PAGES_PER_BUCKET}" \
      --vexflow-pages-per-bucket "${VEXFLOW_PAGES_PER_BUCKET}" \
      --musescore-pages-per-bucket "${MUSESCORE_PAGES_PER_BUCKET}" \
      --smufl-fonts-dir "${WORK_DIR}/smufl_fonts" \
      --urtext-crops-npz "${WORK_DIR}/urtext_glyphs.npz" \
      --emit-npz \
      --seed "${SEED}"
  fi
}

# ---------------------------------------------------------------------------
# 5. Stage 3–5: Native Hardware-Accelerated Training (MPS / CUDA / CPU)
# ---------------------------------------------------------------------------
ensure_torch_venv() {
  # Create isolated disposable Python venv with PyTorch + training deps (numpy, pillow, opencv-python-headless).
  # Uses PyTorch CPU wheel on Linux CPU-only hosts (~220 MB vs 2+ GB CUDA) and falls back cleanly when ensurepip is absent.
  if [[ ! -x "${VENV_DIR}/bin/python3" ]] || ! "${VENV_DIR}/bin/python3" -c "import torch, numpy, PIL, cv2" 2>/dev/null; then
    echo ""
    echo "[TORCH] Setting up isolated training venv at ${VENV_DIR} (accel=${ACCEL_KIND}, os=${HOST_OS})..."
    if [[ ! -x "${VENV_DIR}/bin/python3" ]]; then
      rm -rf "${VENV_DIR}"
      if ! python3 -m venv --system-site-packages "${VENV_DIR}" >/dev/null 2>&1; then
        rm -rf "${VENV_DIR}"
        python3 -m venv --without-pip --system-site-packages "${VENV_DIR}"
      fi
    fi
    local MISSING_PKGS=()
    "${VENV_DIR}/bin/python3" -c "import torch" 2>/dev/null || MISSING_PKGS+=(torch)
    "${VENV_DIR}/bin/python3" -c "import numpy" 2>/dev/null || MISSING_PKGS+=(numpy)
    "${VENV_DIR}/bin/python3" -c "import PIL" 2>/dev/null || MISSING_PKGS+=(pillow)
    "${VENV_DIR}/bin/python3" -c "import cv2" 2>/dev/null || MISSING_PKGS+=(opencv-python-headless)
    if (( ${#MISSING_PKGS[@]} > 0 )); then
      local PIP_INDEX_ARGS=()
      if [[ "${HOST_OS}" == "Linux" && "${ACCEL_KIND}" == "cpu" ]]; then
        PIP_INDEX_ARGS=(--extra-index-url https://download.pytorch.org/whl/cpu)
      fi
      if [[ -x "${VENV_DIR}/bin/pip" ]]; then
        "${VENV_DIR}/bin/pip" install --no-cache-dir --quiet ${PIP_INDEX_ARGS[@]+"${PIP_INDEX_ARGS[@]}"} "${MISSING_PKGS[@]}"
      else
        local SITE_PKGS
        SITE_PKGS="$("${VENV_DIR}/bin/python3" -c 'import sysconfig; print(sysconfig.get_path("purelib"))')"
        python3 -m pip install --no-cache-dir --quiet --target "${SITE_PKGS}" ${PIP_INDEX_ARGS[@]+"${PIP_INDEX_ARGS[@]}"} "${MISSING_PKGS[@]}"
      fi
    fi
    "${VENV_DIR}/bin/python3" -c "import torch, numpy, PIL, cv2; print('[TORCH] Ready:', torch.__version__, 'cuda=', torch.cuda.is_available())"
  fi
}

run_training() {
  local DATASET_NPZ="${WORK_DIR}/dataset/tier2a_hierarchical_stress.npz"
  if [[ ! -f "${DATASET_NPZ}" ]]; then
    echo "ERROR: Dataset not found at ${DATASET_NPZ}. Run without --train-only first." >&2
    exit 1
  fi

  if [[ "${TRAIN_STRATEGY}" == "smolvm_cuda" ]]; then
    echo ""
    echo "[TRAIN/smolvm-cuda] Running training inside smolvm microVM '${VM_NAME}'..."
    smolvm machine exec --name "${VM_NAME}" -- /bin/bash -lc "
      set -euo pipefail
      python3 -c 'import torch' 2>/dev/null || python3 -m pip install --break-system-packages --no-cache-dir --quiet torch
      PYTHONUNBUFFERED=1 OMR_PROGRESS_LOG=/work/progress.log python3 /repo/examples/urtext-studio-wasm/omr/train_omr_v2_tree.py \
        --dataset-npz /work/dataset/tier2a_hierarchical_stress.npz \
        --out /repo/examples/urtext-studio-wasm/omr/weights/omr_tree_v2_generated_${PROFILE}_${QUANT}.safetensors \
        --report-json /repo/examples/urtext-studio-wasm/omr/weights/omr_tree_v2_generated_report.json \
        --num-classes '${NUM_CLASSES}' --epochs '${EPOCHS_TREE}' --batch-size '${BATCH_SIZE}' \
        --lr '${LR}' --backend torch --profile '${PROFILE}' --quant '${QUANT}' \
        --save-pt /repo/examples/urtext-studio-wasm/omr/weights/omr_tree_v2_${PROFILE}.pt \
        ${DISTILL_FROM:+--distill-from '${DISTILL_FROM}' --distill-temp '${DISTILL_TEMP}' --distill-alpha '${DISTILL_ALPHA}'} \
        --seed '${SEED}'
    "
    return 0
  fi

  ensure_torch_venv

  local PY="${VENV_DIR}/bin/python3"
  if [[ "${ACCEL_KIND}" == "mps" ]]; then
    export PYTORCH_ENABLE_MPS_FALLBACK=1
  fi

  echo ""
  local OUT_ST_FILE="${OUT_WEIGHTS_DIR}/omr_tree_v2_generated_i8.safetensors"
  if [[ "${PROFILE}" != "nano" || "${QUANT}" != "int8" ]]; then
    OUT_ST_FILE="${OUT_WEIGHTS_DIR}/omr_tree_v2_generated_${PROFILE}_${QUANT}.safetensors"
  fi
  local OUT_PT_FILE="${OUT_WEIGHTS_DIR}/omr_tree_v2_${PROFILE}.pt"
  local DISTILL_ARGS=()
  if [[ -n "${DISTILL_FROM}" ]]; then
    DISTILL_ARGS=(--distill-from "${DISTILL_FROM}" --distill-temp "${DISTILL_TEMP}" --distill-alpha "${DISTILL_ALPHA}")
  fi
  echo "[TRAIN] Joint multi-head OMR v2 Tree on ${ACCEL_KIND} (${EPOCHS_TREE} epochs, batch=${BATCH_SIZE}, profile=${PROFILE}, quant=${QUANT})..."
  PYTHONUNBUFFERED=1 OMR_PROGRESS_LOG="${WORK_DIR}/progress.log" "${PY}" "${SCRIPT_DIR}/train_omr_v2_tree.py" \
    --dataset-npz "${DATASET_NPZ}" \
    --out "${OUT_ST_FILE}" \
    --profile "${PROFILE}" \
    --quant "${QUANT}" \
    --report-json "${OUT_WEIGHTS_DIR}/omr_tree_v2_generated_${PROFILE}_report.json" \
    --num-classes "${NUM_CLASSES}" \
    --epochs "${EPOCHS_TREE}" \
    --batch-size "${BATCH_SIZE}" \
    --lr "${LR}" \
    --backend auto \
    --save-pt "${OUT_PT_FILE}" \
    ${DISTILL_ARGS[@]+"${DISTILL_ARGS[@]}"} \
    --seed "${SEED}"

  echo ""
  echo "[TRAIN] ConvNeXt-Tiny-T2a backbone on ${ACCEL_KIND} (${EPOCHS_T2A} epochs, batch=${BATCH_SIZE})..."
  "${PY}" "${SCRIPT_DIR}/train_tier2a_torch.py" \
    --dataset "${DATASET_NPZ}" \
    --out "${OUT_WEIGHTS_DIR}/ConvNeXt-Tiny-T2a_generated_v2_int8.safetensors" \
    --metadata-json "${OUT_WEIGHTS_DIR}/tier2a_generated_v2_report.json" \
    --holdout-json "${OUT_WEIGHTS_DIR}/tier2a_generated_v2_holdout.json" \
    --epochs "${EPOCHS_T2A}" \
    --batch-size "${BATCH_SIZE}" \
    --seed "${SEED}"

  echo ""
  echo "[VERIFY] Checking 16-byte SIMD128 .safetensors alignment & < 6 MiB WASM transient arena..."
  PYTHONPATH="${SCRIPT_DIR}" "${PY}" - "${OUT_ST_FILE}" "${PROFILE}" << 'PYEOF'
import sys
from omr_tree_v2_model import compute_tree_v2_arena_layout, verify_tree_v2_safetensors_alignment
path = sys.argv[1]
from omr_mpbd import get_model_profile
prof = get_model_profile(sys.argv[2])
align = verify_tree_v2_safetensors_alignment(path, max_bytes=max(5_500_000, prof.disk_budget_bytes))
arena = compute_tree_v2_arena_layout(weights_bytes=int(align["total_bytes"]))
assert arena.within_6mb_transient_budget, "Transient arena exceeded 6 MiB budget!"
print("VERIFIED:", align, "transient_bytes=", arena.transient_zone_bytes)
PYEOF

  echo ""
  echo "DONE! Weights saved to ${OUT_WEIGHTS_DIR}"
  echo "To wipe the smolvm microVM, disposable venv, and scratch dataset cleanly:"
  echo "  ./examples/urtext-studio-wasm/omr/run_omr_v2_auto.sh --clean"
}

if [[ "${MODE}" == "install-torch" ]]; then
  ensure_torch_venv
  exit 0
fi
CACHED_DATASET_NPZ="${WORK_DIR}/dataset/tier2a_hierarchical_stress.npz"
if [[ "${MODE}" == "generate" ]]; then
  run_data_generation
elif [[ "${MODE}" == "all" ]]; then
  if [[ -s "${CACHED_DATASET_NPZ}" && "${FORCE_REGEN}" -eq 0 ]]; then
    echo "[GEN/cache] Reusing existing dataset at ${CACHED_DATASET_NPZ} (pass --force-regen to rebuild)."
  else
    run_data_generation
  fi
fi
if [[ "${MODE}" == "all" || "${MODE}" == "train" ]]; then
  run_training
fi
