#!/usr/bin/env bash
# scripts/generate-latest-json.sh <tag> [artifacts_dir] [output_file]
#
# Generates latest.json manifest for tauri-plugin-updater from built release artifacts.
set -euo pipefail

if [[ $# -lt 1 || -z "$1" ]]; then
  echo "Usage: $0 <tag> [artifacts_dir] [output_file]" >&2
  exit 1
fi

TAG="$1"
VERSION="${TAG#v}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
ARTIFACTS_DIR="${2:-${REPO_ROOT}/upload}"
OUTPUT_FILE="${3:-${ARTIFACTS_DIR}/latest.json}"
REPO="${GITHUB_REPOSITORY:-TuxoJlumoH/fleetglass}"

mkdir -p "$(dirname "$OUTPUT_FILE")"

# Collect notes
NOTES_FILE="${REPO_ROOT}/docs/release-notes/${TAG}.md"
NOTES_LINK="https://github.com/${REPO}/releases/tag/${TAG}"
NOTES_TEXT=""
if [[ -f "$NOTES_FILE" ]]; then
  NOTES_TEXT="$(cat "$NOTES_FILE")"
else
  NOTES_TEXT="Fleetglass release ${TAG}. See release notes at ${NOTES_LINK}"
fi

PUB_DATE="$(date -u +"%Y-%m-%dT%H:%M:%SZ")"

node - "$TAG" "$NOTES_TEXT" "$PUB_DATE" "$ARTIFACTS_DIR" "$OUTPUT_FILE" "$REPO" <<'EOF'
const fs = require("node:fs");
const path = require("node:path");

const [, , tag, notes, pubDate, artifactsDir, outputFile, repo] = process.argv;

const manifest = {
  version: tag,
  notes: notes,
  pub_date: pubDate,
  platforms: {},
};

function findFile(dir, pattern) {
  if (!fs.existsSync(dir)) return null;
  const files = fs.readdirSync(dir);
  for (const f of files) {
    if (pattern.test(f) && !f.endsWith(".sig")) {
      return f;
    }
  }
  return null;
}

function readSig(dir, archiveFile) {
  if (!archiveFile) return null;
  const sigFile = path.join(dir, `${archiveFile}.sig`);
  if (fs.existsSync(sigFile)) {
    return fs.readFileSync(sigFile, "utf8").trim();
  }
  return null;
}

// Map platform target -> regex to find archive file in artifacts directory
const platformDefs = [
  { target: "linux-x86_64", regex: /(amd64|x86_64).*AppImage\.tar\.gz$/i },
  { target: "linux-aarch64", regex: /(arm64|aarch64).*AppImage\.tar\.gz$/i },
  { target: "darwin-x86_64", regex: /(x64|x86_64).*app\.tar\.gz$/i },
  { target: "darwin-aarch64", regex: /(arm64|aarch64).*app\.tar\.gz$/i },
  { target: "windows-x86_64", regex: /(x64|x86_64).*(\.nsis\.zip|\.zip)$/i },
];

for (const { target, regex } of platformDefs) {
  const archive = findFile(artifactsDir, regex);
  if (archive) {
    const signature = readSig(artifactsDir, archive);
    if (signature) {
      manifest.platforms[target] = {
        signature: signature,
        url: `https://github.com/${repo}/releases/download/${tag}/${archive}`,
      };
    } else {
      console.warn(`Warning: Signature file not found for ${archive}`);
    }
  }
}

// If no platforms found (e.g. dry-run with no artifacts built yet), provide dummy entries for test/dry-run
if (Object.keys(manifest.platforms).length === 0) {
  console.log("Note: No archive files found in artifacts directory; writing dry-run structure");
  for (const { target } of platformDefs) {
    manifest.platforms[target] = {
      signature: "untrusted comment: dry-run signature\nPLACEHOLDER_SIGNATURE\ntrusted comment: dry-run\nPLACEHOLDER",
      url: `https://github.com/${repo}/releases/download/${tag}/fleetglass-${target}-mock.tar.gz`,
    };
  }
}

fs.writeFileSync(outputFile, JSON.stringify(manifest, null, 2) + "\n");
console.log(`Wrote ${outputFile} with ${Object.keys(manifest.platforms).length} platform(s)`);
EOF
