import { create } from "zustand";

export interface HudState {
  id: number;
  title: string;
  subtitle: string;
  visible: boolean;
}

interface UiStore {
  chromeVisible: boolean;
  hoveringChrome: boolean;
  showRemaining: boolean;
  hud: HudState | null;
  setChromeVisible: (visible: boolean) => void;
  setHoveringChrome: (hovering: boolean) => void;
  toggleShowRemaining: () => void;
  showHud: (title: string, subtitle: string) => void;
  hideHud: () => void;
}

let hudCounter = 0;
let hudHideTimer: ReturnType<typeof setTimeout> | null = null;
let hudClearTimer: ReturnType<typeof setTimeout> | null = null;

export const useUiStore = create<UiStore>((set) => ({
  chromeVisible: false,
  hoveringChrome: false,
  showRemaining: false,
  hud: null,

  setChromeVisible: (visible) => set({ chromeVisible: visible }),
  setHoveringChrome: (hovering) => set({ hoveringChrome: hovering }),
  toggleShowRemaining: () => set((s) => ({ showRemaining: !s.showRemaining })),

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
