import { fireEvent, render, screen } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { closeTopBackLayer, hasBackLayer, resetBackLayers } from "../lib/backLayers";
import { InstallConfirmModal } from "./InstallConfirmModal";
import { ReleaseNotesModal } from "./ReleaseNotesModal";
import { SettingsModal } from "./SettingsModal";
import { UpdateSettingsSection } from "./UpdateSettingsSection";
import { useUpdaterStore } from "../stores/updater";
import { useAppInfoStore } from "../stores/appInfo";

describe("Update UI Components", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    resetBackLayers();
    useAppInfoStore.setState({ version: "0.5.0", platform: "linux" });
    useUpdaterStore.setState({
      updateCheckEnabled: false,
      checking: false,
      installing: false,
      error: null,
      installMessage: null,
      installStatus: null,
      availableUpdate: null,
      lastCheckTime: null,
      settingsModalOpen: false,
      releaseNotesModalOpen: false,
      installConfirmModalOpen: false,
    });
  });

  describe("UpdateSettingsSection", () => {
    it("renders toggle, version, and Check now button", () => {
      render(<UpdateSettingsSection />);
      expect(screen.getByTestId("update-toggle-checkbox")).toBeInTheDocument();
      expect(screen.getByTestId("current-version-label")).toHaveTextContent("v0.5.0");
      expect(screen.getByTestId("check-for-updates-btn")).toHaveTextContent("Check now");
    });

    it("toggles update check enabled", () => {
      const setEnabledMock = vi.fn();
      useUpdaterStore.setState({ setUpdateCheckEnabled: setEnabledMock });
      render(<UpdateSettingsSection />);

      const checkbox = screen.getByTestId("update-toggle-checkbox");
      fireEvent.click(checkbox);
      expect(setEnabledMock).toHaveBeenCalledWith(true);
    });

    it("calls checkForUpdates on Check now click", () => {
      const checkMock = vi.fn();
      useUpdaterStore.setState({ checkForUpdates: checkMock });
      render(<UpdateSettingsSection />);

      fireEvent.click(screen.getByTestId("check-for-updates-btn"));
      expect(checkMock).toHaveBeenCalledWith(true);
    });

    it("displays available update with install button when canInstall is true", () => {
      useUpdaterStore.setState({
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.5.1",
          notes: "Bug fixes",
          pubDate: "2026-12-01",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      render(<UpdateSettingsSection />);

      expect(screen.getByTestId("update-available-card")).toBeInTheDocument();
      expect(screen.getByText(/Update available: v0.5.1/)).toBeInTheDocument();
      expect(screen.getByTestId("view-release-notes-btn")).toBeInTheDocument();
      expect(screen.getByTestId("install-update-btn")).toBeInTheDocument();
    });

    it("displays package manager instruction when canInstall is false", () => {
      useUpdaterStore.setState({
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.5.1",
          notes: "Bug fixes",
          pubDate: "2026-12-01",
          canInstall: false,
          packageManagerInstruction: "Update through your package manager (brew upgrade --cask fleetglass)",
        },
      });
      render(<UpdateSettingsSection />);

      expect(screen.getByTestId("package-manager-notice")).toHaveTextContent(
        "Update through your package manager (brew upgrade --cask fleetglass)",
      );
      expect(screen.queryByTestId("install-update-btn")).not.toBeInTheDocument();
    });

    it("renders Android Download & install, Downloading, started, permission, and error states", () => {
      useAppInfoStore.setState({ version: "0.5.0", platform: "android" });
      useUpdaterStore.setState({
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.6.0",
          notes: "Android updater",
          pubDate: "2026-12-01T12:00:00Z",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      const { rerender } = render(<UpdateSettingsSection mobile />);
      expect(screen.getByTestId("install-update-btn")).toHaveTextContent("Download & install");

      useUpdaterStore.setState({ installing: true });
      rerender(<UpdateSettingsSection mobile />);
      expect(screen.getByTestId("install-update-btn")).toHaveTextContent("Downloading…");
      expect(screen.getByTestId("install-update-btn")).toBeDisabled();

      useUpdaterStore.setState({
        installing: false,
        installStatus: "installerStarted",
        installMessage: "Android will ask you to confirm the install.",
      });
      rerender(<UpdateSettingsSection mobile />);
      expect(screen.getByTestId("update-install-notice")).toHaveTextContent(
        "Android will ask you to confirm the install.",
      );

      useUpdaterStore.setState({
        installStatus: "needsPermission",
        installMessage:
          "Allow Fleetglass to install apps in the screen that just opened, then tap Install again.",
      });
      rerender(<UpdateSettingsSection mobile />);
      expect(screen.getByTestId("update-install-notice")).toHaveTextContent(
        "Allow Fleetglass to install apps in the screen that just opened, then tap Install again.",
      );
      expect(screen.getByTestId("install-update-btn")).toHaveTextContent("Install");

      useUpdaterStore.setState({ error: "signature check failed: invalid signature" });
      rerender(<UpdateSettingsSection mobile />);
      expect(screen.getByTestId("update-error-alert")).toHaveTextContent(
        "signature check failed: invalid signature",
      );
    });
  });

  describe("ReleaseNotesModal", () => {
    it("renders release notes and actions when open", () => {
      useUpdaterStore.setState({
        releaseNotesModalOpen: true,
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.5.1",
          notes: "## Changes\n- Fixed crash on reconnect\n- Performance improvement",
          pubDate: "2026-12-01",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      render(<ReleaseNotesModal />);

      expect(screen.getByTestId("release-notes-modal")).toBeInTheDocument();
      expect(screen.getByTestId("release-notes-content")).toHaveTextContent("Fixed crash on reconnect");
      expect(screen.getByTestId("notes-install-btn")).toBeInTheDocument();
    });

    it("displays valid formatted date or safely falls back on unparseable date", () => {
      // RFC 3339 date
      useUpdaterStore.setState({
        releaseNotesModalOpen: true,
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.5.1",
          notes: "Some notes",
          pubDate: "2026-12-01T12:00:00Z",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      const { unmount } = render(<ReleaseNotesModal />);
      expect(screen.getByText(/Released on/)).toBeInTheDocument();
      expect(screen.queryByText(/Invalid Date/)).not.toBeInTheDocument();
      unmount();

      // Unparseable string fallback
      useUpdaterStore.setState({
        releaseNotesModalOpen: true,
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.5.1",
          notes: "Some notes",
          pubDate: "Not-A-Date",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      render(<ReleaseNotesModal />);
      expect(screen.getByText("Released on Not-A-Date")).toBeInTheDocument();
      expect(screen.queryByText(/Invalid Date/)).not.toBeInTheDocument();
    });

    it("registers with backLayers when open and closes on back gesture", () => {
      const closeMock = vi.fn();
      useUpdaterStore.setState({
        releaseNotesModalOpen: true,
        closeReleaseNotesModal: closeMock,
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.5.1",
          notes: "Some notes",
          pubDate: "2026-12-01",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      render(<ReleaseNotesModal />);
      expect(hasBackLayer()).toBe(true);

      const closed = closeTopBackLayer();
      expect(closed).toBe(true);
      expect(closeMock).toHaveBeenCalled();
    });

    it("uses Download & install label on Android", () => {
      useAppInfoStore.setState({ version: "0.5.0", platform: "android" });
      useUpdaterStore.setState({
        releaseNotesModalOpen: true,
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.6.0",
          notes: "Android notes",
          pubDate: "2026-12-01",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      render(<ReleaseNotesModal />);
      expect(screen.getByTestId("notes-install-btn")).toHaveTextContent("Download & install");
    });
  });

  describe("InstallConfirmModal", () => {
    it("renders confirmation prompt and calls installUpdate", () => {
      const installMock = vi.fn();
      useUpdaterStore.setState({
        installConfirmModalOpen: true,
        installUpdate: installMock,
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.5.1",
          notes: "Some notes",
          pubDate: "2026-12-01",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      render(<InstallConfirmModal />);

      expect(screen.getByTestId("install-confirm-modal")).toBeInTheDocument();
      expect(screen.getByText(/Are you sure you want to download and install/)).toBeInTheDocument();

      fireEvent.click(screen.getByTestId("confirm-install-btn"));
      expect(installMock).toHaveBeenCalled();
    });

    it("registers with backLayers and refuses close while installing", () => {
      const closeMock = vi.fn();
      useUpdaterStore.setState({
        installConfirmModalOpen: true,
        closeInstallConfirmModal: closeMock,
        installing: true,
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.5.1",
          notes: "Some notes",
          pubDate: "2026-12-01",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      render(<InstallConfirmModal />);
      expect(hasBackLayer()).toBe(true);

      // Back layer should refuse while installing
      const closed = closeTopBackLayer();
      expect(closed).toBe(false);
      expect(closeMock).not.toHaveBeenCalled();
    });

    it("shows Android copy, Downloading state, permission guidance, and inline errors", () => {
      useAppInfoStore.setState({ version: "0.5.0", platform: "android" });
      useUpdaterStore.setState({
        installConfirmModalOpen: true,
        availableUpdate: {
          currentVersion: "0.5.0",
          version: "0.6.0",
          notes: "Android update",
          pubDate: "2026-12-01T12:00:00Z",
          canInstall: true,
          packageManagerInstruction: null,
        },
      });
      const { rerender } = render(<InstallConfirmModal />);
      expect(screen.getByTestId("install-confirm-note")).toHaveTextContent(
        "Android will ask you to confirm the install.",
      );
      expect(screen.getByTestId("confirm-install-btn")).toHaveTextContent("Download & install");

      useUpdaterStore.setState({ installing: true });
      rerender(<InstallConfirmModal />);
      expect(screen.getByTestId("confirm-install-btn")).toHaveTextContent("Downloading…");
      expect(screen.getByTestId("confirm-install-btn")).toBeDisabled();

      useUpdaterStore.setState({
        installing: false,
        installStatus: "needsPermission",
        installMessage:
          "Allow Fleetglass to install apps in the screen that just opened, then tap Install again.",
      });
      rerender(<InstallConfirmModal />);
      expect(screen.getByTestId("install-status-message")).toHaveTextContent(
        "Allow Fleetglass to install apps in the screen that just opened, then tap Install again.",
      );
      expect(screen.getByTestId("confirm-install-btn")).toHaveTextContent("Install");

      useUpdaterStore.setState({
        installStatus: null,
        installMessage: null,
        error: "signature check failed: invalid signature",
      });
      rerender(<InstallConfirmModal />);
      expect(screen.getByTestId("install-error-alert")).toHaveTextContent(
        "signature check failed: invalid signature",
      );
    });
  });

  describe("SettingsModal", () => {
    it("renders SettingsModal with updates section", () => {
      useUpdaterStore.setState({ settingsModalOpen: true });
      render(<SettingsModal />);

      expect(screen.getByTestId("settings-modal")).toBeInTheDocument();
      expect(screen.getByTestId("update-settings-section")).toBeInTheDocument();
    });

    it("registers with backLayers and closes on back gesture", () => {
      const closeMock = vi.fn();
      useUpdaterStore.setState({
        settingsModalOpen: true,
        closeSettingsModal: closeMock,
      });
      render(<SettingsModal />);
      expect(hasBackLayer()).toBe(true);

      const closed = closeTopBackLayer();
      expect(closed).toBe(true);
      expect(closeMock).toHaveBeenCalled();
    });

    it("closes on Escape when no nested modal is open", () => {
      const closeSettings = vi.fn();
      useUpdaterStore.setState({
        settingsModalOpen: true,
        closeSettingsModal: closeSettings,
        releaseNotesModalOpen: false,
        installConfirmModalOpen: false,
      });
      render(<SettingsModal />);

      fireEvent.keyDown(window, { key: "Escape" });
      expect(closeSettings).toHaveBeenCalledTimes(1);
    });

    it("ignores Escape when releaseNotesModalOpen or installConfirmModalOpen is true", () => {
      const closeSettings = vi.fn();
      useUpdaterStore.setState({
        settingsModalOpen: true,
        closeSettingsModal: closeSettings,
        releaseNotesModalOpen: true,
        installConfirmModalOpen: false,
      });
      const { rerender } = render(<SettingsModal />);

      fireEvent.keyDown(window, { key: "Escape" });
      expect(closeSettings).not.toHaveBeenCalled();

      // Also when installConfirmModalOpen is true
      useUpdaterStore.setState({
        settingsModalOpen: true,
        closeSettingsModal: closeSettings,
        releaseNotesModalOpen: false,
        installConfirmModalOpen: true,
      });
      rerender(<SettingsModal />);

      fireEvent.keyDown(window, { key: "Escape" });
      expect(closeSettings).not.toHaveBeenCalled();
    });
  });
});
