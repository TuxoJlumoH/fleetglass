#!/usr/bin/env bash
# scripts/generate-latest-json.sh [--dry-run] <tag> [artifacts_dir] [output_file]
#
# Generates latest.json manifest for tauri-plugin-updater from built release artifacts.
set -euo pipefail

DRY_RUN=false
POSITIONAL_ARGS=()
for arg in "$@"; do
  case "$arg" in
    --dry-run)
      DRY_RUN=true
      ;;
    *)
      POSITIONAL_ARGS+=("$arg")
      ;;
  esac
done

if [[ ${#POSITIONAL_ARGS[@]} -lt 1 || -z "${POSITIONAL_ARGS[0]}" ]]; then
  echo "Usage: $0 [--dry-run] <tag> [artifacts_dir] [output_file]" >&2
  exit 1
fi

TAG="${POSITIONAL_ARGS[0]}"
VERSION="${TAG#v}"
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"
ARTIFACTS_DIR="${POSITIONAL_ARGS[1]:-${REPO_ROOT}/upload}"
OUTPUT_FILE="${POSITIONAL_ARGS[2]:-${ARTIFACTS_DIR}/latest.json}"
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

node - "$TAG" "$VERSION" "$NOTES_TEXT" "$PUB_DATE" "$ARTIFACTS_DIR" "$OUTPUT_FILE" "$REPO" "$DRY_RUN" <<'EOF'
const fs = require("node:fs");
const path = require("node:path");

const [, , tag, version, notes, pubDate, artifactsDir, outputFile, repo, dryRunArg] = process.argv;
const isDryRun = dryRunArg === "true";

const manifest = {
  version: version,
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

// Map platform target -> regex to find archive file in artifacts directory.
// Tauri v2 (createUpdaterArtifacts: true) produces:
// Linux: *.AppImage + *.AppImage.sig
// macOS: *.app.tar.gz + *.app.tar.gz.sig
// Windows: *-setup.exe + *-setup.exe.sig (or .nsis.zip/.zip)
// Android (F-04): fleetglass-android-arm64-v8a.apk / fleetglass-android-x86_64.apk + .sig
// Desktop Tauri clients ignore unknown platform keys.
const platformDefs = [
  { target: "linux-x86_64", regex: /(amd64|x86_64).*\.AppImage$/i },
  { target: "linux-aarch64", regex: /(arm64|aarch64).*\.AppImage$/i },
  { target: "darwin-x86_64", regex: /(x64|x86_64).*app\.tar\.gz$/i },
  { target: "darwin-aarch64", regex: /(arm64|aarch64).*app\.tar\.gz$/i },
  { target: "windows-x86_64", regex: /(x64|x86_64).*(-setup\.exe|\.nsis\.zip|\.zip)$/i },
  { target: "android-aarch64", regex: /android.*(arm64|aarch64).*\.apk$/i },
  { target: "android-x86_64", regex: /android.*x86_64.*\.apk$/i },
];

const missing = [];
for (const { target, regex } of platformDefs) {
  const archive = findFile(artifactsDir, regex);
  if (!archive) {
    missing.push(`${target}: archive matching ${regex} not found`);
    continue;
  }
  const signature = readSig(artifactsDir, archive);
  if (!signature) {
    missing.push(`${target}: signature file (${archive}.sig) not found`);
    continue;
  }
  manifest.platforms[target] = {
    signature: signature,
    url: `https://github.com/${repo}/releases/download/${tag}/${archive}`,
  };
}

if (missing.length > 0) {
  if (isDryRun) {
    console.log(`Dry-run: missing ${missing.length} platform(s), populating placeholder entries:`);
    for (const m of missing) {
      console.log(`  - ${m}`);
    }
    for (const { target } of platformDefs) {
      if (!manifest.platforms[target]) {
        const ext = target.startsWith("android-") ? "apk" : "tar.gz";
        manifest.platforms[target] = {
          signature: "untrusted comment: dry-run signature\nPLACEHOLDER_SIGNATURE\ntrusted comment: dry-run\nPLACEHOLDER",
          url: `https://github.com/${repo}/releases/download/${tag}/fleetglass-${target}-mock.${ext}`,
        };
      }
    }
  } else {
    console.error(`Error: Cannot generate release manifest. Missing required platform updater artifacts:`);
    for (const m of missing) {
      console.error(`  - ${m}`);
    }
    process.exit(1);
  }
}

fs.writeFileSync(outputFile, JSON.stringify(manifest, null, 2) + "\n");
console.log(`Wrote ${outputFile} with ${Object.keys(manifest.platforms).length} platform(s)`);
EOF
