import { create } from "zustand";
import {
  type AbLoop,
  type Chapter,
  getPlayerSnapshot,
  listenPlayerEvents,
  notifyUiReady,
  type PlayerEvent,
  type PlayerSnapshot,
  type Track,
} from "../ipc/player";

interface PlayerStore {
  path: string | null;
  filename: string | null;
  timePos: number;
  lastTimeSyncMs: number;
  duration: number;
  paused: boolean;
  volume: number;
  muted: boolean;
  eof: boolean;
  videoWidth: number;
  videoHeight: number;
  hasFile: boolean;
  /** Audio and subtitle tracks. */
  tracks: Track[];
  /** Seconds; mpv resets it on every new file. */
  subDelay: number;
  speed: number;
  chapters: Chapter[];
  abLoop: AbLoop;
  applySnapshot: (snap: PlayerSnapshot) => void;
  applyEvent: (ev: PlayerEvent) => void;
  setLocalTimePos: (timePos: number) => void;
  setLocalVolume: (volume: number) => void;
}

export const usePlayerStore = create<PlayerStore>((set) => ({
  path: null,
  filename: null,
  timePos: 0,
  lastTimeSyncMs: performance.now(),
  duration: 0,
  paused: true,
  volume: 100,
  muted: false,
  eof: false,
  videoWidth: 0,
  videoHeight: 0,
  hasFile: false,
  tracks: [],
  subDelay: 0,
  speed: 1,
  chapters: [],
  abLoop: [null, null],

  applySnapshot: (snap) =>
    set({
      path: snap.path,
      filename: snap.filename,
      timePos: snap.time_pos,
      lastTimeSyncMs: performance.now(),
      duration: snap.duration,
      paused: snap.paused,
      volume: snap.volume,
      muted: snap.muted,
      eof: snap.eof,
      videoWidth: snap.video_width,
      videoHeight: snap.video_height,
      hasFile: snap.has_file,
      tracks: snap.tracks,
      subDelay: snap.sub_delay,
      speed: snap.speed,
      chapters: snap.chapters,
      abLoop: snap.ab_loop,
    }),

  applyEvent: (ev) => {
    switch (ev.type) {
      case "time_pos":
        set({ timePos: ev.value, lastTimeSyncMs: performance.now() });
        break;
      case "duration":
        set({ duration: ev.value });
        break;
      case "paused":
        set({ paused: ev.value, lastTimeSyncMs: performance.now() });
        break;
      case "volume":
        set({ volume: ev.value });
        break;
      case "muted":
        set({ muted: ev.value });
        break;
      case "eof":
        set({ eof: ev.value });
        break;
      case "file_loaded":
        set({
          hasFile: true,
          path: ev.path,
          filename: ev.filename,
          eof: false,
          subDelay: 0,
          lastTimeSyncMs: performance.now(),
        });
        break;
      case "video_size":
        set({ videoWidth: ev.width, videoHeight: ev.height });
        break;
      case "tracks":
        set({ tracks: ev.value });
        break;
      case "sub_delay":
        set({ subDelay: ev.value });
        break;
      case "speed":
        set({ speed: ev.value });
        break;
      case "chapters":
        set({ chapters: ev.value });
        break;
      case "ab_loop":
        set({ abLoop: ev.value });
        break;
      case "ended":
        break;
    }
  },

  setLocalTimePos: (timePos) => set({ timePos, lastTimeSyncMs: performance.now() }),
  setLocalVolume: (volume) => set({ volume }),
}));

export async function initPlayerBridge(): Promise<() => void> {
  const unlisten = await listenPlayerEvents((ev) => {
    usePlayerStore.getState().applyEvent(ev);
  });

  try {
    const snap = await getPlayerSnapshot();
    usePlayerStore.getState().applySnapshot(snap);
  } catch {
    // Running outside Tauri (e.g. vite dev in browser) — ignore.
  }

  try {
    await notifyUiReady();
  } catch {
    // Ignore outside Tauri.
  }

  return unlisten;
}
