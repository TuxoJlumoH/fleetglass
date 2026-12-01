import { ArrowUpCircle, X } from "lucide-react";
import { useEffect, useRef } from "react";
import { useBackLayer } from "../lib/backLayers";
import { useIsAndroid } from "../stores/appInfo";
import { useUpdaterStore } from "../stores/updater";

export function ReleaseNotesModal() {
  const isAndroid = useIsAndroid();
  const open = useUpdaterStore((s) => s.releaseNotesModalOpen);
  const close = useUpdaterStore((s) => s.closeReleaseNotesModal);
  const openConfirm = useUpdaterStore((s) => s.openInstallConfirmModal);
  const availableUpdate = useUpdaterStore((s) => s.availableUpdate);
  const dialogRef = useRef<HTMLDivElement>(null);

  useBackLayer(open, close);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopImmediatePropagation();
        close();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [open, close]);

  if (!open || !availableUpdate) return null;

  return (
    <div className="modal-backdrop" onClick={close} role="presentation">
      <div
        ref={dialogRef}
        className="action-confirm-dialog release-notes-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="release-notes-title"
        data-testid="release-notes-modal"
        onClick={(e) => {
          e.stopPropagation();
        }}
      >
        <header className="action-confirm-dialog__header">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <h3 id="release-notes-title" className="action-confirm-dialog__title">
              Fleetglass v{availableUpdate.version} Release Notes
            </h3>
            <button
              type="button"
              className="diagnostics-modal__close"
              aria-label="Close"
              onClick={close}
            >
              <X size={16} aria-hidden="true" />
            </button>
          </div>
          {availableUpdate.pubDate && (() => {
            const date = new Date(availableUpdate.pubDate);
            const dateStr = Number.isNaN(date.getTime())
              ? availableUpdate.pubDate
              : date.toLocaleDateString();
            return (
              <p className="action-confirm-dialog__note">
                Released on {dateStr}
              </p>
            );
          })()}
        </header>

        <div className="action-confirm-dialog__body" style={{ maxHeight: "60vh", overflowY: "auto" }}>
          <pre
            className="release-notes-content"
            data-testid="release-notes-content"
            style={{
              whiteSpace: "pre-wrap",
              wordBreak: "break-word",
              fontFamily: "var(--font-mono)",
              fontSize: "12px",
              lineHeight: "1.5",
              margin: 0,
              padding: "10px",
              background: "var(--bg-subtle, rgba(0,0,0,0.2))",
              borderRadius: "4px",
            }}
          >
            {availableUpdate.notes?.trim() || "No release notes available for this version."}
          </pre>
        </div>

        <footer className="action-confirm-dialog__footer" style={{ justifyContent: "space-between" }}>
          {availableUpdate.canInstall ? (
            <>
              <button
                type="button"
                className="action-confirm-dialog__cancel-btn"
                onClick={close}
              >
                Close
              </button>
              <button
                type="button"
                className="action-confirm-dialog__execute-btn"
                data-testid="notes-install-btn"
                onClick={() => {
                  close();
                  openConfirm();
                }}
              >
                <ArrowUpCircle size={14} style={{ marginRight: 6 }} aria-hidden="true" />
                {isAndroid ? "Download & install" : "Install & restart..."}
              </button>
            </>
          ) : (
            <>
              <span className="release-notes-pm-instruction" style={{ fontSize: "12px", color: "var(--fg-muted)" }}>
                {availableUpdate.packageManagerInstruction ?? "Update through your package manager"}
              </span>
              <button
                type="button"
                className="action-confirm-dialog__cancel-btn"
                onClick={close}
              >
                Close
              </button>
            </>
          )}
        </footer>
      </div>
    </div>
  );
}
