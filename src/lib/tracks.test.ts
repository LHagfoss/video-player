import { expect, test } from "bun:test";
import type { Track } from "../ipc/player";
import { describeTrack } from "./tracks";

const base: Track = {
  kind: "audio",
  id: 2,
  title: null,
  lang: null,
  codec: null,
  channels: null,
  selected: false,
  forced: false,
  external: false,
};

test.each<[Partial<Track>, string, string]>([
  [{ lang: "eng", codec: "eac3", channels: 6 }, "English", "5.1 · E-AC-3"],
  [{ lang: "ger", title: "German" }, "German", ""],
  [{ lang: "en", title: "Commentary" }, "English", "Commentary"],
  [{ lang: "und", title: "Director" }, "Director", ""],
  [{}, "Track 2", ""],
  [{ lang: "not a code" }, "NOT A CODE", ""],
  [
    { kind: "sub", title: "Movie.srt", external: true, codec: "subrip" },
    "Movie.srt",
    "External · SRT",
  ],
])("describeTrack(%p)", (patch, label, detail) => {
  expect(describeTrack({ ...base, ...patch })).toEqual({ label, detail });
});
