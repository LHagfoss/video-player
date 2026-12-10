import { type GlassRect, setGlassRects } from "../ipc/player";

interface Entry {
  id: string;
  el: HTMLElement;
  radius: number;
  visible: boolean;
}

/** Longer than any panel transition in src/index.css. */
const GLASS_ANIMATE_MS = 340;

const entries = new Map<string, Entry>();
let scheduledRaf = 0;
let animateUntilMs = 0;
let lastSerialized = "";

function flush() {
  scheduledRaf = 0;
  const rects: GlassRect[] = [];

  const viewportW = window.innerWidth;
  const viewportH = window.innerHeight;
  for (const entry of entries.values()) {
    const domRect = entry.el.getBoundingClientRect();
    const computedOpacity = Number.parseFloat(getComputedStyle(entry.el).opacity);
    const opacity = Number.isFinite(computedOpacity) ? computedOpacity : entry.visible ? 1 : 0;

    if (domRect.width > 0.5 && domRect.height > 0.5 && opacity > 0.005) {
      rects.push({
        id: entry.id,
        x: Math.round(domRect.left * 10) / 10,
        y: Math.round(domRect.top * 10) / 10,
        width: Math.round(domRect.width * 10) / 10,
        height: Math.round(domRect.height * 10) / 10,
        radius: entry.radius,
        opacity: Math.round(opacity * 1000) / 1000,
        viewport_w: Math.round(viewportW * 10) / 10,
        viewport_h: Math.round(viewportH * 10) / 10,
      });
    }
  }

  const serialized = JSON.stringify(rects);
  if (serialized !== lastSerialized) {
    lastSerialized = serialized;
    void setGlassRects(rects).catch(() => {
      // Ignore outside Tauri.
    });
  }

  if (performance.now() < animateUntilMs) {
    scheduledRaf = requestAnimationFrame(flush);
  }
}

export function syncGlassNow() {
  if (scheduledRaf) {
    cancelAnimationFrame(scheduledRaf);
    scheduledRaf = 0;
  }
  flush();
}

export function scheduleGlassSync(animateMs = 0) {
  if (animateMs > 0) {
    animateUntilMs = Math.max(animateUntilMs, performance.now() + animateMs);
  }
  if (!scheduledRaf) {
    scheduledRaf = requestAnimationFrame(flush);
  }
}

export function registerGlass(id: string, el: HTMLElement, radius: number, visible: boolean) {
  const prev = entries.get(id);
  const visibilityChanged = prev ? prev.visible !== visible : true;
  entries.set(id, { id, el, radius, visible });
  scheduleGlassSync(visibilityChanged ? GLASS_ANIMATE_MS : 0);
}

export function unregisterGlass(id: string) {
  if (entries.delete(id)) {
    scheduleGlassSync(0);
  }
}

if (typeof window !== "undefined") {
  window.addEventListener(
    "resize",
    () => {
      syncGlassNow();
      // Popovers move a frame or two after the resize.
      scheduleGlassSync(120);
    },
    { passive: true },
  );
}
