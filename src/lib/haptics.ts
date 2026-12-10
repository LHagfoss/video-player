import { invoke } from "@tauri-apps/api/core";
import { useSettingsStore } from "../state/settings";

/** Mirrors `Haptic` in `src-tauri/src/haptics.rs`. */
type Haptic = "hover" | "press" | "snap";

const CONTROLS = "button, input, [role=slider], [role=menuitem], [role=menuitemradio]";

/** Closer taps than this blur into a buzz. */
const MIN_GAP_MS = 40;
let lastTap = 0;

export function haptic(kind: Haptic) {
  if (!useSettingsStore.getState().haptics) return;
  const now = performance.now();
  if (kind !== "press" && now - lastTap < MIN_GAP_MS) return;
  lastTap = now;
  void invoke("haptic", { kind }).catch(() => {});
}

function controlAt(target: EventTarget | null): Element | null {
  const el = target instanceof Element ? target.closest(CONTROLS) : null;
  return el?.matches(":disabled") ? null : el;
}

/** Taps the trackpad when the pointer reaches a control, and when it is pressed. */
export function installHaptics(): () => void {
  let over: Element | null = null;
  const onOver = (e: PointerEvent) => {
    const control = controlAt(e.target);
    if (control === over) return;
    over = control;
    // Passing over other controls during a drag says nothing.
    if (control && e.buttons === 0) haptic("hover");
  };
  const onDown = (e: PointerEvent) => {
    if (e.button === 0 && controlAt(e.target)) haptic("press");
  };
  const onLeave = () => {
    over = null;
  };
  document.addEventListener("pointerover", onOver, { passive: true });
  document.addEventListener("pointerdown", onDown, { passive: true, capture: true });
  document.documentElement.addEventListener("pointerleave", onLeave);
  return () => {
    document.removeEventListener("pointerover", onOver);
    document.removeEventListener("pointerdown", onDown, { capture: true });
    document.documentElement.removeEventListener("pointerleave", onLeave);
  };
}
