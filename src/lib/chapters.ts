import type { Chapter } from "../ipc/player";

/** Where `time` falls in mpv's chapter list; -1 before the first one. */
export function chapterAt(chapters: Chapter[], time: number): number {
  return chapters.filter((c) => c.time <= time).length - 1;
}
