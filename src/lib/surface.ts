// The video itself: click to pause, drag to move the window, double-click for
// fullscreen.
import { startDragging, toggleFullscreen } from "../ipc/player";
import { playPause } from "./shortcuts";

/** A press that travels further than this moves the window instead of pausing. */
const DRAG_DISTANCE = 4;

const onVideo = (e: MouseEvent) => e.target instanceof Element && e.target.matches("main");

export function installSurface(): () => void {
  let press: { x: number; y: number } | null = null;

  const onDown = (e: MouseEvent) => {
    press = e.button === 0 && !e.ctrlKey && onVideo(e) ? { x: e.clientX, y: e.clientY } : null;
  };
  const onMove = (e: MouseEvent) => {
    if (!press) return;
    if (!(e.buttons & 1)) press = null;
    else if (Math.hypot(e.clientX - press.x, e.clientY - press.y) > DRAG_DISTANCE) {
      press = null;
      void startDragging().catch(() => {});
    }
  };
  // Pauses at once instead of waiting for a second click, which undoes it.
  const onUp = (e: MouseEvent) => {
    if (press && e.button === 0 && onVideo(e)) playPause();
    press = null;
  };
  const onDouble = (e: MouseEvent) => {
    if (onVideo(e)) void toggleFullscreen().catch(() => {});
  };

  window.addEventListener("mousedown", onDown);
  window.addEventListener("mousemove", onMove, { passive: true });
  window.addEventListener("mouseup", onUp);
  window.addEventListener("dblclick", onDouble);
  return () => {
    window.removeEventListener("mousedown", onDown);
    window.removeEventListener("mousemove", onMove);
    window.removeEventListener("mouseup", onUp);
    window.removeEventListener("dblclick", onDouble);
  };
}
