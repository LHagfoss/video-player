import { invoke } from "@tauri-apps/api/core";

export function setSpeed(speed: number): Promise<void> {
  return invoke("player_set_speed", { speed });
}

/** Sets A, then B, then clears the loop. */
export function stepAbLoop(): Promise<void> {
  return invoke("player_ab_loop");
}

/** Resolves to whether the video now repeats. */
export function toggleRepeat(): Promise<boolean> {
  return invoke("player_toggle_repeat");
}

export function stepFrame(back: boolean): Promise<void> {
  return invoke("player_step_frame", { back });
}

export function stepChapter(step: 1 | -1): Promise<void> {
  return invoke("player_step_chapter", { step });
}

/** Next or previous video in the folder; resolves `false` at its end. */
export function stepFile(step: 1 | -1): Promise<boolean> {
  return invoke("player_step_file", { step });
}

/** Resolves to the name of the picture saved in Pictures/VidP. */
export function takeScreenshot(): Promise<string> {
  return invoke("player_screenshot");
}

/** Resolves to whether the mini player is now on. */
export function toggleMiniPlayer(): Promise<boolean> {
  return invoke("toggle_mini_player");
}

/** Resolves to whether the window now floats on top. */
export function toggleFloat(): Promise<boolean> {
  return invoke("toggle_float");
}

export function closeThumbnails(): Promise<void> {
  return invoke("thumbnails_close");
}

/** A preview of the open video near `seconds`. */
export async function getThumbnail(seconds: number): Promise<ImageData> {
  const bytes = await invoke<ArrayBuffer>("thumbnail", { seconds });
  const size = new DataView(bytes);
  return new ImageData(
    new Uint8ClampedArray(bytes, 4),
    size.getUint16(0, true),
    size.getUint16(2, true),
  );
}
