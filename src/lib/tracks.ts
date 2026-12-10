import type { Track } from "../ipc/player";

const CODECS: Record<string, string> = {
  subrip: "SRT",
  webvtt: "VTT",
  ass: "ASS",
  mov_text: "Text",
  hdmv_pgs_subtitle: "PGS",
  dvd_subtitle: "VobSub",
  eac3: "E-AC-3",
  ac3: "AC-3",
  truehd: "TrueHD",
};

const CHANNELS: Record<number, string> = { 1: "Mono", 2: "Stereo", 6: "5.1", 7: "6.1", 8: "7.1" };

function languageName(code: string): string | null {
  // "und" and friends say nothing; a title or number says more.
  if (/^(und|mis|mul|zxx)$/i.test(code)) return null;
  try {
    const name = new Intl.DisplayNames("en", { type: "language" }).of(code.replace("_", "-"));
    return name && name !== code ? name : code.toUpperCase();
  } catch {
    return code.toUpperCase();
  }
}

/** What to call a track in a list, and the smaller print after it. */
export function describeTrack(track: Track): { label: string; detail: string } {
  const language = track.lang ? languageName(track.lang) : null;
  const label = language ?? track.title ?? `Track ${track.id}`;
  const codec = track.codec ? (CODECS[track.codec] ?? track.codec.toUpperCase()) : null;
  // A title that only repeats the language adds nothing.
  const title =
    track.title && track.title.toLowerCase() !== label.toLowerCase() ? track.title : null;
  const detail = [
    title,
    track.forced && "Forced",
    track.external && "External",
    track.channels && (CHANNELS[track.channels] ?? `${track.channels} ch`),
    codec,
  ];
  return { label, detail: detail.filter(Boolean).join(" · ") };
}
