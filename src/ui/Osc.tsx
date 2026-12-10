import { ListVideo, PictureInPicture2, Settings } from "lucide-react";
import {
  type CSSProperties,
  lazy,
  type PointerEvent,
  Suspense,
  useEffect,
  useRef,
  useState,
} from "react";
import {
  seekAbsolute,
  seekRelative,
  setAspectRatio,
  setVolume,
  toggleMute,
  togglePause,
} from "../ipc/player";
import { scheduleGlassSync } from "../lib/glassRegistry";
import { formatTimePadded } from "../lib/time";
import { usePlayerStore } from "../state/player";
import { aspectRatioLabel, useUiStore } from "../state/ui";
import { Glass } from "./Glass";

const loadTracksMenu = () => import("./TracksMenu");
const TracksMenu = lazy(loadTracksMenu);

const CHROME_BTN =
  "inline-flex shrink-0 items-center justify-center rounded-md text-control transition-[color,background-color,transform] duration-150 ease-[var(--ease-snappy)] hover:bg-fill hover:text-control-hover active:bg-fill-strong active:scale-95";

function SpeakerGlyph({ muted, volume }: { muted: boolean; volume: number }) {
  const level = muted || volume <= 0 ? 0 : volume < 50 ? 1 : 2;
  return (
    <svg viewBox="0 0 24 24" className="size-[17px] fill-current" aria-hidden="true">
      <path d="M3 9.5v5a1 1 0 0 0 1 1h3.2l4.1 3.4a.8.8 0 0 0 1.3-.62V5.72a.8.8 0 0 0-1.3-.62L7.2 8.5H4a1 1 0 0 0-1 1Z" />
      {level >= 1 ? (
        <path
          d="M15.4 9.1a4.2 4.2 0 0 1 0 5.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
        />
      ) : null}
      {level >= 2 ? (
        <path
          d="M18.2 6.6a7.6 7.6 0 0 1 0 10.8"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
        />
      ) : null}
      {level === 0 ? (
        <path
          d="M16 9.5l5 5m0-5l-5 5"
          fill="none"
          stroke="currentColor"
          strokeWidth="2"
          strokeLinecap="round"
        />
      ) : null}
    </svg>
  );
}

function RewindGlyph() {
  return (
    <svg viewBox="0 0 28 24" className="size-[22px] fill-current" aria-hidden="true">
      <path d="M13.6 5.2a1 1 0 0 0-1.52-.85l-9.6 6.8a1 1 0 0 0 0 1.7l9.6 6.8a1 1 0 0 0 1.52-.85V5.2Z" />
      <path d="M25.6 5.2a1 1 0 0 0-1.52-.85l-9.6 6.8a1 1 0 0 0 0 1.7l9.6 6.8a1 1 0 0 0 1.52-.85V5.2Z" />
    </svg>
  );
}

function ForwardGlyph() {
  return (
    <svg viewBox="0 0 28 24" className="size-[22px] fill-current" aria-hidden="true">
      <path d="M2.4 5.2a1 1 0 0 1 1.52-.85l9.6 6.8a1 1 0 0 1 0 1.7l-9.6 6.8a1 1 0 0 1-1.52-.85V5.2Z" />
      <path d="M14.4 5.2a1 1 0 0 1 1.52-.85l9.6 6.8a1 1 0 0 1 0 1.7l-9.6 6.8a1 1 0 0 1-1.52-.85V5.2Z" />
    </svg>
  );
}

function PlayPauseGlyph({ paused }: { paused: boolean }) {
  if (paused) {
    return (
      <svg viewBox="0 0 28 28" className="size-[27px] fill-current" aria-hidden="true">
        <path
          transform="translate(-1 0)"
          d="M8.5 5.4a1.3 1.3 0 0 1 1.98-1.1l13.2 8.6a1.3 1.3 0 0 1 0 2.2l-13.2 8.6a1.3 1.3 0 0 1-1.98-1.1V5.4Z"
        />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 28 28" className="size-[27px] fill-current" aria-hidden="true">
      <rect x="6.5" y="4.5" width="5.5" height="19" rx="1.6" />
      <rect x="16" y="4.5" width="5.5" height="19" rx="1.6" />
    </svg>
  );
}

const SNAP_DISTANCE = 16;

export default function Osc() {
  const timePos = usePlayerStore((s) => s.timePos);
  const lastTimeSyncMs = usePlayerStore((s) => s.lastTimeSyncMs);
  const duration = usePlayerStore((s) => s.duration);
  const paused = usePlayerStore((s) => s.paused);
  const eof = usePlayerStore((s) => s.eof);
  const volume = usePlayerStore((s) => s.volume);
  const muted = usePlayerStore((s) => s.muted);
  const setLocalTimePos = usePlayerStore((s) => s.setLocalTimePos);
  const setLocalVolume = usePlayerStore((s) => s.setLocalVolume);

  // Settings can overlap the bar, and its controls would show through the glass.
  const visible = useUiStore((s) => s.chromeVisible && !s.settingsOpen);
  const showRemaining = useUiStore((s) => s.showRemaining);
  const toggleShowRemaining = useUiStore((s) => s.toggleShowRemaining);
  const aspectRatio = useUiStore((s) => s.aspectRatio);
  const cycleAspectRatio = useUiStore((s) => s.cycleAspectRatio);
  const setHovering = useUiStore((s) => s.setHoveringChrome);
  const showHud = useUiStore((s) => s.showHud);
  const setSettingsOpen = useUiStore((s) => s.setSettingsOpen);

  const tracksOpen = useUiStore((s) => s.tracksOpen);
  const setTracksOpen = useUiStore((s) => s.setTracksOpen);
  const tracksButton = (
    <button
      type="button"
      aria-label="Audio and subtitles"
      data-tracks=""
      className={`${CHROME_BTN} h-7 w-[28px] ${tracksOpen ? "bg-fill-strong text-control-hover" : ""}`}
      // Radix takes over once the menu is loaded; until then, load and open it.
      {...(tracksOpen === null && {
        onPointerEnter: () => void loadTracksMenu().catch(() => {}),
        onClick: () => setTracksOpen(true),
      })}
    >
      <ListVideo className="size-[16px]" strokeWidth={1.8} />
    </button>
  );

  const seekTrackRef = useRef<HTMLDivElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const drag = useRef<{ startX: number; startY: number; x: number; y: number; moved: boolean }>(
    null,
  );
  const movePanel = (x: number, y: number) => {
    const panel = panelRef.current;
    if (!panel) return;
    panel.style.setProperty("--osc-x", `${x}px`);
    panel.style.setProperty("--osc-y", `${y}px`);
    scheduleGlassSync();
  };

  const startMove = (e: PointerEvent<HTMLButtonElement>) => {
    if (e.button !== 0 || !e.isPrimary) return;
    const rect = panelRef.current?.getBoundingClientRect();
    if (!rect) return;
    e.currentTarget.setPointerCapture(e.pointerId);
    drag.current = {
      startX: e.clientX,
      startY: e.clientY,
      x: e.clientX - rect.left - rect.width / 2,
      y: e.clientY - rect.bottom,
      moved: false,
    };
  };

  const move = (e: PointerEvent<HTMLButtonElement>) => {
    const start = drag.current;
    if (!start || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
    if (!start.moved && Math.hypot(e.clientX - start.startX, e.clientY - start.startY) < 4) return;
    start.moved = true;
    const x = e.clientX - start.x - window.innerWidth / 2;
    const y = e.clientY - start.y - window.innerHeight + 24;
    movePanel(Math.abs(x) <= SNAP_DISTANCE ? 0 : x, Math.abs(y) <= SNAP_DISTANCE ? 0 : y);
  };

  const [displayTime, setDisplayTime] = useState(timePos);
  const [scrubbing, setScrubbing] = useState(false);
  const [hoverTime, setHoverTime] = useState<number | null>(null);
  const [hoverX, setHoverX] = useState(0);
  const [hoverRatio, setHoverRatio] = useState(0);

  // Smoothly interpolate playhead between 10 Hz mpv ticks ONLY while playing & visible.
  useEffect(() => {
    if (scrubbing) return;
    setDisplayTime(timePos);
    if (paused || !visible || duration <= 0) return;

    let raf = 0;
    const tick = () => {
      const dt = (performance.now() - lastTimeSyncMs) / 1000;
      setDisplayTime(Math.min(duration, Math.max(0, timePos + dt)));
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [timePos, lastTimeSyncMs, paused, visible, duration, scrubbing]);

  const progress = duration > 0 ? Math.min(1, Math.max(0, displayTime / duration)) : 0;
  const volValue = muted ? 0 : Math.round(Math.min(100, Math.max(0, volume)));

  const seekFromClientX = (clientX: number, commit: boolean) => {
    const el = seekTrackRef.current;
    if (!el || duration <= 0) return;
    const rect = el.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    const target = ratio * duration;
    setDisplayTime(target);
    setLocalTimePos(target);
    if (commit) {
      void seekAbsolute(target).catch(() => {});
    }
  };

  const handleSeekPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    setScrubbing(true);
    seekFromClientX(e.clientX, true);
  };

  const handleSeekPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const el = seekTrackRef.current;
    if (el && duration > 0) {
      const rect = el.getBoundingClientRect();
      const x = Math.min(rect.width, Math.max(0, e.clientX - rect.left));
      const ratio = rect.width > 0 ? x / rect.width : 0;
      setHoverX(Math.min(rect.width - 24, Math.max(24, x)));
      setHoverRatio(ratio);
      setHoverTime(ratio * duration);
    }
    if (scrubbing) {
      seekFromClientX(e.clientX, true);
    }
  };

  const handleSeekPointerUp = (e: PointerEvent<HTMLDivElement>) => {
    if (!scrubbing) return;
    e.currentTarget.releasePointerCapture(e.pointerId);
    setScrubbing(false);
  };

  const handleTogglePlay = async () => {
    try {
      const nextPaused = await togglePause();
      showHud(
        nextPaused ? "Pause" : eof ? "Replay" : "Resume",
        `${formatTimePadded(eof ? 0 : displayTime)} / ${formatTimePadded(duration)}`,
      );
    } catch {
      // Ignore outside Tauri.
    }
  };

  const handleJump = (delta: number) => {
    const target = Math.min(duration, Math.max(0, displayTime + delta));
    setLocalTimePos(target);
    void seekRelative(delta).catch(() => {});
    showHud(
      delta > 0 ? `+${delta}s` : `${delta}s`,
      `${formatTimePadded(target)} / ${formatTimePadded(duration)}`,
    );
  };

  const handleMute = async () => {
    try {
      const nextMuted = await toggleMute();
      showHud(nextMuted ? "Muted" : "Volume", nextMuted ? "0%" : `${Math.round(volume)}%`);
    } catch {
      // Ignore outside Tauri.
    }
  };

  const rightTimeText = showRemaining
    ? `-${formatTimePadded(Math.max(0, duration - displayTime))}`
    : formatTimePadded(duration);

  return (
    <div ref={panelRef} className="osc-panel pointer-events-none fixed bottom-6 left-1/2 z-20">
      <Glass
        glassId="osc"
        radius={15}
        visible={visible}
        onMouseEnter={() => setHovering(true)}
        onMouseLeave={() => {
          setHovering(false);
          setHoverTime(null);
        }}
        inert={!visible}
        className={`@container relative w-full px-3.5 pt-3.5 pb-2 transition-opacity duration-200 ease-[var(--ease-snappy)] @sm:px-4 ${
          visible ? "pointer-events-auto opacity-100" : "opacity-0"
        }`}
      >
        <button
          type="button"
          aria-label="Reset playback controls position"
          title="Drag to move controls. Click to reset."
          onPointerDown={startMove}
          onPointerMove={move}
          onMouseDown={(e) => e.preventDefault()}
          onKeyDown={(e) => {
            if (e.key === " ") e.stopPropagation();
          }}
          onClick={(e) => {
            if (e.detail === 0 || !drag.current?.moved) movePanel(0, 0);
          }}
          className="group absolute top-0 left-1/2 flex h-3.5 w-20 -translate-x-1/2 cursor-grab touch-none items-center justify-center rounded-md active:cursor-grabbing"
        >
          <span className="h-[3px] w-7 rounded-full bg-track group-hover:bg-track-fill group-focus-visible:bg-track-fill" />
        </button>
        {/* Top row: Volume | Transport | Utility */}
        <div className="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 @sm:gap-3">
          {/* Volume */}
          <div className="flex min-w-0 items-center gap-1.5">
            <button
              type="button"
              onClick={handleMute}
              aria-label={muted ? "Unmute" : "Mute"}
              className={`${CHROME_BTN} size-7`}
            >
              <SpeakerGlyph muted={muted} volume={volume} />
            </button>

            <input
              type="range"
              aria-label="Volume"
              min={0}
              max={100}
              step={1}
              value={volValue}
              onChange={(e) => {
                const next = Number(e.target.value);
                setLocalVolume(next);
                void setVolume(next).catch(() => {});
              }}
              className="rc-range h-5 w-full min-w-[44px] max-w-[84px] cursor-pointer"
              style={{ "--rc-range-progress": `${volValue}%` } as CSSProperties}
            />
          </div>

          {/* Center transport */}
          <div className="flex items-center gap-2 @sm:gap-4">
            <button
              type="button"
              onClick={() => handleJump(-10)}
              aria-label="Rewind 10 seconds"
              className={`${CHROME_BTN} size-8`}
            >
              <RewindGlyph />
            </button>
            <button
              type="button"
              onClick={handleTogglePlay}
              aria-label={eof ? "Replay" : paused ? "Play" : "Pause"}
              className={`${CHROME_BTN} size-9 rounded-lg`}
            >
              <PlayPauseGlyph paused={paused || eof} />
            </button>
            <button
              type="button"
              onClick={() => handleJump(10)}
              aria-label="Forward 10 seconds"
              className={`${CHROME_BTN} size-8`}
            >
              <ForwardGlyph />
            </button>
          </div>

          {/* Right utilities */}
          <div className="flex min-w-0 items-center justify-end gap-0.5">
            <button
              type="button"
              onClick={() => {
                const next = cycleAspectRatio();
                void setAspectRatio(next).catch(() => {});
                showHud("Aspect Ratio", aspectRatioLabel(next));
              }}
              aria-label={`Aspect ratio: ${aspectRatioLabel(aspectRatio)}`}
              title="Cycle aspect ratio (A)"
              className={`inline-flex h-6 shrink-0 items-center justify-center rounded-full px-2 text-[11px] font-medium tabular-nums whitespace-nowrap transition-[color,background-color,transform] duration-150 ease-[var(--ease-snappy)] hover:bg-fill-strong hover:text-control-hover active:scale-95 ${
                aspectRatio !== "auto"
                  ? "bg-fill-strong text-control-hover"
                  : "bg-fill-subtle text-control"
              }`}
            >
              {aspectRatioLabel(aspectRatio)}
            </button>
            <button
              type="button"
              onClick={() => showHud("Picture in Picture", "Coming soon")}
              aria-label="Picture in Picture"
              className={`${CHROME_BTN} h-7 w-[28px]`}
            >
              <PictureInPicture2 className="size-[16px]" strokeWidth={1.8} />
            </button>
            {tracksOpen === null ? (
              tracksButton
            ) : (
              <Suspense fallback={tracksButton}>
                <TracksMenu>{tracksButton}</TracksMenu>
              </Suspense>
            )}
            <button
              type="button"
              onClick={() => setSettingsOpen(true)}
              aria-label="Settings"
              className={`${CHROME_BTN} h-7 w-[28px]`}
            >
              <Settings className="size-[16px]" strokeWidth={1.8} />
            </button>
          </div>
        </div>

        {/* Bottom row: Elapsed | Seek bar | Total */}
        <div className="mt-1.5 flex items-center gap-2.5">
          <span className="min-w-[36px] text-right text-[11px] font-medium tabular-nums text-fg-muted">
            {formatTimePadded(displayTime)}
          </span>

          <div
            ref={seekTrackRef}
            onPointerDown={handleSeekPointerDown}
            onPointerMove={handleSeekPointerMove}
            onPointerUp={handleSeekPointerUp}
            onPointerLeave={() => setHoverTime(null)}
            role="slider"
            tabIndex={0}
            aria-label="Seek"
            aria-valuemin={0}
            aria-valuemax={Math.round(duration)}
            aria-valuenow={Math.round(displayTime)}
            className="group relative flex h-5 flex-1 cursor-pointer items-center touch-none"
          >
            {hoverTime !== null ? (
              <div
                className="pointer-events-none absolute -top-7 -translate-x-1/2 rounded-md bg-black/80 px-2 py-0.5 text-[11px] font-medium tabular-nums text-fg shadow-md"
                style={{ left: `${hoverX}px` }}
              >
                {formatTimePadded(hoverTime)}
              </div>
            ) : null}

            <div className="relative h-[4px] w-full overflow-hidden rounded-full bg-track transition-[height] duration-150 ease-[var(--ease-snappy)] group-hover:h-[6px]">
              {hoverTime !== null ? (
                <div
                  className="absolute inset-y-0 left-0 rounded-full bg-white/15"
                  style={{ width: `${hoverRatio * 100}%` }}
                />
              ) : null}
              <div
                className="relative h-full rounded-full bg-track-fill"
                style={{ width: `${progress * 100}%` }}
              />
            </div>

            <div
              className={`pointer-events-none absolute top-1/2 h-[14px] w-[3px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-knob transition-transform duration-150 ease-[var(--ease-snappy)] ${
                scrubbing
                  ? "scale-y-115 scale-x-110 shadow-[0_0_8px_rgba(255,255,255,0.4),0_1px_3px_rgba(0,0,0,0.55)]"
                  : "shadow-[0_1px_3px_rgba(0,0,0,0.55)] group-hover:scale-y-110"
              }`}
              style={{ left: `${progress * 100}%` }}
            />
          </div>

          <button
            type="button"
            onClick={toggleShowRemaining}
            className="min-w-[36px] text-left text-[11px] font-medium tabular-nums text-fg-muted transition-colors hover:text-fg"
          >
            {rightTimeText}
          </button>
        </div>
      </Glass>
    </div>
  );
}
