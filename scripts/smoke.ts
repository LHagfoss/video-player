// End-to-end check: opens a generated video in a real VidP window and drives it
// with `vidp ctl`. Uses its own socket, so a VidP you are watching is left alone.
//
//   bun run smoke [path/to/vidp] [--keep]
//
// `--keep` keeps the fixture and the screenshots.
import { existsSync, mkdtempSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";

const keep = process.argv.includes("--keep");
const binary = resolve(
  process.argv.slice(2).find((a) => !a.startsWith("--")) ?? "src-tauri/target/debug/vidp",
);
if (!existsSync(binary)) throw new Error(`no such binary: ${binary}`);

const dir = mkdtempSync(join(tmpdir(), "vidp-smoke-"));
const video = join(dir, "fixture.mkv");
const second = join(dir, "second.mkv");
const subtitles = join(dir, "extra.srt");
// Short: a socket path has room for about 100 characters.
const socket = `/tmp/vidp-smoke-${process.pid}.sock`;
const env = { ...process.env, VIDP_SOCKET: socket };

interface Status {
  path: string | null;
  time_pos: number | null;
  duration: number | null;
  paused: boolean;
  seeking: boolean;
  volume: number;
  sub_delay: number;
  tracks: { kind: string; id: number; selected: boolean; external: boolean }[];
  window: { width: number; height: number; visible: boolean } | null;
}

async function run(cmd: string[]) {
  const proc = Bun.spawn(cmd, { env, stdout: "pipe", stderr: "pipe" });
  const [stdout, stderr, code] = await Promise.all([
    new Response(proc.stdout).text(),
    new Response(proc.stderr).text(),
    proc.exited,
  ]);
  return { stdout, stderr, code };
}

async function ctl(...args: string[]) {
  const { stdout, stderr, code } = await run([binary, "ctl", ...args, "--json"]);
  if (code !== 0) throw new Error(`ctl ${args.join(" ")}: exit ${code} ${stdout}${stderr}`);
  return JSON.parse(stdout);
}

async function exitCode(expected: number, ...args: string[]) {
  const { code } = await run([binary, ...args]);
  check(`vidp ${args.join(" ")} exits ${expected}`, code === expected, code);
}

/** Asks for the status until it is as expected. */
async function until(what: string, ok: (s: Status) => boolean) {
  const deadline = Date.now() + 10_000;
  let last: unknown;
  while (Date.now() < deadline) {
    try {
      const status: Status = await ctl("status");
      if (ok(status)) {
        console.log(`  ok  ${what}`);
        return status;
      }
      last = status;
    } catch (err) {
      last = err;
    }
    await Bun.sleep(50);
  }
  throw new Error(`timed out: ${what}\n${last instanceof Error ? last : JSON.stringify(last)}`);
}

function check(what: string, ok: boolean, got?: unknown) {
  if (!ok) throw new Error(`failed: ${what} (got ${JSON.stringify(got)})`);
  console.log(`  ok  ${what}`);
}

const selected = (s: Status, kind: string) =>
  s.tracks.find((t) => t.kind === kind && t.selected)?.id ?? null;
const near = (value: number | null, target: number) =>
  value !== null && Math.abs(value - target) < 0.5;

async function makeFixtures() {
  const cue = (text: string) => `1\n00:00:00,000 --> 00:00:30,000\n${text}\n`;
  writeFileSync(join(dir, "inner.srt"), cue("Built-in subtitle"));
  writeFileSync(subtitles, cue("External subtitle"));
  const made = await run(
    [
      "ffmpeg -v error -y -f lavfi -i testsrc2=s=1280x720:r=30:d=30",
      "-f lavfi -i sine=440:d=30 -f lavfi -i sine=880:d=30 -i",
    ]
      .join(" ")
      .split(" ")
      .concat(join(dir, "inner.srt"))
      .concat("-map 0 -map 1 -map 2 -map 3 -c:v libx264 -preset ultrafast -c:a aac".split(" "))
      .concat("-metadata:s:a:0 language=eng -metadata:s:a:1 language=nor".split(" "))
      .concat(["-metadata:s:s:0", "language=eng", "-pix_fmt", "yuv420p", video]),
  );
  if (made.code !== 0) throw new Error(`ffmpeg: ${made.stderr}`);
  const copied = await run(["ffmpeg", "-v", "error", "-y", "-i", video, "-c", "copy", second]);
  if (copied.code !== 0) throw new Error(`ffmpeg: ${copied.stderr}`);
}

let app: Bun.Subprocess | undefined;
try {
  await makeFixtures();
  await exitCode(2, "ctl", "status");

  app = Bun.spawn([binary, video], {
    env,
    stdout: "ignore",
    stderr: Bun.file(join(dir, "app.log")),
  });
  await until("opens the video and plays", (s) => s.path === video && (s.time_pos ?? 0) > 0.2);

  await ctl("volume", "0");
  check("volume", (await ctl("status")).volume === 0);
  await ctl("pause");
  check("pauses at once", (await ctl("status")).paused === true);

  await ctl("seek", "0:10");
  await until("seeks to a time", (s) => !s.seeking && near(s.time_pos, 10));
  await ctl("seek", "+5");
  await until("seeks forward", (s) => !s.seeking && near(s.time_pos, 15));
  await ctl("seek", "-10");
  await until("seeks back", (s) => !s.seeking && near(s.time_pos, 5));
  await ctl("seek", "50%");
  await until("seeks to a percentage", (s) => !s.seeking && near(s.time_pos, 15));

  const { tracks }: Status = await ctl("status");
  check("lists tracks", tracks.length === 3, tracks);
  await ctl("track", "audio", "2");
  await until("picks audio", (s) => selected(s, "audio") === 2);
  await ctl("track", "sub", "1");
  await until("picks subtitles", (s) => selected(s, "sub") === 1);
  await ctl("track", "sub", "off");
  await until("turns subtitles off", (s) => selected(s, "sub") === null);
  await ctl("sub-add", subtitles);
  await until("adds subtitles", (s) => s.tracks.some((t) => t.external && t.selected));
  await ctl("sub-delay", "0.5");
  check("delays subtitles", (await ctl("status")).sub_delay === 0.5);
  await exitCode(3, "ctl", "track", "audio", "9");
  await exitCode(1, "ctl", "seek", "later");
  await exitCode(2, "ctl", "sub-add", join(dir, "missing.srt"));

  for (const shot of ["screenshot", "window-shot"]) {
    const out = join(dir, `${shot}.png`);
    await ctl(shot, out);
    check(`${shot} writes an image`, statSync(out).size > 10_000, statSync(out).size);
  }

  const opened = await run([binary, second]);
  check("a second vidp hands its file over", opened.code === 0, opened);
  await until("and the first one plays it", (s) => s.path === second && !s.paused);

  await ctl("quit");
  check("quits", (await app.exited) === 0, app.exitCode);
  check("removes its socket", !existsSync(socket));
  console.log("smoke: OK");
} catch (err) {
  console.error(`smoke: FAIL ${err instanceof Error ? err.message : err}`);
  const log = Bun.file(join(dir, "app.log"));
  if (await log.exists()) console.error(await log.text());
  process.exitCode = 1;
} finally {
  // Only ever the copy started here.
  if (app && app.exitCode === null) app.kill();
  rmSync(socket, { force: true });
  if (keep) console.log(`kept ${dir}`);
  else rmSync(dir, { recursive: true, force: true });
}
