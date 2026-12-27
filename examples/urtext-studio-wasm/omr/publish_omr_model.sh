#!/usr/bin/env bash
# Turnkey publisher for Urtext Studio OMR v2.1 MPBD `.safetensors` models.
#
# Verifies 16-byte SIMD128 alignment + < 6 MiB WASM transient arena budget,
# generates `model_manifest.json` with SHA-256 + metrics, stages into
# `examples/urtext-studio-wasm/web/models/`, and optionally publishes to
# a GitHub Release (recommended for 38.5 MB+ binaries instead of git commits).
#
# Usage:
#   ./examples/urtext-studio-wasm/omr/publish_omr_model.sh
#   ./examples/urtext-studio-wasm/omr/publish_omr_model.sh --profile 100mb
#   ./examples/urtext-studio-wasm/omr/publish_omr_model.sh --profile 100mb --gh-release omr-v2.1-100mb
#   ./examples/urtext-studio-wasm/omr/publish_omr_model.sh --profile 100mb --gh-release omr-v2.1-100mb --repo 1337farm/rattle
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../../.." && pwd)"
WEIGHTS_DIR="${SCRIPT_DIR}/weights"
STAGE_DIR="${REPO_ROOT}/examples/urtext-studio-wasm/web/models"
PROFILE="100mb"
QUANT="mpbd"
GH_RELEASE=""
GH_REPO=""

while [[ $# -gt 0 ]]; do
  case "$1" in
    --profile) PROFILE="$2"; shift 2 ;;
    --profile=*) PROFILE="${1#*=}"; shift ;;
    --quant) QUANT="$2"; shift 2 ;;
    --quant=*) QUANT="${1#*=}"; shift ;;
    --gh-release) GH_RELEASE="$2"; shift 2 ;;
    --gh-release=*) GH_RELEASE="${1#*=}"; shift ;;
    --repo) GH_REPO="$2"; shift 2 ;;
    --repo=*) GH_REPO="${1#*=}"; shift ;;
    --stage-dir) STAGE_DIR="$2"; shift 2 ;;
    --stage-dir=*) STAGE_DIR="${1#*=}"; shift ;;
    -h|--help) sed -n '2,13p' "$0"; exit 0 ;;
    *) echo "Unknown flag: $1" >&2; exit 2 ;;
  esac
done

PY_BIN="python3"
if [[ -x "${REPO_ROOT}/.omr_v2_work/.omr_venv/bin/python3" ]]; then
  PY_BIN="${REPO_ROOT}/.omr_v2_work/.omr_venv/bin/python3"
fi

ST_SRC="${WEIGHTS_DIR}/omr_tree_v2_generated_${PROFILE}_${QUANT}.safetensors"
REP_SRC="${WEIGHTS_DIR}/omr_tree_v2_generated_${PROFILE}_report.json"

if [[ ! -s "${ST_SRC}" ]]; then
  echo "ERROR: Model not found or empty: ${ST_SRC}" >&2
  exit 1
fi
if [[ ! -s "${REP_SRC}" ]]; then
  echo "ERROR: Report JSON not found or empty: ${REP_SRC}" >&2
  exit 1
fi

mkdir -p "${STAGE_DIR}"
ST_NAME="$(basename "${ST_SRC}")"
REP_NAME="$(basename "${REP_SRC}")"
ST_DST="${STAGE_DIR}/${ST_NAME}"
REP_DST="${STAGE_DIR}/${REP_NAME}"
MANIFEST_DST="${STAGE_DIR}/model_manifest.json"

echo "[PUBLISH] Verifying 16-byte SIMD128 alignment, arena budget & writing manifest..."
"${PY_BIN}" - << PYEOF
import hashlib, json, os, shutil, struct, sys

st_src = "${ST_SRC}"
rep_src = "${REP_SRC}"
st_dst = "${ST_DST}"
rep_dst = "${REP_DST}"
manifest_dst = "${MANIFEST_DST}"

with open(rep_src, "r", encoding="utf-8") as f:
    rep = json.load(f)

arena = rep.get("wasm_arena_budget", {})
assert arena.get("within_6mb_transient_budget") is True, f"Arena budget check failed: {arena}"

# Verify .safetensors header length and 16-byte alignment
file_bytes = os.path.getsize(st_src)
with open(st_src, "rb") as f:
    hdr_len = struct.unpack("<Q", f.read(8))[0]
    hdr_raw = f.read(hdr_len)
assert (8 + hdr_len) % 16 == 0, f"Header end not 16-byte aligned: {8 + hdr_len}"
hdr = json.loads(hdr_raw.decode("utf-8"))
meta = hdr.get("__metadata__", {})

# Compute SHA-256 streaming
h = hashlib.sha256()
with open(st_src, "rb") as f:
    for chunk in iter(lambda: f.read(1 << 20), b""):
        h.update(chunk)
sha256 = h.hexdigest()

shutil.copy2(st_src, st_dst)
shutil.copy2(rep_src, rep_dst)

manifest = {
    "model_file": os.path.basename(st_dst),
    "report_file": os.path.basename(rep_dst),
    "model_version": rep.get("model_version", meta.get("model_version")),
    "model_profile": rep.get("model_profile", meta.get("model_profile")),
    "quant_format": rep.get("quant_format", meta.get("quant_format")),
    "num_leaf_classes": rep.get("num_leaf_classes"),
    "file_bytes": file_bytes,
    "sha256": sha256,
    "data_base": 8 + hdr_len,
    "conformance_schema_version": rep.get("conformance_schema_version"),
    "conformance_sha256": rep.get("conformance_sha256"),
    "dataset_npz_sha256": rep.get("dataset_npz_sha256"),
    "metrics": rep.get("metrics", {}),
    "wasm_arena_budget": arena,
    "license_hygiene": meta.get("license_hygiene", "PD+CC0+SIL_OFL_1.1+URTEXT_GENERATED_CC0"),
}
with open(manifest_dst, "w", encoding="utf-8") as f:
    json.dump(manifest, f, indent=2)
print(f"[PUBLISH] Staged {st_dst} ({file_bytes:,} B)")
print(f"[PUBLISH] SHA-256: {sha256}")
print(f"[PUBLISH] Manifest: {manifest_dst}")
PYEOF

if [[ -n "${GH_RELEASE}" ]]; then
  if ! command -v gh >/dev/null 2>&1; then
    echo "ERROR: --gh-release requested, but 'gh' CLI is not installed (brew install gh)." >&2
    exit 1
  fi
  if [[ -z "${GH_REPO}" ]]; then
    origin_url="$(git -C "${REPO_ROOT}" remote get-url origin 2>/dev/null || true)"
    if [[ "${origin_url}" =~ github\.com[:/]([^/]+/[^/.]+)(\.git)?$ ]]; then
      GH_REPO="${BASH_REMATCH[1]}"
    else
      GH_REPO="1337farm/rattle"
    fi
  fi
  echo "[PUBLISH] Uploading to GitHub Release '${GH_RELEASE}' in '${GH_REPO}'..."
  if gh release view "${GH_RELEASE}" --repo "${GH_REPO}" >/dev/null 2>&1; then
    gh release upload "${GH_RELEASE}" "${ST_DST}" "${REP_DST}" "${MANIFEST_DST}" --repo "${GH_REPO}" --clobber
  else
    gh release create "${GH_RELEASE}" "${ST_DST}" "${REP_DST}" "${MANIFEST_DST}" \
      --repo "${GH_REPO}" \
      --title "Urtext Studio OMR ${PROFILE} (${QUANT})" \
      --notes "Verified 16-byte SIMD128 aligned MPBD v5.0 weights (${PROFILE}) and model_manifest.json."
  fi
  echo "[PUBLISH] GitHub Release '${GH_RELEASE}' updated."
fi

echo "[PUBLISH] Done! Staged files ready in ${STAGE_DIR}"
