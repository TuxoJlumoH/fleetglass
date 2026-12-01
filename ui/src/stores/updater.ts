import { create } from "zustand";
import {
  commands,
  type InstallUpdateResult,
  type InstallUpdateStatus,
  type UpdateInfo_Serialize,
} from "../generated/bindings";

const LAST_CHECK_KEY = "fleetglass.updater.lastCheckTime";
const TWENTY_FOUR_HOURS_MS = 24 * 60 * 60 * 1000;

function storage(): Storage | null {
  try {
    return typeof localStorage === "undefined" ? null : localStorage;
  } catch {
    return null;
  }
}

function loadLastCheckTime(): number | null {
  const raw = storage()?.getItem(LAST_CHECK_KEY);
  if (!raw) return null;
  const num = Number(raw);
  return Number.isFinite(num) && num > 0 ? num : null;
}

function saveLastCheckTime(time: number): void {
  storage()?.setItem(LAST_CHECK_KEY, String(time));
}

export interface UpdaterState {
  updateCheckEnabled: boolean;
  checking: boolean;
  installing: boolean;
  error: string | null;
  installMessage: string | null;
  installStatus: InstallUpdateStatus | null;
  availableUpdate: UpdateInfo_Serialize | null;
  lastCheckTime: number | null;
  settingsModalOpen: boolean;
  releaseNotesModalOpen: boolean;
  installConfirmModalOpen: boolean;

  init: () => Promise<void>;
  loadSettings: () => Promise<void>;
  setUpdateCheckEnabled: (enabled: boolean) => Promise<void>;
  checkForUpdates: (manual?: boolean) => Promise<UpdateInfo_Serialize | null>;
  installUpdate: () => Promise<InstallUpdateResult | null>;
  openSettingsModal: () => void;
  closeSettingsModal: () => void;
  openReleaseNotesModal: () => void;
  closeReleaseNotesModal: () => void;
  openInstallConfirmModal: () => void;
  closeInstallConfirmModal: () => void;
}

export const useUpdaterStore = create<UpdaterState>((set, get) => ({
  updateCheckEnabled: false,
  checking: false,
  installing: false,
  error: null,
  installMessage: null,
  installStatus: null,
  availableUpdate: null,
  lastCheckTime: loadLastCheckTime(),
  settingsModalOpen: false,
  releaseNotesModalOpen: false,
  installConfirmModalOpen: false,

  init: async () => {
    await get().loadSettings();
    const { updateCheckEnabled, lastCheckTime, checkForUpdates } = get();
    if (!updateCheckEnabled) return;
    const now = Date.now();
    if (lastCheckTime && now - lastCheckTime < TWENTY_FOUR_HOURS_MS) {
      return;
    }
    await checkForUpdates(false);
  },

  loadSettings: async () => {
    try {
      const res = await commands.getUpdateCheckEnabled();
      if (res.status === "ok") {
        set({ updateCheckEnabled: res.data });
      }
    } catch {
      // Offline / test fallback
    }
  },

  setUpdateCheckEnabled: async (enabled: boolean) => {
    set({ updateCheckEnabled: enabled, error: null });
    try {
      const res = await commands.setUpdateCheckEnabled(enabled);
      if (res.status === "error") {
        set({ error: res.error.message });
      }
    } catch (e) {
      set({ error: e instanceof Error ? e.message : String(e) });
    }
  },

  checkForUpdates: async (manual = false) => {
    set({ checking: true, error: null });
    try {
      const res = await commands.checkForUpdate(manual);
      if (res.status === "ok") {
        const now = Date.now();
        saveLastCheckTime(now);
        set({
          checking: false,
          availableUpdate: res.data,
          lastCheckTime: now,
          installMessage: null,
          installStatus: null,
        });
        return res.data;
      } else {
        set({
          checking: false,
          error: res.error.message,
        });
        return null;
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      set({ checking: false, error: msg });
      return null;
    }
  },

  installUpdate: async () => {
    set({ installing: true, error: null, installMessage: null, installStatus: null });
    try {
      const res = await commands.installUpdate();
      if (res.status === "ok") {
        if (res.data.success) {
          set({
            installing: false,
            installMessage: res.data.message,
            installStatus: res.data.status,
            installConfirmModalOpen: false,
          });
        } else {
          set({
            installing: false,
            installMessage: res.data.message,
            installStatus: res.data.status,
            installConfirmModalOpen: true,
          });
        }
        return res.data;
      } else {
        set({
          installing: false,
          error: res.error.message,
          installStatus: null,
          installConfirmModalOpen: true,
        });
        return null;
      }
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      set({
        installing: false,
        error: msg,
        installStatus: null,
        installConfirmModalOpen: true,
      });
      return null;
    }
  },

  openSettingsModal: () => {
    set({ settingsModalOpen: true });
  },
  closeSettingsModal: () => {
    set({ settingsModalOpen: false });
  },
  openReleaseNotesModal: () => {
    set({ releaseNotesModalOpen: true });
  },
  closeReleaseNotesModal: () => {
    set({ releaseNotesModalOpen: false });
  },
  openInstallConfirmModal: () => {
    set({ installConfirmModalOpen: true, error: null, installMessage: null, installStatus: null });
  },
  closeInstallConfirmModal: () => {
    set({ installConfirmModalOpen: false });
  },
}));
