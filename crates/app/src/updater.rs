//! Installation method detection and update helpers (task 05-06).

use std::path::Path;

/// Configured public key for in-app updater (minisign keypair).
#[allow(dead_code)]
pub const UPDATER_PUBKEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEExREIyNjczMjczNEY0M0IKUldRNzlEUW5jeWJib2RleWJHZitUVEY0cEZSc1ZrcHYwSXplV1I1UVNDb2RKSEkwNFAzTjU0K1EK";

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
    /// Android APK: managed by Google Play or manual APK update.
    Android,
    /// Windows standalone / NSIS installer: updater can replace.
    Windows,
    /// macOS standalone application / DMG bundle: updater can replace.
    MacApp,
    /// Other Linux or package manager install (Flatpak, AUR, etc.).
    OtherPackage,
}

impl InstallationType {
    /// Returns true if the in-app auto-updater can replace this installation.
    pub fn can_install(&self) -> bool {
        matches!(self, Self::AppImage | Self::Windows | Self::MacApp)
    }

    /// User-facing instructions when an update must be applied through a package manager.
    pub fn package_manager_instruction(&self) -> Option<String> {
        match self {
            Self::AppImage | Self::Windows | Self::MacApp => None,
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
            Self::Android => Some(
                "Update through your package manager (Google Play or download APK)".to_string(),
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

/// Helper for verifying a minisign signature against a public key.
#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[allow(dead_code)]
pub fn verify_minisign_signature(
    payload: &[u8],
    signature_base64: &str,
    pubkey_base64: &str,
) -> Result<(), String> {
    use minisign_verify::{PublicKey, Signature};

    let pubkey_raw = decode_base64_or_plain(pubkey_base64)?;
    let pk = PublicKey::decode(&pubkey_raw).map_err(|e| format!("Invalid public key: {e}"))?;

    let sig_raw = decode_base64_or_plain(signature_base64)?;
    let sig = Signature::decode(&sig_raw).map_err(|e| format!("Invalid signature format: {e}"))?;

    pk.verify(payload, &sig, false)
        .map_err(|e| format!("Signature verification failed: {e}"))
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
#[allow(dead_code)]
fn decode_base64_or_plain(s: &str) -> Result<String, String> {
    use base64::Engine as _;
    let trimmed = s.trim();
    if trimmed.starts_with("untrusted comment:") {
        return Ok(trimmed.to_string());
    }
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .map_err(|e| format!("Base64 decode error: {e}"))?;
    String::from_utf8(bytes).map_err(|e| format!("UTF-8 decode error: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_all_installation_types() {
        assert_eq!(
            detect_installation_type_from(None, "android", false, false, false, false),
            InstallationType::Android
        );
        assert!(!InstallationType::Android.can_install());
        assert!(
            InstallationType::Android
                .package_manager_instruction()
                .unwrap()
                .contains("Update through your package manager")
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
    fn verifies_signature_rejection_on_tampered_payload() {
        // A valid minisign signature format for a key
        let pubkey = UPDATER_PUBKEY;
        let payload = b"Fleetglass release artifact test content";

        // Tampered signature string
        let tampered_sig = "untrusted comment: signature from minisign secret key\nRWQ79DQncybbodeybGf+TTF4pFRsVkpv0IzeWR5QSpmOdJHI04P3N54+Q0123456789abcdef\ntrusted comment: timestamp:12345\ntampered";
        let res = verify_minisign_signature(payload, tampered_sig, pubkey);
        assert!(
            res.is_err(),
            "Expected tampered signature to be rejected, but got {:?}",
            res
        );

        // Random garbage signature
        let garbage_sig = "not a valid signature";
        let res2 = verify_minisign_signature(payload, garbage_sig, pubkey);
        assert!(res2.is_err());
    }
}
