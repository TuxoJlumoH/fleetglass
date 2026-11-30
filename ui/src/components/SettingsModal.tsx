import { X } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useBackLayer } from "../lib/backLayers";
import { UpdateSettingsSection } from "./UpdateSettingsSection";
import { useAppInfoStore } from "../stores/appInfo";
import { useLayoutStore } from "../stores/layout";
import { useSettingsStore, type ThemePreference } from "../stores/settings";
import { useContextsStore } from "../stores/contexts";
import { useUpdaterStore } from "../stores/updater";

const THEMES: readonly { id: ThemePreference; label: string }[] = [
  { id: "dark", label: "Dark" },
  { id: "light", label: "Light" },
  { id: "system", label: "System" },
];

export function SettingsModal() {
  const open = useUpdaterStore((s) => s.settingsModalOpen);
  const close = useUpdaterStore((s) => s.closeSettingsModal);
  const releaseNotesModalOpen = useUpdaterStore((s) => s.releaseNotesModalOpen);
  const installConfirmModalOpen = useUpdaterStore((s) => s.installConfirmModalOpen);
  const version = useAppInfoStore((s) => s.version);
  const theme = useSettingsStore((s) => s.theme);
  const setTheme = useSettingsStore((s) => s.setTheme);
  const density = useSettingsStore((s) => s.density);
  const setDensity = useSettingsStore((s) => s.setDensity);
  const reloadTeamSettings = useContextsStore((s) => s.reloadTeamSettings);
  const openTab = useLayoutStore((s) => s.openTab);

  const [activeTab, setActiveTab] = useState<"updates" | "appearance" | "about">("updates");
  const dialogRef = useRef<HTMLDivElement>(null);

  useBackLayer(open, close);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        if (e.defaultPrevented || releaseNotesModalOpen || installConfirmModalOpen) {
          return;
        }
        e.preventDefault();
        close();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
    };
  }, [open, close, releaseNotesModalOpen, installConfirmModalOpen]);

  if (!open) return null;

  return (
    <div className="modal-backdrop" onClick={close} role="presentation">
      <div
        ref={dialogRef}
        className="action-confirm-dialog settings-modal"
        role="dialog"
        aria-modal="true"
        aria-labelledby="settings-dialog-title"
        data-testid="settings-modal"
        onClick={(e) => {
          e.stopPropagation();
        }}
        style={{ maxWidth: 560, width: "100%" }}
      >
        <header className="action-confirm-dialog__header">
          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <h3 id="settings-dialog-title" className="action-confirm-dialog__title">
              Settings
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
          <div className="tabs-nav" style={{ display: "flex", gap: 12, marginTop: 12, borderBottom: "1px solid var(--border)" }}>
            <button
              type="button"
              className="tab-btn"
              data-active={activeTab === "updates"}
              onClick={() => {
                setActiveTab("updates");
              }}
              style={{
                background: "transparent",
                border: 0,
                borderBottom: activeTab === "updates" ? "2px solid var(--accent)" : "2px solid transparent",
                padding: "6px 8px",
                color: activeTab === "updates" ? "var(--fg)" : "var(--fg-subtle)",
                fontWeight: activeTab === "updates" ? 600 : 400,
                cursor: "pointer",
              }}
            >
              Updates
            </button>
            <button
              type="button"
              className="tab-btn"
              data-active={activeTab === "appearance"}
              onClick={() => {
                setActiveTab("appearance");
              }}
              style={{
                background: "transparent",
                border: 0,
                borderBottom: activeTab === "appearance" ? "2px solid var(--accent)" : "2px solid transparent",
                padding: "6px 8px",
                color: activeTab === "appearance" ? "var(--fg)" : "var(--fg-subtle)",
                fontWeight: activeTab === "appearance" ? 600 : 400,
                cursor: "pointer",
              }}
            >
              Appearance
            </button>
            <button
              type="button"
              className="tab-btn"
              data-active={activeTab === "about"}
              onClick={() => {
                setActiveTab("about");
              }}
              style={{
                background: "transparent",
                border: 0,
                borderBottom: activeTab === "about" ? "2px solid var(--accent)" : "2px solid transparent",
                padding: "6px 8px",
                color: activeTab === "about" ? "var(--fg)" : "var(--fg-subtle)",
                fontWeight: activeTab === "about" ? 600 : 400,
                cursor: "pointer",
              }}
            >
              About
            </button>
          </div>
        </header>

        <div className="action-confirm-dialog__body" style={{ minHeight: 220 }}>
          {activeTab === "updates" && <UpdateSettingsSection />}

          {activeTab === "appearance" && (
            <div>
              <div style={{ marginBottom: 16 }}>
                <h4 style={{ margin: "0 0 8px 0", fontSize: "13px" }}>Theme</h4>
                <div style={{ display: "flex", gap: 8 }}>
                  {THEMES.map((t) => (
                    <button
                      key={t.id}
                      type="button"
                      className="btn"
                      aria-pressed={theme === t.id}
                      data-selected={theme === t.id ? "true" : undefined}
                      onClick={() => {
                        setTheme(t.id);
                      }}
                      style={{
                        flex: 1,
                        background: theme === t.id ? "var(--bg-sel, rgba(255,255,255,0.1))" : undefined,
                        borderColor: theme === t.id ? "var(--accent)" : undefined,
                      }}
                    >
                      {t.label}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <h4 style={{ margin: "0 0 8px 0", fontSize: "13px" }}>Row Density</h4>
                <div style={{ display: "flex", gap: 8 }}>
                  <button
                    type="button"
                    className="btn"
                    aria-pressed={density === "comfortable"}
                    onClick={() => {
                      setDensity("comfortable");
                    }}
                    style={{
                      flex: 1,
                      background: density === "comfortable" ? "var(--bg-sel, rgba(255,255,255,0.1))" : undefined,
                      borderColor: density === "comfortable" ? "var(--accent)" : undefined,
                    }}
                  >
                    Comfortable
                  </button>
                  <button
                    type="button"
                    className="btn"
                    aria-pressed={density === "compact"}
                    onClick={() => {
                      setDensity("compact");
                    }}
                    style={{
                      flex: 1,
                      background: density === "compact" ? "var(--bg-sel, rgba(255,255,255,0.1))" : undefined,
                      borderColor: density === "compact" ? "var(--accent)" : undefined,
                    }}
                  >
                    Compact
                  </button>
                </div>
              </div>
            </div>
          )}

          {activeTab === "about" && (
            <div>
              <dl className="kv" style={{ display: "grid", gridTemplateColumns: "100px 1fr", gap: "8px 12px" }}>
                <dt style={{ color: "var(--fg-subtle)" }}>Version</dt>
                <dd style={{ margin: 0, fontFamily: "var(--font-mono)" }}>{version ? `v${version}` : "—"}</dd>
                <dt style={{ color: "var(--fg-subtle)" }}>License</dt>
                <dd style={{ margin: 0 }}>Apache-2.0</dd>
                <dt style={{ color: "var(--fg-subtle)" }}>Source</dt>
                <dd style={{ margin: 0 }}>
                  <a
                    href="https://github.com/TuxoJlumoH/fleetglass"
                    target="_blank"
                    rel="noreferrer"
                    style={{ color: "var(--accent)" }}
                  >
                    github.com/TuxoJlumoH/fleetglass
                  </a>
                </dd>
              </dl>
              <div style={{ marginTop: 16 }}>
                <button
                  type="button"
                  className="btn"
                  onClick={() => {
                    close();
                    void reloadTeamSettings("team-settings.yaml");
                  }}
                  style={{ marginRight: 8 }}
                >
                  Reload team settings
                </button>
                <button
                  type="button"
                  className="btn"
                  onClick={() => {
                    close();
                    openTab({ id: "view-plugins", title: "Plugins", view: "plugins" });
                  }}
                >
                  Plugins
                </button>
              </div>
            </div>
          )}
        </div>

        <footer className="action-confirm-dialog__footer">
          <button
            type="button"
            className="action-confirm-dialog__cancel-btn"
            onClick={close}
          >
            Close
          </button>
        </footer>
      </div>
    </div>
  );
}
