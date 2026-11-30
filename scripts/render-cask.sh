#!/usr/bin/env bash
# scripts/render-cask.sh <tag> [sha256sums_file] [output_file]
#
# Renders the Homebrew Cask formula (packaging/homebrew/fleetglass.rb.in)
# by populating version and SHA-256 sums from the release's SHA256SUMS.
set -euo pipefail

if [[ $# -lt 1 || -z "$1" ]]; then
  echo "Usage: $0 <tag> [sha256sums_file] [output_file]" >&2
  echo "Example: $0 v0.5.0 dist-artifacts/SHA256SUMS.txt" >&2
  exit 1
fi

TAG="$1"
VERSION="${TAG#v}"
SUMS_FILE="${2:-}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
TEMPLATE="${REPO_ROOT}/packaging/homebrew/fleetglass.rb.in"
OUTPUT_FILE="${3:-${REPO_ROOT}/packaging/homebrew/fleetglass.rb}"

if [[ ! -f "$TEMPLATE" ]]; then
  echo "Error: Template not found at $TEMPLATE" >&2
  exit 1
fi

SUMS_DATA=""
if [[ -n "$SUMS_FILE" && "$SUMS_FILE" == "-" ]]; then
  SUMS_DATA="$(cat)"
elif [[ -n "$SUMS_FILE" && -e "$SUMS_FILE" ]]; then
  SUMS_DATA="$(cat "$SUMS_FILE")"
elif [[ -f "${REPO_ROOT}/upload/SHA256SUMS.txt" ]]; then
  SUMS_DATA="$(cat "${REPO_ROOT}/upload/SHA256SUMS.txt")"
elif [[ -f "${REPO_ROOT}/dist-artifacts/SHA256SUMS.txt" ]]; then
  SUMS_DATA="$(cat "${REPO_ROOT}/dist-artifacts/SHA256SUMS.txt")"
elif [[ -f "${REPO_ROOT}/SHA256SUMS.txt" ]]; then
  SUMS_DATA="$(cat "${REPO_ROOT}/SHA256SUMS.txt")"
else
  # Attempt download from GitHub Releases
  DOWNLOAD_URL="https://github.com/TuxoJlumoH/fleetglass/releases/download/${TAG}/SHA256SUMS.txt"
  echo "Fetching SHA256SUMS from ${DOWNLOAD_URL}..." >&2
  if ! SUMS_DATA="$(curl -fsSL "$DOWNLOAD_URL" 2>/dev/null)"; then
    echo "Warning: Could not fetch SHA256SUMS from GitHub. Looking for local dmgs or fallback..." >&2
  fi
fi

SHA256_ARM64=""
SHA256_INTEL=""

if [[ -n "$SUMS_DATA" ]]; then
  SHA256_ARM64="$(grep -E "Fleetglass_.*_aarch64\.dmg" <<< "$SUMS_DATA" | awk '{print $1}' | head -n1 || true)"
  SHA256_INTEL="$(grep -E "Fleetglass_.*_x64\.dmg" <<< "$SUMS_DATA" | awk '{print $1}' | head -n1 || true)"
fi

# Fallback: check if local .dmg files exist in target/release/bundle/dmg or dist-artifacts
if [[ -z "$SHA256_ARM64" ]]; then
  arm_dmg="$(find "${REPO_ROOT}" -type f -name "*aarch64.dmg" 2>/dev/null | head -n1 || true)"
  if [[ -n "$arm_dmg" ]]; then
    SHA256_ARM64="$(sha256sum "$arm_dmg" | awk '{print $1}')"
  fi
fi

if [[ -z "$SHA256_INTEL" ]]; then
  intel_dmg="$(find "${REPO_ROOT}" -type f -name "*x64.dmg" 2>/dev/null | head -n1 || true)"
  if [[ -n "$intel_dmg" ]]; then
    SHA256_INTEL="$(sha256sum "$intel_dmg" | awk '{print $1}')"
  fi
fi

# Dry-run placeholder fallback if sums are not yet available (e.g. before release build)
if [[ -z "$SHA256_ARM64" ]]; then
  echo "Note: arm64 dmg hash not found, using placeholder" >&2
  SHA256_ARM64="0000000000000000000000000000000000000000000000000000000000000000"
fi

if [[ -z "$SHA256_INTEL" ]]; then
  echo "Note: intel dmg hash not found, using placeholder" >&2
  SHA256_INTEL="0000000000000000000000000000000000000000000000000000000000000000"
fi

echo "Rendering Homebrew Cask:" >&2
echo "  Version:      ${VERSION}" >&2
echo "  ARM64 SHA256: ${SHA256_ARM64}" >&2
echo "  Intel SHA256: ${SHA256_INTEL}" >&2

RENDERED="$(sed \
  -e "s/@VERSION@/${VERSION}/g" \
  -e "s/@SHA256_ARM64@/${SHA256_ARM64}/g" \
  -e "s/@SHA256_INTEL@/${SHA256_INTEL}/g" \
  "$TEMPLATE")"

if [[ "$OUTPUT_FILE" == "-" ]]; then
  echo "$RENDERED"
else
  mkdir -p "$(dirname "$OUTPUT_FILE")"
  echo "$RENDERED" > "$OUTPUT_FILE"
  echo "Wrote $OUTPUT_FILE" >&2
fi
