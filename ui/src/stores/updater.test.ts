import { beforeEach, describe, expect, it, vi } from "vitest";
import { useUpdaterStore } from "./updater";
import { commands } from "../generated/bindings";

vi.mock("../generated/bindings", () => ({
  commands: {
    getUpdateCheckEnabled: vi.fn(),
    setUpdateCheckEnabled: vi.fn(),
    checkForUpdate: vi.fn(),
    installUpdate: vi.fn(),
  },
}));

describe("useUpdaterStore", () => {
  beforeEach(() => {
    vi.clearAllMocks();
    localStorage.clear();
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

  it("loads settings from backend", async () => {
    vi.mocked(commands.getUpdateCheckEnabled).mockResolvedValue({ status: "ok", data: true });
    await useUpdaterStore.getState().loadSettings();
    expect(useUpdaterStore.getState().updateCheckEnabled).toBe(true);
  });

  it("sets update check enabled via backend", async () => {
    vi.mocked(commands.setUpdateCheckEnabled).mockResolvedValue({ status: "ok", data: null });
    await useUpdaterStore.getState().setUpdateCheckEnabled(true);
    expect(commands.setUpdateCheckEnabled).toHaveBeenCalledWith(true);
    expect(useUpdaterStore.getState().updateCheckEnabled).toBe(true);
  });

  it("does not check automatically if disabled", async () => {
    vi.mocked(commands.getUpdateCheckEnabled).mockResolvedValue({ status: "ok", data: false });
    await useUpdaterStore.getState().init();
    expect(commands.checkForUpdate).not.toHaveBeenCalled();
  });

  it("does not check automatically if checked less than 24 hours ago", async () => {
    vi.mocked(commands.getUpdateCheckEnabled).mockResolvedValue({ status: "ok", data: true });
    const recent = Date.now() - 3600 * 1000;
    useUpdaterStore.setState({ lastCheckTime: recent });
    await useUpdaterStore.getState().init();
    expect(commands.checkForUpdate).not.toHaveBeenCalled();
  });

  it("checks automatically if enabled and > 24 hours have passed", async () => {
    vi.mocked(commands.getUpdateCheckEnabled).mockResolvedValue({ status: "ok", data: true });
    vi.mocked(commands.checkForUpdate).mockResolvedValue({
      status: "ok",
      data: {
        currentVersion: "0.5.0",
        version: "0.5.1",
        notes: "Bug fixes",
        pubDate: "2026-12-01",
        canInstall: true,
        packageManagerInstruction: null,
      },
    });
    const old = Date.now() - 25 * 3600 * 1000;
    useUpdaterStore.setState({ lastCheckTime: old });
    await useUpdaterStore.getState().init();
    expect(commands.checkForUpdate).toHaveBeenCalledWith(false);
    expect(useUpdaterStore.getState().availableUpdate?.version).toBe("0.5.1");
  });

  it("manual check runs even when disabled", async () => {
    useUpdaterStore.setState({ updateCheckEnabled: false });
    vi.mocked(commands.checkForUpdate).mockResolvedValue({
      status: "ok",
      data: {
        currentVersion: "0.5.0",
        version: "0.5.1",
        notes: "New release",
        pubDate: "2026-12-01",
        canInstall: false,
        packageManagerInstruction: "Update through your package manager",
      },
    });
    const update = await useUpdaterStore.getState().checkForUpdates(true);
    expect(commands.checkForUpdate).toHaveBeenCalledWith(true);
    expect(update?.canInstall).toBe(false);
    expect(update?.packageManagerInstruction).toBe("Update through your package manager");
  });

  it("does not update lastCheckTime or localStorage on failed update check", async () => {
    localStorage.clear();
    useUpdaterStore.setState({ lastCheckTime: null, error: null });
    vi.mocked(commands.checkForUpdate).mockResolvedValue({
      status: "error",
      error: { kind: "updateCheckFailed", message: "Network offline" },
    });
    const update = await useUpdaterStore.getState().checkForUpdates(false);
    expect(update).toBeNull();
    expect(useUpdaterStore.getState().lastCheckTime).toBeNull();
    expect(localStorage.getItem("fleetglass:updater:lastCheckTime")).toBeNull();
    expect(useUpdaterStore.getState().error).toBe("Network offline");
  });

  it("handles install update for non-replaceable or replaceable builds", async () => {
    useUpdaterStore.setState({ installConfirmModalOpen: true });
    vi.mocked(commands.installUpdate).mockResolvedValue({
      status: "ok",
      data: {
        success: false,
        status: "packageManager",
        message: "Update through your package manager",
      },
    });
    const res = await useUpdaterStore.getState().installUpdate();
    expect(res?.success).toBe(false);
    expect(res?.status).toBe("packageManager");
    expect(res?.message).toBe("Update through your package manager");
    expect(useUpdaterStore.getState().installMessage).toBe("Update through your package manager");
    expect(useUpdaterStore.getState().installStatus).toBe("packageManager");
    expect(useUpdaterStore.getState().installConfirmModalOpen).toBe(true);

    // On successful install, modal is closed
    vi.mocked(commands.installUpdate).mockResolvedValue({
      status: "ok",
      data: {
        success: true,
        status: "restarting",
        message: "Restarting...",
      },
    });
    await useUpdaterStore.getState().installUpdate();
    expect(useUpdaterStore.getState().installStatus).toBe("restarting");
    expect(useUpdaterStore.getState().installConfirmModalOpen).toBe(false);
  });

  it("handles Android needsPermission, installerStarted, and signature errors", async () => {
    useUpdaterStore.setState({ installConfirmModalOpen: true });
    const permissionMsg =
      "Allow Fleetglass to install apps in the screen that just opened, then tap Install again.";
    vi.mocked(commands.installUpdate).mockResolvedValue({
      status: "ok",
      data: {
        success: false,
        status: "needsPermission",
        message: permissionMsg,
      },
    });
    const permRes = await useUpdaterStore.getState().installUpdate();
    expect(permRes?.status).toBe("needsPermission");
    expect(useUpdaterStore.getState().installStatus).toBe("needsPermission");
    expect(useUpdaterStore.getState().installMessage).toBe(permissionMsg);
    expect(useUpdaterStore.getState().installConfirmModalOpen).toBe(true);

    const startedMsg = "Android will ask you to confirm the install.";
    vi.mocked(commands.installUpdate).mockResolvedValue({
      status: "ok",
      data: {
        success: true,
        status: "installerStarted",
        message: startedMsg,
      },
    });
    const startRes = await useUpdaterStore.getState().installUpdate();
    expect(startRes?.status).toBe("installerStarted");
    expect(useUpdaterStore.getState().installStatus).toBe("installerStarted");
    expect(useUpdaterStore.getState().installMessage).toBe(startedMsg);
    expect(useUpdaterStore.getState().installConfirmModalOpen).toBe(false);

    useUpdaterStore.setState({ installConfirmModalOpen: true });
    vi.mocked(commands.installUpdate).mockResolvedValue({
      status: "error",
      error: { kind: "updateSignatureFailed", message: "signature check failed: invalid signature" },
    });
    const sigRes = await useUpdaterStore.getState().installUpdate();
    expect(sigRes).toBeNull();
    expect(useUpdaterStore.getState().installStatus).toBeNull();
    expect(useUpdaterStore.getState().error).toBe("signature check failed: invalid signature");
    expect(useUpdaterStore.getState().installConfirmModalOpen).toBe(true);
  });

  it("keeps install modal open on error", async () => {
    useUpdaterStore.setState({ installConfirmModalOpen: true });
    vi.mocked(commands.installUpdate).mockResolvedValue({
      status: "error",
      error: { kind: "updateCheckFailed", message: "Download failed" },
    });
    const res = await useUpdaterStore.getState().installUpdate();
    expect(res).toBeNull();
    expect(useUpdaterStore.getState().error).toBe("Download failed");
    expect(useUpdaterStore.getState().installConfirmModalOpen).toBe(true);
  });
});
