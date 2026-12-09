import { Film } from "lucide-react";
import { useCallback, useEffect, useRef, useState } from "react";
import {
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
import { formatTimePadded } from "./lib/time";
import { initPlayerBridge, usePlayerStore } from "./state/player";
import { aspectRatioLabel, useUiStore } from "./state/ui";
import { HudPill } from "./ui/HudPill";
import { Osc } from "./ui/Osc";
import { TopBar } from "./ui/TopBar";

const IDLE_HIDE_MS = 2000;

export function App() {
  const hasFile = usePlayerStore((s) => s.hasFile);
  const chromeVisible = useUiStore((s) => s.chromeVisible);
  const setChromeVisible = useUiStore((s) => s.setChromeVisible);
  const showHud = useUiStore((s) => s.showHud);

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
      const { hoveringChrome } = useUiStore.getState();
      if (!hoveringChrome && usePlayerStore.getState().hasFile) {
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

  // Keyboard shortcuts.
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.metaKey || e.ctrlKey || e.altKey) return;
      const player = usePlayerStore.getState();
      if (!player.hasFile) return;

      switch (e.key) {
        case " ": {
          e.preventDefault();
          void togglePause()
            .then((nextPaused) => {
              showHud(
                nextPaused ? "Pause" : "Resume",
                `${formatTimePadded(player.timePos)} / ${formatTimePadded(player.duration)}`,
              );
            })
            .catch(() => {});
          break;
        }
        case "ArrowLeft":
        case "ArrowRight": {
          e.preventDefault();
          const step = (e.shiftKey ? 15 : 5) * (e.key === "ArrowRight" ? 1 : -1);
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

    const now = performance.now();
    if (now > wheelAxisRef.current.resetAt) {
      wheelAxisRef.current.axis = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? "x" : "y";
    }
    wheelAxisRef.current.resetAt = now + 180;

    if (wheelAxisRef.current.axis === "x") {
      if (Math.abs(e.deltaX) < 0.5) return;
      const deltaSec = e.deltaX * 0.08;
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
    } else if (Math.abs(e.deltaY) >= 0.5) {
      const next = Math.min(150, Math.max(0, player.volume - e.deltaY * 0.25));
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

  if (!hasFile) {
    return (
      <main
        onMouseDown={handleSurfaceMouseDown}
        onDoubleClick={(e) => {
          if (e.target === e.currentTarget) {
            void toggleFullscreen().catch(() => {});
          }
        }}
        className="relative flex h-full items-center justify-center bg-bg text-fg"
      >
        <TopBar />
        <div className="pointer-events-none animate-fade-up flex flex-col items-center gap-3 text-fg-muted">
          <Film className="size-10" strokeWidth={1.5} />
          <p className="text-sm">Drop a video to play</p>
        </div>
      </main>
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
        setChromeVisible(false);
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
      <Osc />
    </main>
  );
}
