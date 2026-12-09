import { create } from "zustand";

export interface HudState {
  id: number;
  title: string;
  subtitle: string;
  visible: boolean;
}

export const ASPECT_RATIOS = ["auto", "16:9", "4:3", "21:9", "1:1", "free"] as const;
export type AspectRatio = (typeof ASPECT_RATIOS)[number];

export function aspectRatioLabel(ratio: AspectRatio): string {
  if (ratio === "auto") return "Auto";
  if (ratio === "free") return "Free";
  return ratio;
}

interface UiStore {
  chromeVisible: boolean;
  hoveringChrome: boolean;
  showRemaining: boolean;
  aspectRatio: AspectRatio;
  hud: HudState | null;
  setChromeVisible: (visible: boolean) => void;
  setHoveringChrome: (hovering: boolean) => void;
  toggleShowRemaining: () => void;
  cycleAspectRatio: () => AspectRatio;
  showHud: (title: string, subtitle: string) => void;
  hideHud: () => void;
}

let hudCounter = 0;
let hudHideTimer: ReturnType<typeof setTimeout> | null = null;
let hudClearTimer: ReturnType<typeof setTimeout> | null = null;

export const useUiStore = create<UiStore>((set, get) => ({
  chromeVisible: false,
  hoveringChrome: false,
  showRemaining: false,
  aspectRatio: "auto",
  hud: null,

  setChromeVisible: (visible) => set({ chromeVisible: visible }),
  setHoveringChrome: (hovering) => set({ hoveringChrome: hovering }),
  toggleShowRemaining: () => set((s) => ({ showRemaining: !s.showRemaining })),
  cycleAspectRatio: () => {
    const idx = ASPECT_RATIOS.indexOf(get().aspectRatio);
    const next = ASPECT_RATIOS[(idx + 1) % ASPECT_RATIOS.length] ?? "auto";
    set({ aspectRatio: next });
    return next;
  },

  showHud: (title, subtitle) => {
    if (hudHideTimer) clearTimeout(hudHideTimer);
    if (hudClearTimer) clearTimeout(hudClearTimer);

    const id = ++hudCounter;
    set({ hud: { id, title, subtitle, visible: true } });

    hudHideTimer = setTimeout(() => {
      set((s) => (s.hud && s.hud.id === id ? { hud: { ...s.hud, visible: false } } : s));
      hudClearTimer = setTimeout(() => {
        set((s) => (s.hud && s.hud.id === id ? { hud: null } : s));
      }, 260);
    }, 1100);
  },

  hideHud: () => {
    if (hudHideTimer) clearTimeout(hudHideTimer);
    if (hudClearTimer) clearTimeout(hudClearTimer);
    set({ hud: null });
  },
}));
