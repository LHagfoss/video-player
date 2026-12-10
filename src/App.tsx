import { lazy, Suspense, useCallback, useEffect, useRef, useState } from "react";
import {
  listenNotices,
  seekRelative,
  setAspectRatio,
  setChromeVisible as setNativeChromeVisible,
  setCursorVisible as setNativeCursorVisible,
  setVolume,
  startDragging,
  toggleFullscreen,
  toggleMute,
  togglePause,
} from "./ipc/player";
import { listenOpenSettings } from "./ipc/settings";
import { formatTimePadded } from "./lib/time";
import { initPlayerBridge, usePlayerStore } from "./state/player";
import { loadSettings, useSettingsStore } from "./state/settings";
import { aspectRatioLabel, useUiStore } from "./state/ui";
import { HudPill } from "./ui/HudPill";
import { TopBar } from "./ui/TopBar";
import { Welcome } from "./ui/Welcome";

const Osc = lazy(() => import("./ui/Osc"));
const SettingsPanel = lazy(() => import("./ui/SettingsPanel"));
const IDLE_HIDE_MS = 2000;

export function App() {
  const hasFile = usePlayerStore((s) => s.hasFile);
  const chromeVisible = useUiStore((s) => s.chromeVisible);
  const setChromeVisible = useUiStore((s) => s.setChromeVisible);
  const showHud = useUiStore((s) => s.showHud);

  const settingsOpen = useUiStore((s) => s.settingsOpen);
  const panelOpen = useUiStore((s) =>
    s.settingsOpen === null && s.tracksOpen === null ? null : !!(s.settingsOpen || s.tracksOpen),
  );

  const [pointerInside, setPointerInside] = useState(false);

  const idleTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const wheelAxisRef = useRef<{ axis: "x" | "y" | null; resetAt: number }>({
    axis: null,
    resetAt: 0,
  });
  const pendingSeekRef = useRef(0);
  const seekFlushTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  // Subscribe to Rust libmpv events once on mount.
  useEffect(() => {
    let cleanup: (() => void) | undefined;
    void initPlayerBridge().then((fn) => {
      cleanup = fn;
    });
    return () => cleanup?.();
  }, []);

  // Load saved settings, and open the panel from the app menu (Cmd+,).
  useEffect(() => {
    loadSettings();
    const unlisten = listenOpenSettings(() => useUiStore.getState().setSettingsOpen(true));
    unlisten.catch(() => {});
    return () => void unlisten.then((fn) => fn()).catch(() => {});
  }, []);

  // Keep native traffic lights in sync with chrome visibility.
  useEffect(() => {
    const showNativeChrome = !hasFile || chromeVisible;
    void setNativeChromeVisible(showNativeChrome).catch(() => {});
  }, [hasFile, chromeVisible]);

  // Only hide the cursor when the pointer is actually inside this window and chrome is hidden.
  useEffect(() => {
    const showCursor = !hasFile || chromeVisible || !pointerInside;
    void setNativeCursorVisible(showCursor).catch(() => {});
  }, [hasFile, chromeVisible, pointerInside]);

  // Clear pointerInside if the window loses focus so the cursor never hides in another app.
  useEffect(() => {
    const onBlur = () => setPointerInside(false);
    window.addEventListener("blur", onBlur);
    return () => window.removeEventListener("blur", onBlur);
  }, []);

  const scheduleIdleHide = useCallback(() => {
    if (idleTimerRef.current) clearTimeout(idleTimerRef.current);
    idleTimerRef.current = setTimeout(() => {
      const { hoveringChrome, settingsOpen, tracksOpen } = useUiStore.getState();
      if (!hoveringChrome && !settingsOpen && !tracksOpen && usePlayerStore.getState().hasFile) {
        useUiStore.getState().setChromeVisible(false);
      }
    }, IDLE_HIDE_MS);
  }, []);

  const revealChrome = useCallback(() => {
    if (!usePlayerStore.getState().hasFile) return;
    if (!useUiStore.getState().chromeVisible) {
      setChromeVisible(true);
    }
    scheduleIdleHide();
  }, [scheduleIdleHide, setChromeVisible]);

  // Controls stay up while a panel is open and go back to idling after.
  useEffect(() => {
    if (panelOpen !== null) revealChrome();
  }, [panelOpen, revealChrome]);

  // Messages from Rust; without a video there is no HUD, so the welcome screen shows them.
  useEffect(() => {
    const unlisten = listenNotices(({ title, detail }) => {
      if (usePlayerStore.getState().hasFile) showHud(title, detail);
      else useUiStore.setState({ openError: title });
    });
    unlisten.catch(() => {});
    return () => void unlisten.then((fn) => fn()).catch(() => {});
  }, [showHud]);

  // Keyboard shortcuts.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return;
      const player = usePlayerStore.getState();
      if (!player.hasFile) return;

      switch (e.key) {
        case " ": {
          e.preventDefault();
          if (e.repeat) break;
          void togglePause()
            .then((nextPaused) => {
              showHud(
                nextPaused ? "Pause" : player.eof ? "Replay" : "Resume",
                `${formatTimePadded(player.eof ? 0 : player.timePos)} / ${formatTimePadded(player.duration)}`,
              );
            })
            .catch(() => {});
          break;
        }
        case "ArrowLeft":
        case "ArrowRight": {
          e.preventDefault();
          const base = useSettingsStore.getState().seek_step;
          const step = (e.shiftKey ? base * 3 : base) * (e.key === "ArrowRight" ? 1 : -1);
          const target = Math.min(player.duration, Math.max(0, player.timePos + step));
          player.setLocalTimePos(target);
          void seekRelative(step).catch(() => {});
          showHud(
            step > 0 ? `+${step}s` : `${step}s`,
            `${formatTimePadded(target)} / ${formatTimePadded(player.duration)}`,
          );
          break;
        }
        case "ArrowUp":
        case "ArrowDown": {
          e.preventDefault();
          const delta = e.key === "ArrowUp" ? 5 : -5;
          const next = Math.min(150, Math.max(0, Math.round(player.volume + delta)));
          player.setLocalVolume(next);
          void setVolume(next).catch(() => {});
          showHud("Volume", `${next}%`);
          break;
        }
        case "f":
        case "F": {
          e.preventDefault();
          void toggleFullscreen().catch(() => {});
          break;
        }
        case "m":
        case "M": {
          e.preventDefault();
          void toggleMute()
            .then((nextMuted) => {
              showHud(
                nextMuted ? "Muted" : "Volume",
                nextMuted ? "0%" : `${Math.round(player.volume)}%`,
              );
            })
            .catch(() => {});
          break;
        }
        case "a":
        case "A": {
          e.preventDefault();
          const next = useUiStore.getState().cycleAspectRatio();
          void setAspectRatio(next).catch(() => {});
          showHud("Aspect Ratio", aspectRatioLabel(next));
          break;
        }
      }
    };

    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [showHud]);

  // Trackpad two-finger scroll with momentum: horizontal = seek, vertical = volume.
  const handleWheel = (e: React.WheelEvent<HTMLElement>) => {
    const player = usePlayerStore.getState();
    if (!player.hasFile) return;
    const { scroll_seek, scroll_volume, scroll_speed } = useSettingsStore.getState();

    const now = performance.now();
    if (now > wheelAxisRef.current.resetAt) {
      wheelAxisRef.current.axis = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? "x" : "y";
    }
    wheelAxisRef.current.resetAt = now + 180;

    if (wheelAxisRef.current.axis === "x") {
      if (!scroll_seek || Math.abs(e.deltaX) < 0.5) return;
      const deltaSec = e.deltaX * 0.08 * scroll_speed;
      pendingSeekRef.current += deltaSec;

      const target = Math.min(
        player.duration,
        Math.max(0, player.timePos + pendingSeekRef.current),
      );
      showHud("Seek", `${formatTimePadded(target)} / ${formatTimePadded(player.duration)}`);

      if (!seekFlushTimerRef.current) {
        seekFlushTimerRef.current = setTimeout(() => {
          seekFlushTimerRef.current = null;
          const amount = pendingSeekRef.current;
          pendingSeekRef.current = 0;
          if (Math.abs(amount) > 0.01) {
            void seekRelative(amount).catch(() => {});
          }
        }, 32);
      }
    } else if (scroll_volume && Math.abs(e.deltaY) >= 0.5) {
      const next = Math.min(150, Math.max(0, player.volume - e.deltaY * 0.25 * scroll_speed));
      player.setLocalVolume(next);
      void setVolume(next).catch(() => {});
      showHud("Volume", `${Math.round(next)}%`);
    }
  };

  const handleSurfaceMouseDown = (e: React.MouseEvent<HTMLElement>) => {
    if (e.button === 0 && e.detail === 1 && e.target === e.currentTarget) {
      void startDragging().catch(() => {});
    }
  };

  const settingsPanel =
    settingsOpen === null ? null : (
      <Suspense>
        <SettingsPanel />
      </Suspense>
    );

  if (!hasFile) {
    return (
      <>
        <Welcome />
        {settingsPanel}
      </>
    );
  }

  return (
    <main
      onPointerEnter={() => {
        setPointerInside(true);
        revealChrome();
      }}
      onPointerMove={() => {
        setPointerInside(true);
        revealChrome();
      }}
      onPointerLeave={() => {
        setPointerInside(false);
        if (idleTimerRef.current) clearTimeout(idleTimerRef.current);
        if (!panelOpen) setChromeVisible(false);
      }}
      onMouseDown={handleSurfaceMouseDown}
      onDoubleClick={(e) => {
        if (e.target === e.currentTarget) {
          void toggleFullscreen().catch(() => {});
        }
      }}
      onWheel={handleWheel}
      className="relative h-full w-full overflow-hidden bg-transparent text-fg"
    >
      <TopBar />
      <HudPill />
      <Suspense>
        <Osc />
      </Suspense>
      {settingsPanel}
    </main>
  );
}
