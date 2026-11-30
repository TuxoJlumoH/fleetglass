//! Opt-in update check types (`P2-10`, `05-06`).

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
    /// False for deb, rpm, Homebrew, Android, etc.
    pub can_install: bool,
    /// If not directly installable, instruction on how to update (e.g. "Update through your package manager").
    pub package_manager_instruction: Option<String>,
}

/// Result of an `install_update` command.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
#[serde(rename_all = "camelCase")]
pub struct InstallUpdateResult {
    /// Whether the installation succeeded and a restart is ready.
    pub success: bool,
    /// Informational message or package manager instruction.
    pub message: String,
}
