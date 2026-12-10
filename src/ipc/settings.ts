import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

/** Mirrors `Settings` in `src-tauri/src/settings.rs`. */
export interface Settings {
  seek_step: number;
  scroll_seek: boolean;
  scroll_volume: boolean;
  scroll_speed: number;
  sub_scale: number;
  haptics: boolean;
}

export function getSettings(): Promise<Settings> {
  return invoke<Settings>("settings_get");
}

/** Applies and saves; resolves to the values after clamping. */
export function saveSettings(settings: Settings): Promise<Settings> {
  return invoke<Settings>("settings_set", { settings });
}

/** Subtitle delay for the current file only; mpv resets it on the next one. */
export function setSubDelay(seconds: number): Promise<void> {
  return invoke("player_set_sub_delay", { seconds });
}

export function isDefaultPlayer(): Promise<boolean> {
  return invoke<boolean>("is_default_player");
}

export function makeDefaultPlayer(): Promise<void> {
  return invoke("make_default_player");
}

/** Fires when Settings… (Cmd+,) is picked from the app menu. */
export function listenOpenSettings(handler: () => void): Promise<UnlistenFn> {
  return listen("ui:settings", handler);
}
