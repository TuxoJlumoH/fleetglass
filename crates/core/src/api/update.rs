//! Opt-in update check types (`P2-10`, `05-06`, `F-04`).

use serde::{Deserialize, Serialize};

/// A newer signed release announced by the configured update endpoint.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    /// Running version of the application, e.g. `0.5.0`.
    pub current_version: String,
    /// Announced version, e.g. `0.5.1`.
    pub version: String,
    /// Release notes from the update manifest, if any.
    pub notes: Option<String>,
    /// Publication date of the release, if any.
    pub pub_date: Option<String>,
    /// Whether the in-app updater can install this update directly.
    /// False for deb, rpm, Homebrew, etc.; true for AppImage, Windows, macOS DMG, and Android APK.
    pub can_install: bool,
    /// If not directly installable, instruction on how to update (e.g. "Update through your package manager").
    pub package_manager_instruction: Option<String>,
}

/// Structured outcome of an `install_update` command (`F-04`), so the UI does not parse messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub enum InstallUpdateStatus {
    /// Desktop update installed and the app is restarting.
    Restarting,
    /// Android APK verified and handed to the system package installer.
    InstallerStarted,
    /// Android requires enabling "Install unknown apps" for Fleetglass first.
    NeedsPermission,
    /// Installation is managed by an external package manager (deb, rpm, Homebrew, etc.).
    PackageManager,
    /// No newer update was available when attempting to install.
    UpToDate,
}

/// Result of an `install_update` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct InstallUpdateResult {
    /// Whether the installation (or Android installer hand-off) succeeded.
    pub success: bool,
    /// Structured install outcome for platform-aware UI feedback.
    pub status: InstallUpdateStatus,
    /// Informational message or package manager instruction.
    pub message: String,
}
