import { ArrowUpCircle, Check, RefreshCw, Sparkles } from "lucide-react";
import { useEffect } from "react";
import { useAppInfoStore, useIsAndroid } from "../stores/appInfo";
import { useUpdaterStore } from "../stores/updater";

export function UpdateSettingsSection({ mobile = false }: { mobile?: boolean } = {}) {
  const version = useAppInfoStore((s) => s.version);
  const isAndroid = useIsAndroid();
  const updateCheckEnabled = useUpdaterStore((s) => s.updateCheckEnabled);
  const setUpdateCheckEnabled = useUpdaterStore((s) => s.setUpdateCheckEnabled);
  const checkForUpdates = useUpdaterStore((s) => s.checkForUpdates);
  const checking = useUpdaterStore((s) => s.checking);
  const installing = useUpdaterStore((s) => s.installing);
  const installMessage = useUpdaterStore((s) => s.installMessage);
  const installStatus = useUpdaterStore((s) => s.installStatus);
  const availableUpdate = useUpdaterStore((s) => s.availableUpdate);
  const error = useUpdaterStore((s) => s.error);
  const lastCheckTime = useUpdaterStore((s) => s.lastCheckTime);
  const openReleaseNotes = useUpdaterStore((s) => s.openReleaseNotesModal);
  const openInstallConfirm = useUpdaterStore((s) => s.openInstallConfirmModal);

  useEffect(() => {
    void useUpdaterStore.getState().loadSettings();
  }, []);

  const buttonHeight = mobile ? 40 : 30;
  const checkButtonHeight = mobile ? 40 : 32;
  const androidNotice =
    installStatus === "needsPermission"
      ? (installMessage ??
        "Allow Fleetglass to install apps in the screen that just opened, then tap Install again.")
      : installStatus === "installerStarted"
        ? (installMessage ?? "Android will ask you to confirm the install.")
        : null;

  return (
    <div
      className={`update-settings-section${mobile ? " update-settings-section--mobile" : ""}`}
      data-testid="update-settings-section"
    >
      <div
        className="update-settings__row"
        style={{
          display: "flex",
          justifyContent: "space-between",
          alignItems: "flex-start",
          gap: 12,
          marginBottom: 14,
        }}
      >
        <div style={{ flex: 1 }}>
          <label
            style={{
              display: "flex",
              alignItems: "center",
              gap: 8,
              cursor: "pointer",
              fontWeight: 500,
            }}
          >
            <input
              type="checkbox"
              data-testid="update-toggle-checkbox"
              checked={updateCheckEnabled}
              onChange={(e) => {
                void setUpdateCheckEnabled(e.target.checked);
              }}
              style={{ width: 16, height: 16 }}
            />
            <span>Check for updates automatically at start-up</span>
          </label>
          <p
            style={{
              margin: "4px 0 0 24px",
              fontSize: "12px",
              color: "var(--fg-subtle)",
            }}
          >
            Checks at most once per 24 hours. No telemetry is collected; only the release manifest is fetched.
          </p>
        </div>
      </div>

      <div
        style={{
          display: "flex",
          alignItems: "center",
          justifyContent: "space-between",
          gap: 10,
          padding: "10px 12px",
          background: "var(--bg-card, rgba(255,255,255,0.03))",
          borderRadius: 6,
          marginBottom: 12,
        }}
      >
        <div>
          <div style={{ fontSize: "13px", fontWeight: 500 }}>
            Current version:{" "}
            <span data-testid="current-version-label" style={{ fontFamily: "var(--font-mono)" }}>
              {version ? `v${version}` : "—"}
            </span>
          </div>
          {lastCheckTime && (
            <div style={{ fontSize: "11px", color: "var(--fg-subtle)", marginTop: 2 }}>
              Last checked: {new Date(lastCheckTime).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}
            </div>
          )}
        </div>
        <button
          type="button"
          className="btn"
          data-testid="check-for-updates-btn"
          disabled={checking}
          onClick={() => {
            void checkForUpdates(true);
          }}
          style={{ height: checkButtonHeight, padding: "0 12px", display: "inline-flex", alignItems: "center", gap: 6 }}
        >
          {checking ? (
            <>
              <RefreshCw size={13} className="spin" aria-hidden="true" />
              Checking...
            </>
          ) : (
            <>
              <RefreshCw size={13} aria-hidden="true" />
              Check now
            </>
          )}
        </button>
      </div>

      {error && (
        <div className="action-confirm-dialog__alert" data-testid="update-error-alert" style={{ marginBottom: 12 }}>
          {error}
        </div>
      )}

      {availableUpdate ? (
        <div
          className="update-available-card"
          data-testid="update-available-card"
          style={{
            padding: 12,
            border: "1px solid var(--accent, #6366f1)",
            borderRadius: 6,
            background: "rgba(99, 102, 241, 0.08)",
          }}
        >
          <div style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 600, color: "var(--accent)" }}>
            <Sparkles size={16} aria-hidden="true" />
            <span>Update available: v{availableUpdate.version}</span>
          </div>

          <p style={{ margin: "6px 0 10px 0", fontSize: "12px", color: "var(--fg-muted)" }}>
            A newer release of Fleetglass is ready.
          </p>

          <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
            <button
              type="button"
              className="btn"
              data-testid="view-release-notes-btn"
              onClick={openReleaseNotes}
              style={{ height: buttonHeight, padding: "0 12px", fontSize: "12px" }}
            >
              Release notes
            </button>

            {availableUpdate.canInstall ? (
              <button
                type="button"
                className="btn btn--primary"
                data-testid="install-update-btn"
                disabled={installing}
                onClick={openInstallConfirm}
                style={{
                  height: buttonHeight,
                  padding: "0 12px",
                  fontSize: "12px",
                  display: "inline-flex",
                  alignItems: "center",
                  gap: 5,
                }}
              >
                {isAndroid ? (
                  installing ? (
                    <>
                      <RefreshCw size={13} className="spin" aria-hidden="true" />
                      Downloading…
                    </>
                  ) : (
                    <>
                      <ArrowUpCircle size={13} aria-hidden="true" />
                      {installStatus === "needsPermission" ? "Install" : "Download & install"}
                    </>
                  )
                ) : (
                  <>
                    <ArrowUpCircle size={13} aria-hidden="true" />
                    Install &amp; restart
                  </>
                )}
              </button>
            ) : (
              <span
                className="package-manager-notice"
                data-testid="package-manager-notice"
                style={{ fontSize: "12px", color: "var(--fg-muted)" }}
              >
                {availableUpdate.packageManagerInstruction ?? "Update through your package manager"}
              </span>
            )}
          </div>

          {isAndroid && androidNotice && (
            <p
              className="action-confirm-dialog__note"
              data-testid="update-install-notice"
              role="status"
              style={{ margin: "10px 0 0 0", fontSize: "12px", color: "var(--fg-muted)" }}
            >
              {androidNotice}
            </p>
          )}
        </div>
      ) : (
        !checking &&
        !error &&
        lastCheckTime && (
          <div
            style={{
              display: "flex",
              alignItems: "center",
              gap: 6,
              fontSize: "12px",
              color: "var(--ok, #10b981)",
              padding: "4px 0",
            }}
          >
            <Check size={14} aria-hidden="true" />
            <span>You have the latest version.</span>
          </div>
        )
      )}
    </div>
  );
}
