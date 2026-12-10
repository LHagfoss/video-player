import { create } from "zustand";
import { getSettings, type Settings, saveSettings } from "../ipc/settings";

interface SettingsStore extends Settings {
  /** Last failed save, shown in the panel. */
  saveError: string | null;
  update: (patch: Partial<Settings>) => void;
}

export const useSettingsStore = create<SettingsStore>((set, get) => ({
  // Same defaults as `src-tauri/src/settings.rs`, until the saved ones arrive.
  seek_step: 5,
  scroll_seek: true,
  scroll_volume: true,
  scroll_speed: 1,
  sub_scale: 1,
  haptics: true,
  saveError: null,
  update: (patch) => {
    set({ ...patch, saveError: null });
    const { saveError: _, update: __, ...settings } = get();
    saveSettings(settings).catch((err) => set({ saveError: String(err) }));
  },
}));

/** Pulls the saved settings in; defaults stay in place outside Tauri. */
export function loadSettings() {
  getSettings().then(
    (settings) => useSettingsStore.setState(settings),
    () => {},
  );
}
