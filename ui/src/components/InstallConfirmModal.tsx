import { ArrowUpCircle, RefreshCw, X } from "lucide-react";
import { useEffect, useRef } from "react";
import { useBackLayer } from "../lib/backLayers";
import { useIsAndroid } from "../stores/appInfo";
import { useUpdaterStore } from "../stores/updater";

export function InstallConfirmModal() {
  const isAndroid = useIsAndroid();
  const open = useUpdaterStore((s) => s.installConfirmModalOpen);
  const close = useUpdaterStore((s) => s.closeInstallConfirmModal);
  const installUpdate = useUpdaterStore((s) => s.installUpdate);
  const installing = useUpdaterStore((s) => s.installing);
  const installMessage = useUpdaterStore((s) => s.installMessage);
  const installStatus = useUpdaterStore((s) => s.installStatus);
  const error = useUpdaterStore((s) => s.error);
  const availableUpdate = useUpdaterStore((s) => s.availableUpdate);
  const dialogRef = useRef<HTMLDivElement>(null);

  useBackLayer(open, () => {
    if (installing) return false;
    close();
    return true;
  });

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !installing) {
        e.preventDefault();
        e.stopImmediatePropagation();
        close();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [open, close, installing]);

  if (!open || !availableUpdate) return null;

  return (
    <div className="modal-backdrop" onClick={installing ? undefined : close} role="presentation">
      <div
        ref={dialogRef}
        className="action-confirm-dialog"
        role="dialog"
        aria-modal="true"
        aria-labelledby="install-confirm-title"
        data-testid="install-confirm-modal"
        onClick={(e) => {
          e.stopPropagation();
        }}
      >
        <header className="action-confirm-dialog__header">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <h3 id="install-confirm-title" className="action-confirm-dialog__title">
              Install Fleetglass v{availableUpdate.version}
            </h3>
            {!installing && (
              <button
                type="button"
                className="diagnostics-modal__close"
                aria-label="Close"
                onClick={close}
              >
                <X size={16} aria-hidden="true" />
              </button>
            )}
          </div>
        </header>

        <div className="action-confirm-dialog__body">
          <p className="action-confirm-dialog__prompt">
            Are you sure you want to download and install <strong>Fleetglass v{availableUpdate.version}</strong>?
          </p>
          <p className="action-confirm-dialog__note" data-testid="install-confirm-note" style={{ marginTop: 8 }}>
            {isAndroid
              ? "Android will ask you to confirm the install."
              : "The application will restart once the update is installed. Any active port-forwards, exec sessions, and log streams will be closed."}
          </p>

          {error && (
            <div className="action-confirm-dialog__alert" data-testid="install-error-alert" role="alert" style={{ marginTop: 12 }}>
              {error}
            </div>
          )}

          {installMessage && (
            <div
              className="action-confirm-dialog__note"
              data-testid="install-status-message"
              role="status"
              style={{ marginTop: 12, color: "var(--accent)" }}
            >
              {installMessage}
            </div>
          )}
        </div>

        <footer className="action-confirm-dialog__footer">
          <button
            type="button"
            className="action-confirm-dialog__cancel-btn"
            disabled={installing}
            onClick={close}
          >
            Cancel
          </button>
          <button
            type="button"
            className="action-confirm-dialog__execute-btn"
            data-testid="confirm-install-btn"
            disabled={installing}
            onClick={() => {
              void installUpdate();
            }}
          >
            {installing ? (
              <>
                <RefreshCw size={14} className="spin" style={{ marginRight: 6 }} aria-hidden="true" />
                {isAndroid ? "Downloading…" : "Installing..."}
              </>
            ) : (
              <>
                <ArrowUpCircle size={14} style={{ marginRight: 6 }} aria-hidden="true" />
                {isAndroid ? (installStatus === "needsPermission" ? "Install" : "Download & install") : "Install & restart"}
              </>
            )}
          </button>
        </footer>
      </div>
    </div>
  );
}
