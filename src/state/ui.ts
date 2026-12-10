import { create } from "zustand";
import { openVideoDialog } from "../ipc/player";

export interface HudState {
  id: number;
  title: string;
  subtitle: string;
  /** 0 to 1; draws a bar. */
  progress?: number;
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
  /** `null` until first opened, so the lazy panel isn't fetched before then. */
  settingsOpen: boolean | null;
  /** `null` until first opened, like `settingsOpen`. */
  tracksOpen: boolean | null;
  /** Last failed Open attempt, shown on the welcome screen. */
  openError: string | null;
  setChromeVisible: (visible: boolean) => void;
  setHoveringChrome: (hovering: boolean) => void;
  toggleShowRemaining: () => void;
  cycleAspectRatio: () => AspectRatio;
  showHud: (title: string, subtitle: string, progress?: number) => void;
  hideHud: () => void;
  setSettingsOpen: (open: boolean) => void;
  setTracksOpen: (open: boolean) => void;
  openVideo: () => Promise<void>;
}

let hudCounter = 0;
let openInFlight = false;
let hudHideTimer: ReturnType<typeof setTimeout> | null = null;
let hudClearTimer: ReturnType<typeof setTimeout> | null = null;

export const useUiStore = create<UiStore>((set, get) => ({
  chromeVisible: false,
  hoveringChrome: false,
  showRemaining: false,
  aspectRatio: "auto",
  hud: null,
  settingsOpen: null,
  tracksOpen: null,
  openError: null,

  setChromeVisible: (visible) => set({ chromeVisible: visible }),
  setHoveringChrome: (hovering) => set({ hoveringChrome: hovering }),
  toggleShowRemaining: () => set((s) => ({ showRemaining: !s.showRemaining })),
  cycleAspectRatio: () => {
    const idx = ASPECT_RATIOS.indexOf(get().aspectRatio);
    const next = ASPECT_RATIOS[(idx + 1) % ASPECT_RATIOS.length] ?? "auto";
    set({ aspectRatio: next });
    return next;
  },

  showHud: (title, subtitle, progress) => {
    if (hudHideTimer) clearTimeout(hudHideTimer);
    if (hudClearTimer) clearTimeout(hudClearTimer);

    const id = ++hudCounter;
    set({ hud: { id, title, subtitle, progress, visible: true } });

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

  // The hidden bar may never get its mouseleave, so clear the hover here.
  setSettingsOpen: (open) =>
    set((s) => ({
      settingsOpen: open,
      tracksOpen: s.tracksOpen === null ? null : false,
      hoveringChrome: false,
    })),
  setTracksOpen: (open) => set({ tracksOpen: open }),

  openVideo: async () => {
    if (openInFlight) return;
    openInFlight = true;
    set({ openError: null });
    try {
      await openVideoDialog();
    } catch (err) {
      set({ openError: typeof err === "string" ? err : "Couldn't open that file" });
    } finally {
      openInFlight = false;
    }
  },
}));
