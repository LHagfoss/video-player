// Player actions shared by the keyboard, the control bar and the menu.
import * as playback from "../ipc/playback";
import { seekRelative } from "../ipc/player";
import { usePlayerStore } from "../state/player";
import { useUiStore } from "../state/ui";
import { haptic } from "./haptics";
import { formatTimePadded } from "./time";

const hud = (title: string, detail = "", progress?: number) =>
  useUiStore.getState().showHud(title, detail, progress);
const failed = (err: unknown) => hud(typeof err === "string" ? err : "That didn't work");

export const speedLabel = (speed: number) => `${Number(speed.toFixed(2))}×`;

export function changeSpeed(speed: number) {
  const next = Math.min(4, Math.max(0.25, Math.round(speed * 100) / 100));
  usePlayerStore.setState({ speed: next });
  void playback.setSpeed(next).catch(() => {});
}

export function changeSpeedHud(speed: number) {
  changeSpeed(speed);
  hud("Speed", speedLabel(usePlayerStore.getState().speed));
}

export function seekHud(title: string, target: number) {
  const { duration } = usePlayerStore.getState();
  hud(
    title,
    `${formatTimePadded(target)} / ${formatTimePadded(duration)}`,
    duration > 0 ? target / duration : undefined,
  );
}

export function jump(delta: number) {
  const { duration, timePos, setLocalTimePos } = usePlayerStore.getState();
  const target = Math.min(duration, Math.max(0, timePos + delta));
  if (target === 0 || target === duration) haptic("snap");
  setLocalTimePos(target);
  void seekRelative(delta).catch(() => {});
  seekHud(delta > 0 ? `+${delta}s` : `${delta}s`, target);
}

export function volumeHud(volume: number) {
  hud("Volume", `${Math.round(volume)}%`, Math.min(1, volume / 100));
}

export function abLoop() {
  const {
    abLoop: [a, b],
    timePos,
  } = usePlayerStore.getState();
  const at = formatTimePadded(timePos);
  if (a === null) hud("Loop start", `${at} · press again for the end`);
  else if (b === null) hud("Loop", `${formatTimePadded(Math.min(a, timePos))} to ${at}`);
  else hud("Loop off");
  void playback.stepAbLoop().catch(failed);
}

export function repeat() {
  playback.toggleRepeat().then((on) => hud(on ? "Repeat on" : "Repeat off"), failed);
}

export function screenshot() {
  playback.takeScreenshot().then((name) => hud("Screenshot saved", name), failed);
}

export function miniPlayer() {
  playback.toggleMiniPlayer().then((on) => hud(on ? "Mini player" : "Full size"), failed);
}

export function float() {
  playback.toggleFloat().then((on) => hud(on ? "Always on top" : "Not on top"), failed);
}

export function goToFile(step: 1 | -1) {
  playback
    .stepFile(step)
    .then((found) => {
      if (!found) hud(step > 0 ? "Last video" : "First video", "in this folder");
    })
    .catch(failed);
}

export function goToChapter(step: 1 | -1) {
  const { chapters } = usePlayerStore.getState();
  if (chapters.length === 0) return hud("No chapters");
  hud(step > 0 ? "Next chapter" : "Previous chapter");
  void playback.stepChapter(step).catch(failed);
}

export function frame(back: boolean) {
  void playback.stepFrame(back).catch(failed);
}
