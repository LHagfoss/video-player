import {
  setAspectRatio,
  setVolume,
  toggleFullscreen,
  toggleMute,
  togglePause,
} from "../ipc/player";
import { usePlayerStore } from "../state/player";
import { useSettingsStore } from "../state/settings";
import { aspectRatioLabel, useUiStore } from "../state/ui";
import * as actions from "./actions";
import { haptic } from "./haptics";

const ignore = () => {};

export function playPause() {
  const { eof, timePos } = usePlayerStore.getState();
  togglePause().then((paused) => {
    actions.seekHud(paused ? "Pause" : eof ? "Replay" : "Resume", eof ? 0 : timePos);
  }, ignore);
}

export function mute() {
  toggleMute().then((muted) => {
    if (muted) useUiStore.getState().showHud("Muted", "0%", 0);
    else actions.volumeHud(usePlayerStore.getState().volume);
  }, ignore);
}

export function nextAspectRatio() {
  const { cycleAspectRatio, showHud } = useUiStore.getState();
  const next = cycleAspectRatio();
  void setAspectRatio(next).catch(ignore);
  showHud("Aspect Ratio", aspectRatioLabel(next));
}

function changeVolume(delta: number) {
  const player = usePlayerStore.getState();
  const next = Math.min(150, Math.max(0, Math.round(player.volume + delta)));
  if (next === 0 || next === 100 || next === 150) haptic("snap");
  player.setLocalVolume(next);
  void setVolume(next).catch(ignore);
  actions.volumeHud(next);
}

function arrow(e: KeyboardEvent, direction: 1 | -1) {
  const step = useSettingsStore.getState().seek_step;
  actions.jump((e.shiftKey ? step * 3 : step) * direction);
}

const slower = () => actions.changeSpeedHud(usePlayerStore.getState().speed - 0.25);
const faster = () => actions.changeSpeedHud(usePlayerStore.getState().speed + 0.25);

/** By `KeyboardEvent.key`, lowercased. The settings panel lists them for the user. */
const KEYS: Record<string, (e: KeyboardEvent) => void> = {
  arrowleft: (e) => arrow(e, -1),
  arrowright: (e) => arrow(e, 1),
  arrowup: () => changeVolume(5),
  arrowdown: () => changeVolume(-5),
  "[": slower,
  "-": slower,
  "]": faster,
  "+": faster,
  "=": faster,
  backspace: () => actions.changeSpeedHud(1),
  ",": () => actions.frame(true),
  ".": () => actions.frame(false),
  pageup: () => actions.goToChapter(-1),
  pagedown: () => actions.goToChapter(1),
};

/** These run once however long they are held. */
const KEYS_ONCE: Record<string, () => void> = {
  " ": playPause,
  f: () => void toggleFullscreen().catch(ignore),
  m: mute,
  a: nextAspectRatio,
  l: actions.abLoop,
  r: actions.repeat,
  s: actions.screenshot,
  i: actions.miniPlayer,
  t: actions.float,
  n: () => actions.goToFile(1),
  p: () => actions.goToFile(-1),
};

export function installShortcuts(): () => void {
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.defaultPrevented || e.metaKey || e.ctrlKey) return;
    // Nordic and other layouts type brackets with Option.
    if (e.altKey && e.key !== "[" && e.key !== "]") return;
    if (!usePlayerStore.getState().hasFile) return;
    const key = e.key.toLowerCase();
    const run = KEYS[key];
    const once = KEYS_ONCE[key];
    if (!run && !once) return;
    e.preventDefault();
    if (run) run(e);
    else if (!e.repeat) once?.();
  };
  window.addEventListener("keydown", onKeyDown);
  return () => window.removeEventListener("keydown", onKeyDown);
}

/** Says so when a video picks up where it was left. */
export function installResumeHud(): () => void {
  // This loads along with the first video, so that one counts as new too.
  let isNew = true;
  return usePlayerStore.subscribe((state, prev) => {
    if (state.path !== prev.path) isNew = true;
    // The video's first time comes a moment after its path.
    if (!isNew || state.timePos === prev.timePos) return;
    isNew = false;
    if (state.timePos > 10) actions.seekHud("Resumed", state.timePos);
  });
}
