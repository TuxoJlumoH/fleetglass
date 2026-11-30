#!/usr/bin/env bash
# scripts/test-render-cask.sh
#
# Verifies Homebrew Cask formula rendering and CLI options (task 05-06).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

echo "==> Testing render-cask.sh..."

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

# Test 1: Dry-run populates placeholder zeroes
echo "Test 1: Dry-run mode populates placeholder zeroes"
"${SCRIPT_DIR}/render-cask.sh" --dry-run v0.5.0 "" "${TMP_DIR}/dry-run-cask.rb"

if ! grep -q 'sha256 arm:   "0000000000000000000000000000000000000000000000000000000000000000"' "${TMP_DIR}/dry-run-cask.rb"; then
  echo "FAIL: dry-run did not contain arm64 placeholder sha256" >&2
  exit 1
fi
if ! grep -q 'intel: "0000000000000000000000000000000000000000000000000000000000000000"' "${TMP_DIR}/dry-run-cask.rb"; then
  echo "FAIL: dry-run did not contain intel placeholder sha256" >&2
  exit 1
fi
if ! grep -q 'version "0.5.0"' "${TMP_DIR}/dry-run-cask.rb"; then
  echo "FAIL: dry-run did not contain version 0.5.0" >&2
  exit 1
fi
echo "OK: Dry-run cask formula rendered successfully with placeholders"

# Test 2: Missing checksums without --dry-run must fail with non-zero exit code
echo "Test 2: Missing checksums without --dry-run must fail"
touch "${TMP_DIR}/empty.txt"
set +e
"${SCRIPT_DIR}/render-cask.sh" v0.5.0 "${TMP_DIR}/empty.txt" "${TMP_DIR}/fail.rb" 2>/dev/null
EXIT_CODE=$?
set -e

if [[ $EXIT_CODE -eq 0 ]]; then
  echo "FAIL: Expected render-cask.sh to exit with non-zero when checksums are empty and --dry-run is omitted" >&2
  exit 1
fi

set +e
"${SCRIPT_DIR}/render-cask.sh" v0.0.0-nonexistent-release-tag "" "${TMP_DIR}/fail-remote.rb" 2>/dev/null
EXIT_CODE=$?
set -e

if [[ $EXIT_CODE -eq 0 ]]; then
  echo "FAIL: Expected render-cask.sh to exit with non-zero when remote fetch fails and --dry-run is omitted" >&2
  exit 1
fi
echo "OK: render-cask.sh failed with non-zero exit code on missing checksums without --dry-run"

# Test 3: Providing real SHA256SUMS file extracts hashes
echo "Test 3: Providing real SHA256SUMS file populates correct hashes"
cat > "${TMP_DIR}/SHA256SUMS.txt" <<'EOF'
1111111111111111111111111111111111111111111111111111111111111111  Fleetglass_0.5.0_aarch64.dmg
2222222222222222222222222222222222222222222222222222222222222222  Fleetglass_0.5.0_x64.dmg
EOF

"${SCRIPT_DIR}/render-cask.sh" v0.5.0 "${TMP_DIR}/SHA256SUMS.txt" "${TMP_DIR}/real-cask.rb"

if ! grep -q 'sha256 arm:   "1111111111111111111111111111111111111111111111111111111111111111"' "${TMP_DIR}/real-cask.rb"; then
  echo "FAIL: real-cask did not contain extracted arm64 sha256" >&2
  exit 1
fi
if ! grep -q 'intel: "2222222222222222222222222222222222222222222222222222222222222222"' "${TMP_DIR}/real-cask.rb"; then
  echo "FAIL: real-cask did not contain extracted intel sha256" >&2
  exit 1
fi

# Verify stanza order: zap must precede caveats
zap_line="$(grep -n 'zap trash:' "${TMP_DIR}/real-cask.rb" | cut -d: -f1)"
caveats_line="$(grep -n 'caveats <<~EOS' "${TMP_DIR}/real-cask.rb" | cut -d: -f1)"
if (( zap_line >= caveats_line )); then
  echo "FAIL: zap stanza (line $zap_line) must precede caveats (line $caveats_line)" >&2
  exit 1
fi
echo "OK: Stanza order valid (zap precedes caveats)"

echo "==> All render-cask tests passed."
