#!/usr/bin/env bash
# scripts/test-generate-latest-json.sh
#
# Verifies latest.json manifest generation for tauri-plugin-updater (task 05-06).
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

echo "==> Testing latest.json generation..."

TMP_DIR="$(mktemp -d)"
trap 'rm -rf "$TMP_DIR"' EXIT

# Test 1: Dry-run without artifacts
echo "Test 1: Dry-run mode without artifacts"
"${SCRIPT_DIR}/generate-latest-json.sh" --dry-run v0.5.0 "${TMP_DIR}/empty" "${TMP_DIR}/dry-run-latest.json"

if [[ ! -f "${TMP_DIR}/dry-run-latest.json" ]]; then
  echo "FAIL: dry-run latest.json was not created" >&2
  exit 1
fi

node - "${TMP_DIR}/dry-run-latest.json" <<'EOF'
const fs = require("node:fs");
const manifest = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
if (manifest.version !== "0.5.0") throw new Error(`Unexpected version: ${manifest.version}`);
if (!manifest.pub_date) throw new Error("Missing pub_date");
const requiredPlatforms = [
  "linux-x86_64",
  "linux-aarch64",
  "darwin-x86_64",
  "darwin-aarch64",
  "windows-x86_64",
  "android-aarch64",
  "android-x86_64",
];
for (const p of requiredPlatforms) {
  if (!manifest.platforms[p]) throw new Error(`Missing platform in dry-run: ${p}`);
  if (!manifest.platforms[p].url) throw new Error(`Missing url for ${p}`);
  if (!manifest.platforms[p].signature) throw new Error(`Missing signature for ${p}`);
}
console.log("OK: Dry-run manifest has all 7 required platforms and valid format");
EOF

# Test 2: Generation with mock archives and signatures matching Tauri v2 artifacts
echo "Test 2: Generation with simulated release artifacts"
MOCK_DIR="${TMP_DIR}/mock-artifacts"
mkdir -p "$MOCK_DIR"

# Linux x86_64 (.AppImage)
echo "appimage.content" > "${MOCK_DIR}/fleetglass_0.5.0_amd64.AppImage"
echo "untrusted comment: signature from minisign secret key
RWQ79DQncybbodeybGf+TTF4pFRsVkpv0IzeWR5QSpmOdJHI04P3N54+QLINUX_X64
trusted comment: timestamp:1733000000
0.5.0" > "${MOCK_DIR}/fleetglass_0.5.0_amd64.AppImage.sig"

# Linux aarch64 (.AppImage)
echo "appimage.aarch64.content" > "${MOCK_DIR}/fleetglass_0.5.0_aarch64.AppImage"
echo "untrusted comment: signature from minisign secret key
RWQ79DQncybbodeybGf+TTF4pFRsVkpv0IzeWR5QSpmOdJHI04P3N54+QLINUX_ARM64
trusted comment: timestamp:1733000000
0.5.0" > "${MOCK_DIR}/fleetglass_0.5.0_aarch64.AppImage.sig"

# Darwin aarch64 (.app.tar.gz)
echo "darwin.arm64.tar.gz content" > "${MOCK_DIR}/Fleetglass_0.5.0_aarch64.app.tar.gz"
echo "untrusted comment: signature from minisign secret key
RWQ79DQncybbodeybGf+TTF4pFRsVkpv0IzeWR5QSpmOdJHI04P3N54+QDARWIN_ARM64
trusted comment: timestamp:1733000000
0.5.0" > "${MOCK_DIR}/Fleetglass_0.5.0_aarch64.app.tar.gz.sig"

# Darwin x86_64 (.app.tar.gz)
echo "darwin.x64.tar.gz content" > "${MOCK_DIR}/Fleetglass_0.5.0_x64.app.tar.gz"
echo "untrusted comment: signature from minisign secret key
RWQ79DQncybbodeybGf+TTF4pFRsVkpv0IzeWR5QSpmOdJHI04P3N54+QDARWIN_X64
trusted comment: timestamp:1733000000
0.5.0" > "${MOCK_DIR}/Fleetglass_0.5.0_x64.app.tar.gz.sig"

# Windows x86_64 (-setup.exe)
echo "windows.x64.exe content" > "${MOCK_DIR}/Fleetglass_0.5.0_x64-setup.exe"
echo "untrusted comment: signature from minisign secret key
RWQ79DQncybbodeybGf+TTF4pFRsVkpv0IzeWR5QSpmOdJHI04P3N54+QWIN_X64
trusted comment: timestamp:1733000000
0.5.0" > "${MOCK_DIR}/Fleetglass_0.5.0_x64-setup.exe.sig"

# Test 2a: Desktop-only artifacts without Android APKs must fail when not --dry-run
echo "Test 2a: Missing Android artifacts without --dry-run must fail"
set +e
"${SCRIPT_DIR}/generate-latest-json.sh" v0.5.0 "$MOCK_DIR" "${TMP_DIR}/missing-android-latest.json" 2>/dev/null
MISSING_ANDROID_EXIT=$?
set -e
if [[ $MISSING_ANDROID_EXIT -eq 0 ]]; then
  echo "FAIL: Expected generate-latest-json.sh to fail when Android APKs are missing" >&2
  exit 1
fi
echo "OK: generate-latest-json.sh rejected release missing Android entries"

# Android arm64-v8a (.apk)
echo "android.arm64.apk content" > "${MOCK_DIR}/fleetglass-android-arm64-v8a.apk"
echo "untrusted comment: signature from minisign secret key
RWQ79DQncybbodeybGf+TTF4pFRsVkpv0IzeWR5QSpmOdJHI04P3N54+QANDROID_ARM64
trusted comment: timestamp:1733000000
0.5.0" > "${MOCK_DIR}/fleetglass-android-arm64-v8a.apk.sig"

# Android x86_64 (.apk)
echo "android.x86_64.apk content" > "${MOCK_DIR}/fleetglass-android-x86_64.apk"
echo "untrusted comment: signature from minisign secret key
RWQ79DQncybbodeybGf+TTF4pFRsVkpv0IzeWR5QSpmOdJHI04P3N54+QANDROID_X64
trusted comment: timestamp:1733000000
0.5.0" > "${MOCK_DIR}/fleetglass-android-x86_64.apk.sig"

"${SCRIPT_DIR}/generate-latest-json.sh" v0.5.0 "$MOCK_DIR" "${TMP_DIR}/release-latest.json"

node - "${TMP_DIR}/release-latest.json" <<'EOF'
const fs = require("node:fs");
const manifest = JSON.parse(fs.readFileSync(process.argv[2], "utf8"));
if (manifest.version !== "0.5.0") throw new Error(`Unexpected version: ${manifest.version}`);
const platforms = Object.keys(manifest.platforms);
if (platforms.length !== 7) throw new Error(`Expected 7 platforms, got ${platforms.length}`);

if (!manifest.platforms["linux-x86_64"].signature.includes("LINUX_X64")) {
  throw new Error("Invalid signature content for linux-x86_64");
}
if (!manifest.platforms["linux-x86_64"].url.includes("fleetglass_0.5.0_amd64.AppImage")) {
  throw new Error("Invalid url for linux-x86_64");
}
if (!manifest.platforms["windows-x86_64"].url.includes("Fleetglass_0.5.0_x64-setup.exe")) {
  throw new Error("Invalid url for windows-x86_64");
}
if (!manifest.platforms["darwin-aarch64"].url.includes("Fleetglass_0.5.0_aarch64.app.tar.gz")) {
  throw new Error("Invalid url for darwin-aarch64");
}
if (!manifest.platforms["android-aarch64"].signature.includes("ANDROID_ARM64")) {
  throw new Error("Invalid signature content for android-aarch64");
}
if (!manifest.platforms["android-aarch64"].url.endsWith("/fleetglass-android-arm64-v8a.apk")) {
  throw new Error(`Invalid url for android-aarch64: ${manifest.platforms["android-aarch64"].url}`);
}
if (!manifest.platforms["android-x86_64"].signature.includes("ANDROID_X64")) {
  throw new Error("Invalid signature content for android-x86_64");
}
if (!manifest.platforms["android-x86_64"].url.endsWith("/fleetglass-android-x86_64.apk")) {
  throw new Error(`Invalid url for android-x86_64: ${manifest.platforms["android-x86_64"].url}`);
}
console.log("OK: Release manifest successfully extracted real signature contents and generated platform URLs");
EOF

# Test 3: Failure without --dry-run when artifacts are missing
echo "Test 3: Missing artifacts without --dry-run must fail"
set +e
"${SCRIPT_DIR}/generate-latest-json.sh" v0.5.0 "${TMP_DIR}/empty" "${TMP_DIR}/failed-latest.json" 2>/dev/null
EXIT_CODE=$?
set -e

if [[ $EXIT_CODE -eq 0 ]]; then
  echo "FAIL: Expected generate-latest-json.sh to exit with non-zero when artifacts are missing" >&2
  exit 1
fi
echo "OK: generate-latest-json.sh failed as expected when artifacts are missing and --dry-run was not set"

echo "==> All latest.json tests passed."
