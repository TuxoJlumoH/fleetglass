//! Installation method detection and update helpers (task 05-06, F-04).

use std::path::Path;

#[cfg(any(target_os = "android", test))]
use std::collections::HashMap;
#[cfg(any(target_os = "android", test))]
use std::io::Read;
#[cfg(target_os = "android")]
use std::path::PathBuf;
#[cfg(target_os = "android")]
use std::sync::Arc;
#[cfg(target_os = "android")]
use std::time::Duration;

#[cfg(any(target_os = "android", test))]
use fleetglass_core::api::UpdateInfo;
#[cfg(target_os = "android")]
use fleetglass_core::api::{ErrorKind, IpcError};
#[cfg(any(target_os = "android", test))]
use serde::Deserialize;

/// Default release manifest endpoint used when `tauri.conf.json` does not override it.
#[cfg(any(target_os = "android", test))]
pub const DEFAULT_UPDATE_ENDPOINT: &str =
    "https://github.com/TuxoJlumoH/fleetglass/releases/latest/download/latest.json";

/// HTTP timeout for fetching `latest.json` on Android.
#[cfg(target_os = "android")]
pub const MANIFEST_TIMEOUT: Duration = Duration::from_secs(15);

/// Maximum size allowed for a downloaded Android APK (200 MiB).
#[cfg(target_os = "android")]
pub const MAX_APK_BYTES: u64 = 200 * 1024 * 1024;

/// Cache subdirectory holding downloaded APKs exposed through Android `FileProvider`.
#[cfg(target_os = "android")]
pub const UPDATES_SUBDIR: &str = "updates";

/// User-facing guidance when Android requires enabling "Install unknown apps" first.
#[cfg(target_os = "android")]
pub const ANDROID_NEEDS_PERMISSION_MSG: &str =
    "Allow Fleetglass to install apps in the screen that just opened, then tap Install again.";

/// User-facing guidance once the verified APK has been handed to Android's package installer.
#[cfg(target_os = "android")]
pub const ANDROID_INSTALLER_STARTED_MSG: &str = "Android will ask you to confirm the install.";

/// How Fleetglass was installed on the current system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallationType {
    /// Linux AppImage: updater can directly download and replace the AppImage.
    AppImage,
    /// Debian / Ubuntu package (.deb): managed by apt / dpkg.
    Deb,
    /// Red Hat / Fedora package (.rpm): managed by dnf / rpm.
    Rpm,
    /// macOS Homebrew Cask: managed by `brew`.
    Homebrew,
    /// Android APK: updater downloads, verifies minisign signature, and hands off to the system installer.
    Android,
    /// Windows standalone / NSIS installer: updater can replace.
    Windows,
    /// macOS standalone application / DMG bundle: updater can replace.
    MacApp,
    /// Other Linux or package manager install (Flatpak, AUR, etc.).
    OtherPackage,
}

impl InstallationType {
    /// Returns true if the in-app auto-updater can install this update directly.
    pub fn can_install(&self) -> bool {
        matches!(
            self,
            Self::AppImage | Self::Windows | Self::MacApp | Self::Android
        )
    }

    /// User-facing instructions when an update must be applied through a package manager.
    pub fn package_manager_instruction(&self) -> Option<String> {
        match self {
            Self::AppImage | Self::Windows | Self::MacApp | Self::Android => None,
            Self::Deb => Some(
                "Update through your package manager (apt update && apt install --only-upgrade fleetglass)"
                    .to_string(),
            ),
            Self::Rpm => {
                Some("Update through your package manager (dnf upgrade fleetglass)".to_string())
            }
            Self::Homebrew => Some(
                "Update through your package manager (brew upgrade --cask fleetglass)".to_string(),
            ),
            Self::OtherPackage => Some("Update through your package manager".to_string()),
        }
    }
}

/// Pure detection logic taking environmental signals for unit testability.
pub fn detect_installation_type_from(
    env_override: Option<&str>,
    target_os: &str,
    has_appimage_env: bool,
    has_homebrew_cask: bool,
    has_debian_version: bool,
    has_redhat_release: bool,
) -> InstallationType {
    if let Some(override_val) = env_override {
        match override_val.trim().to_ascii_lowercase().as_str() {
            "appimage" => return InstallationType::AppImage,
            "deb" => return InstallationType::Deb,
            "rpm" => return InstallationType::Rpm,
            "homebrew" | "brew" => return InstallationType::Homebrew,
            "android" => return InstallationType::Android,
            "windows" => return InstallationType::Windows,
            "mac" | "macos" | "dmg" => return InstallationType::MacApp,
            "other" | "flatpak" | "aur" => return InstallationType::OtherPackage,
            _ => {}
        }
    }

    match target_os {
        "android" => InstallationType::Android,
        "macos" => {
            if has_homebrew_cask {
                InstallationType::Homebrew
            } else {
                InstallationType::MacApp
            }
        }
        "windows" => InstallationType::Windows,
        "linux" => {
            if has_appimage_env {
                InstallationType::AppImage
            } else if has_debian_version {
                InstallationType::Deb
            } else if has_redhat_release {
                InstallationType::Rpm
            } else {
                InstallationType::OtherPackage
            }
        }
        _ => InstallationType::OtherPackage,
    }
}

/// Detects the installation type on the current runtime system.
pub fn detect_installation_type() -> InstallationType {
    let env_override = std::env::var("FLEETGLASS_INSTALL_TYPE")
        .or_else(|_| std::env::var("FLEETGLASS_PACKAGE_MANAGER"))
        .ok();
    let has_appimage = std::env::var("APPIMAGE").is_ok();
    let has_brew = Path::new("/opt/homebrew/Caskroom/fleetglass").exists()
        || Path::new("/usr/local/Caskroom/fleetglass").exists();
    let has_deb = Path::new("/etc/debian_version").exists();
    let has_rpm = Path::new("/etc/redhat-release").exists()
        || Path::new("/etc/fedora-release").exists()
        || Path::new("/etc/centos-release").exists();

    #[cfg(target_os = "android")]
    let target_os = "android";
    #[cfg(target_os = "macos")]
    let target_os = "macos";
    #[cfg(target_os = "windows")]
    let target_os = "windows";
    #[cfg(all(target_os = "linux", not(target_os = "android")))]
    let target_os = "linux";
    #[cfg(not(any(
        target_os = "android",
        target_os = "macos",
        target_os = "windows",
        target_os = "linux"
    )))]
    let target_os = "other";

    detect_installation_type_from(
        env_override.as_deref(),
        target_os,
        has_appimage,
        has_brew,
        has_deb,
        has_rpm,
    )
}

/// Parsed `latest.json` release manifest (shared format with `tauri-plugin-updater`).
#[cfg(any(target_os = "android", test))]
#[derive(Debug, Clone, Deserialize)]
pub struct ReleaseManifest {
    pub version: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub pub_date: Option<String>,
    #[serde(default)]
    pub platforms: HashMap<String, PlatformAsset>,
}

/// One platform download entry in `latest.json`.
#[cfg(any(target_os = "android", test))]
#[derive(Debug, Clone, Deserialize)]
pub struct PlatformAsset {
    pub url: String,
    pub signature: String,
}

/// Verified candidate update selected for the current Android device architecture.
#[cfg(any(target_os = "android", test))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedAndroidUpdate {
    pub info: UpdateInfo,
    pub url: String,
    pub signature: String,
}

/// Maps `std::env::consts::ARCH` to the Android key in `latest.json`.
#[cfg(any(target_os = "android", test))]
pub fn android_platform_key(arch: &str) -> Option<&'static str> {
    match arch {
        "aarch64" => Some("android-aarch64"),
        "x86_64" => Some("android-x86_64"),
        _ => None,
    }
}

/// Parses a `latest.json` manifest body.
#[cfg(any(target_os = "android", test))]
pub fn parse_release_manifest(body: &str) -> Result<ReleaseManifest, String> {
    serde_json::from_str(body).map_err(|e| format!("invalid update manifest: {e}"))
}

/// Returns `true` when `candidate` is strictly newer than `current` according to semver.
#[cfg(any(target_os = "android", test))]
pub fn is_newer_version(current: &str, candidate: &str) -> Result<bool, String> {
    let cur = semver::Version::parse(current.trim().trim_start_matches('v'))
        .map_err(|e| format!("invalid current version '{current}': {e}"))?;
    let cand = semver::Version::parse(candidate.trim().trim_start_matches('v'))
        .map_err(|e| format!("invalid release version '{candidate}': {e}"))?;
    Ok(cand > cur)
}

/// Picks the Android APK entry matching `arch` if `manifest.version` is newer than `current_version`.
#[cfg(any(target_os = "android", test))]
pub fn select_android_update(
    manifest: &ReleaseManifest,
    current_version: &str,
    arch: &str,
) -> Result<Option<SelectedAndroidUpdate>, String> {
    if !is_newer_version(current_version, &manifest.version)? {
        return Ok(None);
    }

    let key = android_platform_key(arch)
        .ok_or_else(|| format!("unsupported Android architecture: {arch}"))?;
    let asset = manifest
        .platforms
        .get(key)
        .ok_or_else(|| format!("release manifest has no entry for {key}"))?;

    let url = asset.url.trim();
    if !url.starts_with("https://") {
        return Err(format!("refusing non-HTTPS update URL for {key}"));
    }
    let signature = asset.signature.trim();
    if signature.is_empty() {
        return Err(format!("release manifest is missing signature for {key}"));
    }

    let version = manifest.version.trim().trim_start_matches('v').to_owned();
    Ok(Some(SelectedAndroidUpdate {
        info: UpdateInfo {
            current_version: current_version.trim().trim_start_matches('v').to_owned(),
            version,
            notes: manifest.notes.clone(),
            pub_date: manifest.pub_date.clone(),
            can_install: true,
            package_manager_instruction: None,
        },
        url: url.to_owned(),
        signature: signature.to_owned(),
    }))
}

/// Extracts `plugins.updater.pubkey` from Tauri's `Config.plugins.0` map (`tauri.conf.json`).
#[cfg(any(target_os = "android", test))]
pub fn extract_updater_pubkey(
    plugins: &HashMap<String, serde_json::Value>,
) -> Result<&str, String> {
    plugins
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(|k| k.as_str())
        .map(str::trim)
        .filter(|k| !k.is_empty())
        .ok_or_else(|| "updater public key is missing from app config".to_owned())
}

/// Extracts the first `plugins.updater.endpoints` URL from Tauri's `Config.plugins.0` map,
/// falling back to [`DEFAULT_UPDATE_ENDPOINT`].
#[cfg(any(target_os = "android", test))]
pub fn extract_updater_endpoint(plugins: &HashMap<String, serde_json::Value>) -> &str {
    plugins
        .get("updater")
        .and_then(|u| u.get("endpoints"))
        .and_then(|e| e.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|u| u.starts_with("https://"))
        .unwrap_or(DEFAULT_UPDATE_ENDPOINT)
}

/// Decodes a base64-wrapped minisign key/signature (the format Tauri uses) or returns plain text.
#[cfg(any(target_os = "android", test))]
pub fn decode_base64_or_plain(s: &str) -> Result<String, String> {
    use base64::Engine as _;
    let trimmed = s.trim();
    if trimmed.starts_with("untrusted comment:") {
        return Ok(trimmed.to_owned());
    }
    if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(trimmed)
        && let Ok(text) = String::from_utf8(bytes)
        && text.starts_with("untrusted comment:")
    {
        return Ok(text);
    }
    Ok(trimmed.to_owned())
}

#[cfg(any(target_os = "android", test))]
fn decode_pubkey_and_signature(
    signature_str: &str,
    pubkey_str: &str,
) -> Result<(minisign_verify::PublicKey, minisign_verify::Signature), String> {
    use minisign_verify::{PublicKey, Signature};

    let pubkey_raw = decode_base64_or_plain(pubkey_str)?;
    let pk = if pubkey_raw.starts_with("untrusted comment:") {
        PublicKey::decode(&pubkey_raw).map_err(|e| format!("invalid public key: {e}"))?
    } else {
        PublicKey::from_base64(&pubkey_raw).map_err(|e| format!("invalid public key: {e}"))?
    };

    let sig_raw = decode_base64_or_plain(signature_str)?;
    let sig = Signature::decode(&sig_raw).map_err(|e| format!("invalid signature format: {e}"))?;
    Ok((pk, sig))
}

/// Verifies a minisign signature over an in-memory payload (rejects legacy non-prehashed signatures).
#[cfg(test)]
pub fn verify_minisign_signature(
    payload: &[u8],
    signature_str: &str,
    pubkey_str: &str,
) -> Result<(), String> {
    let (pk, sig) = decode_pubkey_and_signature(signature_str, pubkey_str)?;
    pk.verify(payload, &sig, false)
        .map_err(|e| format!("signature check failed: {e}"))
}

/// Streams bytes from `reader` through minisign's prehashed verifier in constant memory.
#[cfg(any(target_os = "android", test))]
pub fn verify_minisign_reader<R: Read>(
    mut reader: R,
    signature_str: &str,
    pubkey_str: &str,
) -> Result<(), String> {
    let (pk, sig) = decode_pubkey_and_signature(signature_str, pubkey_str)?;
    let mut verifier = pk
        .verify_stream(&sig)
        .map_err(|e| format!("signature check failed: {e}"))?;
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("reading file for verification failed: {e}"))?;
        if n == 0 {
            break;
        }
        verifier.update(&buf[..n]);
    }
    verifier
        .finalize()
        .map_err(|e| format!("signature check failed: {e}"))
}

/// Verifies a minisign signature against a file on disk using streaming verification.
#[cfg(any(target_os = "android", test))]
pub fn verify_minisign_file(
    path: &Path,
    signature_str: &str,
    pubkey_str: &str,
) -> Result<(), String> {
    let file =
        std::fs::File::open(path).map_err(|e| format!("cannot open APK for verification: {e}"))?;
    verify_minisign_reader(file, signature_str, pubkey_str)
}

/// Builds a safe, traversal-free filename inside the `updates/` cache directory.
#[cfg(any(target_os = "android", test))]
pub fn apk_file_name(version: &str, arch: &str) -> String {
    let sanitize = |raw: &str| -> String {
        raw.chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '.' || *c == '-' || *c == '_')
            .take(40)
            .collect()
    };
    let ver = sanitize(version.trim().trim_start_matches('v'));
    let arch_clean = sanitize(arch);
    let ver = if ver.is_empty() {
        "update".to_owned()
    } else {
        ver
    };
    let arch_clean = if arch_clean.is_empty() {
        "android".to_owned()
    } else {
        arch_clean
    };
    format!("fleetglass-{ver}-{arch_clean}.apk")
}

/// Deletes older files inside `dir`, keeping `keep` if provided.
#[cfg(any(target_os = "android", test))]
pub fn prune_updates_dir(dir: &Path, keep: Option<&Path>) -> std::io::Result<()> {
    if !dir.is_dir() {
        return Ok(());
    }
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if keep.is_some_and(|k| k == path) {
            continue;
        }
        if path.is_file() {
            let _ = std::fs::remove_file(&path);
        }
    }
    Ok(())
}

/// Builds a rustls-only `reqwest::Client` using `ring` and `webpki-root-certs`.
///
/// Android does not initialise `rustls-platform-verifier` from JNI (ADR 0004), so constructing
/// an explicit `rustls::ClientConfig` avoids panicking on HTTPS requests.
#[cfg(target_os = "android")]
fn build_android_http_client(
    timeout: Duration,
    read_timeout: Option<Duration>,
) -> Result<reqwest::Client, String> {
    let mut roots = rustls::RootCertStore::empty();
    let (added, _ignored) =
        roots.add_parsable_certificates(webpki_root_certs::TLS_SERVER_ROOT_CERTS.iter().cloned());
    if added == 0 {
        return Err("failed to load TLS root certificates".to_owned());
    }
    let tls_config = rustls::ClientConfig::builder_with_provider(Arc::new(
        rustls::crypto::ring::default_provider(),
    ))
    .with_safe_default_protocol_versions()
    .map_err(|e| format!("failed to configure TLS: {e}"))?
    .with_root_certificates(roots)
    .with_no_client_auth();

    let mut builder = reqwest::Client::builder()
        .connect_timeout(MANIFEST_TIMEOUT)
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::limited(10))
        .user_agent(format!("fleetglass/{}", env!("CARGO_PKG_VERSION")))
        .tls_backend_preconfigured(tls_config);
    if let Some(rt) = read_timeout {
        builder = builder.read_timeout(rt);
    }
    builder
        .build()
        .map_err(|e| format!("failed to build HTTP client: {e}"))
}

/// Fetches `latest.json` and returns the matching Android update if newer than `current_version`.
#[cfg(target_os = "android")]
pub async fn check_android_update(
    endpoint: &str,
    current_version: &str,
    arch: &str,
) -> Result<Option<SelectedAndroidUpdate>, IpcError> {
    let client = build_android_http_client(MANIFEST_TIMEOUT, None).map_err(|msg| IpcError {
        kind: ErrorKind::UpdateCheckFailed,
        message: msg,
    })?;

    let resp = client.get(endpoint).send().await.map_err(|e| IpcError {
        kind: ErrorKind::UpdateCheckFailed,
        message: format!("Update check failed: {e}"),
    })?;
    let resp = resp.error_for_status().map_err(|e| IpcError {
        kind: ErrorKind::UpdateCheckFailed,
        message: format!("Update check failed: {e}"),
    })?;
    if resp.url().scheme() != "https" {
        return Err(IpcError {
            kind: ErrorKind::UpdateCheckFailed,
            message: "Update check redirected to a non-HTTPS URL".to_owned(),
        });
    }
    let body = resp.text().await.map_err(|e| IpcError {
        kind: ErrorKind::UpdateCheckFailed,
        message: format!("Failed to read update manifest: {e}"),
    })?;

    let manifest = parse_release_manifest(&body).map_err(|msg| IpcError {
        kind: ErrorKind::UpdateCheckFailed,
        message: msg,
    })?;
    select_android_update(&manifest, current_version, arch).map_err(|msg| IpcError {
        kind: ErrorKind::UpdateCheckFailed,
        message: msg,
    })
}

/// Downloads the selected Android APK into `updates_dir` (enforcing [`MAX_APK_BYTES`]),
/// deletes older APKs there, and verifies its minisign signature against `pubkey`.
/// On signature failure the downloaded file is deleted before returning [`ErrorKind::UpdateSignatureFailed`].
#[cfg(target_os = "android")]
pub async fn download_and_verify_android_apk(
    selected: &SelectedAndroidUpdate,
    pubkey: &str,
    updates_dir: &Path,
    arch: &str,
) -> Result<PathBuf, IpcError> {
    use std::io::Write as _;

    let updates_dir = updates_dir.to_path_buf();
    let dest = updates_dir.join(apk_file_name(&selected.info.version, arch));

    // Reuse an already-downloaded APK for this exact version only if it still passes full
    // minisign verification (e.g. when retrying after granting "Install unknown apps").
    let dest_check = dest.clone();
    let updates_check = updates_dir.clone();
    let sig_check = selected.signature.clone();
    let pubkey_check = pubkey.to_owned();
    let already_verified = tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&updates_check)
            .map_err(|e| format!("cannot create updates cache directory: {e}"))?;
        if dest_check.is_file()
            && verify_minisign_file(&dest_check, &sig_check, &pubkey_check).is_ok()
        {
            let _ = prune_updates_dir(&updates_check, Some(&dest_check));
            return Ok(true);
        }
        let _ = prune_updates_dir(&updates_check, None);
        Ok::<bool, String>(false)
    })
    .await
    .map_err(|e| IpcError {
        kind: ErrorKind::UpdateCheckFailed,
        message: format!("update cache task failed: {e}"),
    })?
    .map_err(|msg| IpcError {
        kind: ErrorKind::UpdateCheckFailed,
        message: msg,
    })?;

    if already_verified {
        return Ok(dest);
    }

    let client = build_android_http_client(Duration::from_secs(300), Some(Duration::from_secs(30)))
        .map_err(|msg| IpcError {
            kind: ErrorKind::UpdateCheckFailed,
            message: msg,
        })?;

    let mut resp = client
        .get(&selected.url)
        .send()
        .await
        .map_err(|e| IpcError {
            kind: ErrorKind::UpdateCheckFailed,
            message: format!("Failed to download update: {e}"),
        })?
        .error_for_status()
        .map_err(|e| IpcError {
            kind: ErrorKind::UpdateCheckFailed,
            message: format!("Failed to download update: {e}"),
        })?;

    if resp.url().scheme() != "https" {
        return Err(IpcError {
            kind: ErrorKind::UpdateCheckFailed,
            message: "Refusing non-HTTPS APK download redirect".to_owned(),
        });
    }

    if let Some(len) = resp.content_length()
        && len > MAX_APK_BYTES
    {
        return Err(IpcError {
            kind: ErrorKind::UpdateCheckFailed,
            message: format!(
                "Update APK is too large ({len} bytes; limit is {} MiB)",
                MAX_APK_BYTES / (1024 * 1024)
            ),
        });
    }

    let (tx, mut rx) = tokio::sync::mpsc::channel::<Vec<u8>>(4);
    let dest_write = dest.clone();
    let writer_handle = tokio::task::spawn_blocking(move || -> Result<u64, String> {
        let mut file = std::fs::File::create(&dest_write)
            .map_err(|e| format!("cannot create APK file: {e}"))?;
        let mut written: u64 = 0;
        while let Some(chunk) = rx.blocking_recv() {
            written = written.saturating_add(chunk.len() as u64);
            if written > MAX_APK_BYTES {
                drop(file);
                let _ = std::fs::remove_file(&dest_write);
                return Err(format!(
                    "Update APK exceeds the {} MiB size limit",
                    MAX_APK_BYTES / (1024 * 1024)
                ));
            }
            if let Err(e) = file.write_all(&chunk) {
                drop(file);
                let _ = std::fs::remove_file(&dest_write);
                return Err(format!("failed writing APK to cache: {e}"));
            }
        }
        if let Err(e) = file.flush() {
            drop(file);
            let _ = std::fs::remove_file(&dest_write);
            return Err(format!("failed flushing APK file: {e}"));
        }
        Ok(written)
    });

    let mut download_err: Option<String> = None;
    let mut received: u64 = 0;
    loop {
        match resp.chunk().await {
            Ok(Some(chunk)) => {
                received = received.saturating_add(chunk.len() as u64);
                if received > MAX_APK_BYTES {
                    download_err = Some(format!(
                        "Update APK exceeds the {} MiB size limit",
                        MAX_APK_BYTES / (1024 * 1024)
                    ));
                    break;
                }
                if tx.send(chunk.to_vec()).await.is_err() {
                    break;
                }
            }
            Ok(None) => break,
            Err(e) => {
                download_err = Some(format!("Failed while downloading update: {e}"));
                break;
            }
        }
    }
    drop(tx);

    let write_res = writer_handle.await.map_err(|e| {
        let _ = std::fs::remove_file(&dest);
        IpcError {
            kind: ErrorKind::UpdateCheckFailed,
            message: format!("APK download writer failed: {e}"),
        }
    })?;

    if let Some(err_msg) = download_err {
        let _ = std::fs::remove_file(&dest);
        return Err(IpcError {
            kind: ErrorKind::UpdateCheckFailed,
            message: err_msg,
        });
    }
    write_res.map_err(|msg| {
        let _ = std::fs::remove_file(&dest);
        IpcError {
            kind: ErrorKind::UpdateCheckFailed,
            message: msg,
        }
    })?;

    // Verify minisign signature of the downloaded file on disk; delete on any failure.
    let dest_verify = dest.clone();
    let sig_verify = selected.signature.clone();
    let pubkey_verify = pubkey.to_owned();
    let verify_res = tokio::task::spawn_blocking(move || {
        let result = verify_minisign_file(&dest_verify, &sig_verify, &pubkey_verify);
        if result.is_err() {
            let _ = std::fs::remove_file(&dest_verify);
        }
        result
    })
    .await
    .map_err(|e| {
        let _ = std::fs::remove_file(&dest);
        IpcError {
            kind: ErrorKind::UpdateSignatureFailed,
            message: format!("signature check failed: {e}"),
        }
    })?;

    verify_res.map_err(|msg| IpcError {
        kind: ErrorKind::UpdateSignatureFailed,
        message: msg,
    })?;

    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALID_PUBKEY: &str = "RWQf6LRCGA9i53mlYecO4IzT51TGPpvWucNSCh1CBM0QTaLn73Y7GFO3";
    const VALID_SIG: &str = "untrusted comment: signature from minisign secret key\n\
RUQf6LRCGA9i559r3g7V1qNyJDApGip8MfqcadIgT9CuhV3EMhHoN1mGTkUidF/z7SrlQgXdy8ofjb7bNJJylDOocrCo8KLzZwo=\n\
trusted comment: timestamp:1556193335\tfile:test\n\
y/rUw2y8/hOUYjZU71eHp/Wo1KZ40fGy2VJEDl34XMJM+TX48Ss/17u3IvIfbVR1FkZZSNCisQbuQY+bHwhEBg==";

    #[test]
    fn detects_all_installation_types() {
        assert_eq!(
            detect_installation_type_from(None, "android", false, false, false, false),
            InstallationType::Android
        );
        assert!(InstallationType::Android.can_install());
        assert_eq!(
            InstallationType::Android.package_manager_instruction(),
            None
        );

        assert_eq!(
            detect_installation_type_from(None, "macos", false, true, false, false),
            InstallationType::Homebrew
        );
        assert!(!InstallationType::Homebrew.can_install());
        assert!(
            InstallationType::Homebrew
                .package_manager_instruction()
                .unwrap()
                .contains("brew upgrade --cask fleetglass")
        );

        assert_eq!(
            detect_installation_type_from(None, "macos", false, false, false, false),
            InstallationType::MacApp
        );
        assert!(InstallationType::MacApp.can_install());
        assert_eq!(InstallationType::MacApp.package_manager_instruction(), None);

        assert_eq!(
            detect_installation_type_from(None, "linux", true, false, false, false),
            InstallationType::AppImage
        );
        assert!(InstallationType::AppImage.can_install());

        assert_eq!(
            detect_installation_type_from(None, "linux", false, false, true, false),
            InstallationType::Deb
        );
        assert!(!InstallationType::Deb.can_install());
        assert!(
            InstallationType::Deb
                .package_manager_instruction()
                .unwrap()
                .contains("apt")
        );

        assert_eq!(
            detect_installation_type_from(None, "linux", false, false, false, true),
            InstallationType::Rpm
        );
        assert!(!InstallationType::Rpm.can_install());
        assert!(
            InstallationType::Rpm
                .package_manager_instruction()
                .unwrap()
                .contains("dnf")
        );

        assert_eq!(
            detect_installation_type_from(None, "linux", false, false, false, false),
            InstallationType::OtherPackage
        );
        assert!(!InstallationType::OtherPackage.can_install());

        assert_eq!(
            detect_installation_type_from(None, "windows", false, false, false, false),
            InstallationType::Windows
        );
        assert!(InstallationType::Windows.can_install());
    }

    #[test]
    fn honors_environment_overrides() {
        assert_eq!(
            detect_installation_type_from(Some("deb"), "windows", false, false, false, false),
            InstallationType::Deb
        );
        assert_eq!(
            detect_installation_type_from(Some("homebrew"), "linux", true, false, false, false),
            InstallationType::Homebrew
        );
        assert_eq!(
            detect_installation_type_from(Some("appimage"), "macos", false, true, false, false),
            InstallationType::AppImage
        );
        assert_eq!(
            detect_installation_type_from(Some("android"), "linux", true, false, false, false),
            InstallationType::Android
        );
    }

    #[test]
    fn parses_and_validates_configured_pubkey_from_tauri_conf() {
        use minisign_verify::PublicKey;

        let conf_str = include_str!("../tauri.conf.json");
        let conf: serde_json::Value =
            serde_json::from_str(conf_str).expect("tauri.conf.json must be valid JSON");
        let plugins: HashMap<String, serde_json::Value> =
            serde_json::from_value(conf.get("plugins").cloned().expect("plugins must exist"))
                .expect("plugins must be a map");

        let pubkey_b64 = extract_updater_pubkey(&plugins)
            .expect("plugins.updater.pubkey must be present in tauri.conf.json");
        let endpoint = extract_updater_endpoint(&plugins);
        assert_eq!(endpoint, DEFAULT_UPDATE_ENDPOINT);

        let pubkey_raw = decode_base64_or_plain(pubkey_b64)
            .expect("plugins.updater.pubkey must be valid base64");
        let pk = PublicKey::decode(&pubkey_raw)
            .expect("plugins.updater.pubkey must decode as a valid minisign PublicKey");

        assert_eq!(
            pk.untrusted_comment(),
            Some("untrusted comment: minisign public key: A1DB26732734F43B")
        );
    }

    #[test]
    fn verifies_signature_rejection_on_tampered_payload_and_wrong_key() {
        use base64::Engine as _;
        use minisign_verify::{PublicKey, Signature};

        let pk = PublicKey::from_base64(VALID_PUBKEY).expect("VALID_PUBKEY must decode");
        let sig = Signature::decode(VALID_SIG)
            .expect("VALID_SIG must decode as valid minisign signature");
        let valid_sig_b64 = base64::engine::general_purpose::STANDARD.encode(VALID_SIG);

        // 1. Untampered payload verifies successfully (slice and streaming, plain and base64 sig)
        let valid_payload = b"test";
        assert!(pk.verify(valid_payload, &sig, false).is_ok());
        assert!(verify_minisign_signature(valid_payload, VALID_SIG, VALID_PUBKEY).is_ok());
        assert!(verify_minisign_signature(valid_payload, &valid_sig_b64, VALID_PUBKEY).is_ok());
        assert!(verify_minisign_reader(&valid_payload[..], VALID_SIG, VALID_PUBKEY).is_ok());
        assert!(verify_minisign_reader(&valid_payload[..], &valid_sig_b64, VALID_PUBKEY).is_ok());

        // 2. Single tampered byte in APK payload is rejected (both slice and streaming file verify)
        let mut tampered_byte = valid_payload.to_vec();
        tampered_byte[0] ^= 0x01;
        let err = verify_minisign_signature(&tampered_byte, VALID_SIG, VALID_PUBKEY)
            .expect_err("tampered byte must be rejected");
        assert!(err.contains("signature check failed"), "got: {err}");
        let stream_err = verify_minisign_reader(&tampered_byte[..], &valid_sig_b64, VALID_PUBKEY)
            .expect_err("stream verifier must reject tampered byte");
        assert!(
            stream_err.contains("signature check failed"),
            "got: {stream_err}"
        );

        // 3. Tampered file on disk is rejected by verify_minisign_file
        let tmp_dir = std::env::temp_dir().join(format!("fg-updater-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let apk_path = tmp_dir.join("test.apk");
        std::fs::write(&apk_path, valid_payload).unwrap();
        assert!(verify_minisign_file(&apk_path, &valid_sig_b64, VALID_PUBKEY).is_ok());

        std::fs::write(&apk_path, &tampered_byte).unwrap();
        assert!(verify_minisign_file(&apk_path, &valid_sig_b64, VALID_PUBKEY).is_err());

        // 4. Configured pubkey from tauri.conf.json rejects this signature (wrong key)
        let conf_str = include_str!("../tauri.conf.json");
        let conf: serde_json::Value = serde_json::from_str(conf_str).unwrap();
        let plugins: HashMap<String, serde_json::Value> =
            serde_json::from_value(conf.get("plugins").cloned().unwrap()).unwrap();
        let configured_pubkey_b64 = extract_updater_pubkey(&plugins).unwrap();
        assert!(
            verify_minisign_signature(valid_payload, VALID_SIG, configured_pubkey_b64).is_err()
        );
        assert!(
            verify_minisign_reader(&valid_payload[..], &valid_sig_b64, configured_pubkey_b64)
                .is_err()
        );

        // 5. Malformed or wrong signature is rejected
        let malformed_sig =
            "untrusted comment: broken\nnot_valid\ntrusted comment: broken\nnot_valid";
        assert!(verify_minisign_signature(valid_payload, malformed_sig, VALID_PUBKEY).is_err());
        assert!(verify_minisign_reader(&valid_payload[..], malformed_sig, VALID_PUBKEY).is_err());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }

    #[test]
    fn parses_manifest_picks_android_platform_and_compares_semver() {
        let json = r#"{
            "version": "0.6.0",
            "notes": "Android updater release",
            "pub_date": "2026-12-01T12:00:00Z",
            "platforms": {
                "linux-x86_64": {
                    "url": "https://github.com/TuxoJlumoH/fleetglass/releases/download/v0.6.0/fleetglass.AppImage",
                    "signature": "LINUX_SIG"
                },
                "android-aarch64": {
                    "url": "https://github.com/TuxoJlumoH/fleetglass/releases/download/v0.6.0/fleetglass-android-arm64-v8a.apk",
                    "signature": "ANDROID_ARM64_SIG"
                },
                "android-x86_64": {
                    "url": "https://github.com/TuxoJlumoH/fleetglass/releases/download/v0.6.0/fleetglass-android-x86_64.apk",
                    "signature": "ANDROID_X64_SIG"
                }
            }
        }"#;
        let manifest = parse_release_manifest(json).unwrap();

        // Newer version selects the matching Android architecture
        let arm = select_android_update(&manifest, "0.5.0", "aarch64")
            .unwrap()
            .expect("expected update for aarch64");
        assert_eq!(arm.info.current_version, "0.5.0");
        assert_eq!(arm.info.version, "0.6.0");
        assert_eq!(arm.info.notes.as_deref(), Some("Android updater release"));
        assert_eq!(arm.info.pub_date.as_deref(), Some("2026-12-01T12:00:00Z"));
        assert!(arm.info.can_install);
        assert_eq!(arm.info.package_manager_instruction, None);
        assert!(arm.url.ends_with("/fleetglass-android-arm64-v8a.apk"));
        assert_eq!(arm.signature, "ANDROID_ARM64_SIG");

        let x64 = select_android_update(&manifest, "0.5.0", "x86_64")
            .unwrap()
            .expect("expected update for x86_64");
        assert!(x64.url.ends_with("/fleetglass-android-x86_64.apk"));
        assert_eq!(x64.signature, "ANDROID_X64_SIG");

        // Same or newer running version returns None
        assert_eq!(
            select_android_update(&manifest, "0.6.0", "aarch64").unwrap(),
            None
        );
        assert_eq!(
            select_android_update(&manifest, "0.7.0", "aarch64").unwrap(),
            None
        );

        // Unsupported architecture errors
        assert!(select_android_update(&manifest, "0.5.0", "arm").is_err());

        // Leading 'v' is accepted by semver comparison
        assert!(is_newer_version("v0.5.0", "v0.5.1").unwrap());
        assert!(!is_newer_version("0.5.1", "0.5.0").unwrap());
        assert!(is_newer_version("0.5.0", "invalid").is_err());
    }

    #[test]
    fn rejects_non_https_url_and_missing_signature() {
        let http_manifest = parse_release_manifest(
            r#"{
                "version": "0.6.0",
                "platforms": {
                    "android-aarch64": {
                        "url": "http://example.com/app.apk",
                        "signature": "SIG"
                    }
                }
            }"#,
        )
        .unwrap();
        assert!(select_android_update(&http_manifest, "0.5.0", "aarch64").is_err());

        let empty_sig_manifest = parse_release_manifest(
            r#"{
                "version": "0.6.0",
                "platforms": {
                    "android-aarch64": {
                        "url": "https://example.com/app.apk",
                        "signature": "   "
                    }
                }
            }"#,
        )
        .unwrap();
        assert!(select_android_update(&empty_sig_manifest, "0.5.0", "aarch64").is_err());
    }

    #[test]
    fn sanitizes_apk_filename_and_prunes_updates_dir() {
        assert_eq!(
            apk_file_name("v0.5.1", "aarch64"),
            "fleetglass-0.5.1-aarch64.apk"
        );
        assert_eq!(
            apk_file_name("../../evil/0.5.1", "x86_64"),
            "fleetglass-....evil0.5.1-x86_64.apk"
        );
        assert!(!apk_file_name("../a/b", "x/y").contains('/'));

        let tmp_dir = std::env::temp_dir().join(format!("fg-updater-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp_dir);
        std::fs::create_dir_all(&tmp_dir).unwrap();
        let old_apk = tmp_dir.join("fleetglass-0.5.0-aarch64.apk");
        let keep_apk = tmp_dir.join("fleetglass-0.5.1-aarch64.apk");
        std::fs::write(&old_apk, b"old").unwrap();
        std::fs::write(&keep_apk, b"new").unwrap();

        prune_updates_dir(&tmp_dir, Some(&keep_apk)).unwrap();
        assert!(!old_apk.exists());
        assert!(keep_apk.exists());

        prune_updates_dir(&tmp_dir, None).unwrap();
        assert!(!keep_apk.exists());

        let _ = std::fs::remove_dir_all(&tmp_dir);
    }
}
