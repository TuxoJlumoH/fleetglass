# Release Guide

Fleetglass releases are automated via GitHub Actions (`.github/workflows/release.yml`) upon pushing a version tag (`v*.*.*`).

## Release Artifacts

The release workflow produces:
- Signed desktop packages: `.deb`, `.rpm`, `.AppImage`, `.dmg`, `.msi`, `.exe`
- Signed updater archives and signatures:
  - Linux: `*.AppImage.tar.gz` and `.sig` (x86_64, aarch64)
  - macOS: `*.app.tar.gz` and `.sig` (x86_64, aarch64)
  - Windows: `*.nsis.zip` and `.sig` (x86_64)
- Release manifest: `latest.json` signed release metadata for `tauri-plugin-updater`
- Signed Android APKs: `arm64-v8a` and `x86_64`
- Software Bill of Materials (SBOM): CycloneDX JSON
- SHA-256 checksums: `SHA256SUMS.txt`

Draft releases are published on GitHub Releases.

## Homebrew Cask Distribution

Homebrew distribution is hosted via the project tap repository: `TuxoJlumoH/homebrew-fleetglass`.

### Publishing the Cask to the Tap

1. Once the GitHub release has finished building, render the cask for the release tag:
   ```bash
   scripts/render-cask.sh v0.5.0
   ```
   This populates version and SHA-256 checksums from `SHA256SUMS.txt` into `packaging/homebrew/fleetglass.rb`.

2. Push the rendered cask to the tap repository:
   ```bash
   git clone git@github.com:TuxoJlumoH/homebrew-fleetglass.git /tmp/homebrew-fleetglass
   mkdir -p /tmp/homebrew-fleetglass/Casks
   cp packaging/homebrew/fleetglass.rb /tmp/homebrew-fleetglass/Casks/fleetglass.rb
   cd /tmp/homebrew-fleetglass
   git add Casks/fleetglass.rb
   git commit -s -m "feat: release Fleetglass 0.5.0"
   git push origin main
   ```

### User Installation via Homebrew

Users can install Fleetglass using:
```bash
brew tap TuxoJlumoH/fleetglass
brew install --cask fleetglass
```
To upgrade:
```bash
brew upgrade --cask fleetglass
```

## In-App Auto-Updater

The desktop in-app auto-updater uses `tauri-plugin-updater` with Minisign cryptographic verification:
- Public key: `crates/app/tauri.conf.json` (`plugins.updater.pubkey`)
- Manifest endpoint: `https://github.com/TuxoJlumoH/fleetglass/releases/latest/download/latest.json`
- Update checks are strictly **off by default**.
- Users can opt-in to automatic checks at start-up (at most once every 24 hours) or trigger a check manually in Settings.
- Package manager installations (deb, rpm, Homebrew, Android) report update instructions instead of attempting an in-place overwrite.
