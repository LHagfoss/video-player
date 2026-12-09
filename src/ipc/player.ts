import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";

export interface PlayerSnapshot {
  path: string | null;
  filename: string | null;
  time_pos: number;
  duration: number;
  paused: boolean;
  volume: number;
  muted: boolean;
  eof: boolean;
  video_width: number;
  video_height: number;
  has_file: boolean;
}

export type PlayerEvent =
  | { type: "time_pos"; value: number }
  | { type: "duration"; value: number }
  | { type: "paused"; value: boolean }
  | { type: "volume"; value: number }
  | { type: "muted"; value: boolean }
  | { type: "eof"; value: boolean }
  | { type: "file_loaded"; path: string | null; filename: string | null }
  | { type: "video_size"; width: number; height: number }
  | { type: "ended" };

export interface GlassRect {
  id: string;
  x: number;
  y: number;
  width: number;
  height: number;
  radius: number;
  opacity: number;
  viewport_h: number;
}

export interface StartupTimings {
  window_shown_ms: number | null;
  file_loaded_ms: number | null;
  first_frame_ms: number | null;
  ui_ready_ms: number | null;
}

export function getPlayerSnapshot(): Promise<PlayerSnapshot> {
  return invoke<PlayerSnapshot>("player_snapshot");
}

export function loadFile(path: string): Promise<void> {
  return invoke("player_load", { path });
}

/** Native Open panel; resolves `true` once the picked file starts loading, `false` on cancel. */
export function openVideoDialog(): Promise<boolean> {
  return invoke<boolean>("open_video_dialog");
}

export function togglePause(): Promise<boolean> {
  return invoke<boolean>("player_toggle_pause");
}

export function setPause(paused: boolean): Promise<void> {
  return invoke("player_set_pause", { paused });
}

export function seekRelative(seconds: number): Promise<void> {
  return invoke("player_seek_relative", { seconds });
}

export function seekAbsolute(seconds: number): Promise<void> {
  return invoke("player_seek_absolute", { seconds });
}

export function setVolume(volume: number): Promise<void> {
  return invoke("player_set_volume", { volume });
}

export function setMute(muted: boolean): Promise<void> {
  return invoke("player_set_mute", { muted });
}

export function toggleMute(): Promise<boolean> {
  return invoke<boolean>("player_toggle_mute");
}

export function setGlassRects(rects: GlassRect[]): Promise<void> {
  return invoke("set_glass_rects", { rects });
}

export function setChromeVisible(visible: boolean): Promise<void> {
  return invoke("set_chrome_visible", { visible });
}

export function setCursorVisible(visible: boolean): Promise<void> {
  return invoke("set_cursor_visible", { visible });
}

export function toggleFullscreen(): Promise<boolean> {
  return invoke<boolean>("toggle_fullscreen");
}

export function startDragging(): Promise<void> {
  return invoke("start_dragging");
}

export function setAspectRatio(ratio: string): Promise<void> {
  return invoke("set_aspect_ratio", { ratio });
}

export function notifyUiReady(): Promise<StartupTimings> {
  return invoke<StartupTimings>("ui_ready");
}

export function listenPlayerEvents(handler: (event: PlayerEvent) => void): Promise<UnlistenFn> {
  return listen<PlayerEvent>("player:event", (ev) => handler(ev.payload));
}

/** `true` while a file is dragged over the window, `false` when it leaves or drops. */
export function listenDragHover(handler: (hovering: boolean) => void): Promise<UnlistenFn> {
  return listen<boolean>("ui:drag", (ev) => handler(ev.payload));
}
