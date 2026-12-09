import { ListVideo, PictureInPicture2, Settings } from "lucide-react";
import { type PointerEvent, useEffect, useRef, useState } from "react";
import {
  seekAbsolute,
  seekRelative,
  setAspectRatio,
  setVolume,
  toggleMute,
  togglePause,
} from "../ipc/player";
import { formatTimePadded } from "../lib/time";
import { usePlayerStore } from "../state/player";
import { aspectRatioLabel, useUiStore } from "../state/ui";
import { Glass } from "./Glass";

function SpeakerGlyph({ muted, volume }: { muted: boolean; volume: number }) {
  const level = muted || volume <= 0 ? 0 : volume < 50 ? 1 : 2;
  return (
    <svg viewBox="0 0 24 24" className="size-[19px] fill-current" aria-hidden="true">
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
    <svg viewBox="0 0 28 24" className="size-[26px] fill-current" aria-hidden="true">
      <path d="M13.6 5.2a1 1 0 0 0-1.52-.85l-9.6 6.8a1 1 0 0 0 0 1.7l9.6 6.8a1 1 0 0 0 1.52-.85V5.2Z" />
      <path d="M25.6 5.2a1 1 0 0 0-1.52-.85l-9.6 6.8a1 1 0 0 0 0 1.7l9.6 6.8a1 1 0 0 0 1.52-.85V5.2Z" />
    </svg>
  );
}

function ForwardGlyph() {
  return (
    <svg viewBox="0 0 28 24" className="size-[26px] fill-current" aria-hidden="true">
      <path d="M2.4 5.2a1 1 0 0 1 1.52-.85l9.6 6.8a1 1 0 0 1 0 1.7l-9.6 6.8a1 1 0 0 1-1.52-.85V5.2Z" />
      <path d="M14.4 5.2a1 1 0 0 1 1.52-.85l9.6 6.8a1 1 0 0 1 0 1.7l-9.6 6.8a1 1 0 0 1-1.52-.85V5.2Z" />
    </svg>
  );
}

function PlayPauseGlyph({ paused }: { paused: boolean }) {
  if (paused) {
    return (
      <svg viewBox="0 0 28 28" className="size-[32px] fill-current" aria-hidden="true">
        <path d="M8.5 5.4a1.3 1.3 0 0 1 1.98-1.1l13.2 8.6a1.3 1.3 0 0 1 0 2.2l-13.2 8.6a1.3 1.3 0 0 1-1.98-1.1V5.4Z" />
      </svg>
    );
  }
  return (
    <svg viewBox="0 0 28 28" className="size-[32px] fill-current" aria-hidden="true">
      <rect x="6.5" y="4.5" width="5.5" height="19" rx="1.6" />
      <rect x="16" y="4.5" width="5.5" height="19" rx="1.6" />
    </svg>
  );
}

export function Osc() {
  const timePos = usePlayerStore((s) => s.timePos);
  const lastTimeSyncMs = usePlayerStore((s) => s.lastTimeSyncMs);
  const duration = usePlayerStore((s) => s.duration);
  const paused = usePlayerStore((s) => s.paused);
  const volume = usePlayerStore((s) => s.volume);
  const muted = usePlayerStore((s) => s.muted);
  const setLocalTimePos = usePlayerStore((s) => s.setLocalTimePos);
  const setLocalVolume = usePlayerStore((s) => s.setLocalVolume);

  const visible = useUiStore((s) => s.chromeVisible);
  const showRemaining = useUiStore((s) => s.showRemaining);
  const toggleShowRemaining = useUiStore((s) => s.toggleShowRemaining);
  const aspectRatio = useUiStore((s) => s.aspectRatio);
  const cycleAspectRatio = useUiStore((s) => s.cycleAspectRatio);
  const setHovering = useUiStore((s) => s.setHoveringChrome);
  const showHud = useUiStore((s) => s.showHud);

  const seekTrackRef = useRef<HTMLDivElement>(null);
  const volTrackRef = useRef<HTMLDivElement>(null);

  const [displayTime, setDisplayTime] = useState(timePos);
  const [scrubbing, setScrubbing] = useState(false);
  const [hoverTime, setHoverTime] = useState<number | null>(null);
  const [hoverX, setHoverX] = useState(0);
  const [hoverRatio, setHoverRatio] = useState(0);
  const [draggingVol, setDraggingVol] = useState(false);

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
  const volRatio = muted ? 0 : Math.min(1, Math.max(0, volume / 100));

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

  const updateVolumeFromClientX = (clientX: number) => {
    const el = volTrackRef.current;
    if (!el) return;
    const rect = el.getBoundingClientRect();
    const ratio = Math.min(1, Math.max(0, (clientX - rect.left) / rect.width));
    const next = Math.round(ratio * 100);
    setLocalVolume(next);
    void setVolume(next).catch(() => {});
  };

  const handleVolPointerDown = (e: PointerEvent<HTMLDivElement>) => {
    e.currentTarget.setPointerCapture(e.pointerId);
    setDraggingVol(true);
    updateVolumeFromClientX(e.clientX);
  };

  const handleVolPointerMove = (e: PointerEvent<HTMLDivElement>) => {
    if (draggingVol) {
      updateVolumeFromClientX(e.clientX);
    }
  };

  const handleVolPointerUp = (e: PointerEvent<HTMLDivElement>) => {
    if (!draggingVol) return;
    e.currentTarget.releasePointerCapture(e.pointerId);
    setDraggingVol(false);
  };

  const handleTogglePlay = async () => {
    try {
      const nextPaused = await togglePause();
      showHud(
        nextPaused ? "Pause" : "Resume",
        `${formatTimePadded(displayTime)} / ${formatTimePadded(duration)}`,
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
    <div
      className={`fixed inset-x-0 bottom-7 z-20 flex justify-center px-6 ${
        visible ? "pointer-events-auto" : "pointer-events-none"
      }`}
    >
      <Glass
        glassId="osc"
        radius={18}
        visible={visible}
        onMouseEnter={() => setHovering(true)}
        onMouseLeave={() => {
          setHovering(false);
          setHoverTime(null);
        }}
        className={`@container w-full max-w-[600px] px-4 pt-3.5 pb-3 transition-[opacity,transform] duration-200 ease-[cubic-bezier(0.16,1,0.3,1)] @sm:px-5 ${
          visible ? "translate-y-0 scale-100 opacity-100" : "translate-y-2 scale-[0.985] opacity-0"
        }`}
      >
        {/* Top row: Volume | Transport | Utility */}
        <div className="grid grid-cols-[minmax(0,1fr)_auto_minmax(0,1fr)] items-center gap-2 @sm:gap-4">
          {/* Volume */}
          <div className="flex min-w-0 items-center gap-2">
            <button
              type="button"
              onClick={handleMute}
              aria-label={muted ? "Unmute" : "Mute"}
              className="flex size-7 shrink-0 items-center justify-center rounded-lg text-control transition-[color,background-color,transform] duration-150 ease-out hover:bg-white/[0.08] hover:text-control-hover active:scale-90"
            >
              <SpeakerGlyph muted={muted} volume={volume} />
            </button>

            <div
              ref={volTrackRef}
              onPointerDown={handleVolPointerDown}
              onPointerMove={handleVolPointerMove}
              onPointerUp={handleVolPointerUp}
              role="slider"
              tabIndex={0}
              aria-label="Volume"
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round(volRatio * 100)}
              className="group relative flex h-6 w-full min-w-[44px] max-w-[104px] cursor-pointer items-center touch-none"
            >
              <div className="relative h-[5px] w-full overflow-hidden rounded-full bg-track transition-[height] duration-150 ease-out group-hover:h-[6px]">
                <div
                  className="h-full rounded-full bg-track-fill"
                  style={{ width: `${volRatio * 100}%` }}
                />
              </div>
              <div
                className={`pointer-events-none absolute top-1/2 h-[12px] w-[19px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-playhead shadow-[0_1px_4px_rgba(0,0,0,0.45),0_0_0_0.5px_rgba(255,255,255,0.2)] transition-transform duration-150 ease-out ${
                  draggingVol ? "scale-110" : "group-hover:scale-105"
                }`}
                style={{ left: `${volRatio * 100}%` }}
              />
            </div>
          </div>

          {/* Center transport */}
          <div className="flex items-center gap-3 @sm:gap-6">
            <button
              type="button"
              onClick={() => handleJump(-10)}
              aria-label="Rewind 10 seconds"
              className="flex size-9 items-center justify-center rounded-lg text-control transition-[color,background-color,transform] duration-150 ease-out hover:bg-white/[0.08] hover:text-control-hover active:scale-90"
            >
              <RewindGlyph />
            </button>
            <button
              type="button"
              onClick={handleTogglePlay}
              aria-label={paused ? "Play" : "Pause"}
              className="flex size-10 items-center justify-center rounded-xl text-control transition-[color,background-color,transform] duration-150 ease-out hover:bg-white/[0.08] hover:text-control-hover active:scale-90"
            >
              <PlayPauseGlyph paused={paused} />
            </button>
            <button
              type="button"
              onClick={() => handleJump(10)}
              aria-label="Forward 10 seconds"
              className="flex size-9 items-center justify-center rounded-lg text-control transition-[color,background-color,transform] duration-150 ease-out hover:bg-white/[0.08] hover:text-control-hover active:scale-90"
            >
              <ForwardGlyph />
            </button>
          </div>

          {/* Right utilities */}
          <div className="flex min-w-0 items-center justify-end gap-0.5 @sm:gap-1.5">
            <button
              type="button"
              onClick={() => {
                const next = cycleAspectRatio();
                void setAspectRatio(next).catch(() => {});
                showHud("Aspect Ratio", aspectRatioLabel(next));
              }}
              aria-label={`Aspect ratio: ${aspectRatioLabel(aspectRatio)}`}
              title="Cycle aspect ratio (A)"
              className={`flex h-6 shrink-0 items-center justify-center rounded-full px-2.5 text-[11px] font-medium tabular-nums tracking-[0.01em] transition-[color,background-color,transform] duration-150 ease-out hover:bg-white/[0.15] hover:text-control-hover active:scale-95 ${
                aspectRatio !== "auto"
                  ? "bg-white/[0.18] text-control-hover"
                  : "bg-white/[0.07] text-control"
              }`}
            >
              {aspectRatioLabel(aspectRatio)}
            </button>
            <button
              type="button"
              onClick={() => showHud("Picture in Picture", "Coming in M3")}
              aria-label="Picture in Picture"
              className="flex size-8 shrink-0 items-center justify-center rounded-lg text-control transition-[color,background-color,transform] duration-150 ease-out hover:bg-white/[0.08] hover:text-control-hover active:scale-90"
            >
              <PictureInPicture2 className="size-[18px]" strokeWidth={1.8} />
            </button>
            <button
              type="button"
              onClick={() => showHud("Tracks", "Audio & subtitles in M3")}
              aria-label="Tracks and subtitles"
              className="flex size-8 shrink-0 items-center justify-center rounded-lg text-control transition-[color,background-color,transform] duration-150 ease-out hover:bg-white/[0.08] hover:text-control-hover active:scale-90"
            >
              <ListVideo className="size-[18px]" strokeWidth={1.8} />
            </button>
            <button
              type="button"
              onClick={() => showHud("Settings", "Coming in M3")}
              aria-label="Settings"
              className="flex size-8 shrink-0 items-center justify-center rounded-lg text-control transition-[color,background-color,transform] duration-150 ease-out hover:bg-white/[0.08] hover:text-control-hover active:scale-90"
            >
              <Settings className="size-[18px]" strokeWidth={1.8} />
            </button>
          </div>
        </div>

        {/* Bottom row: Elapsed | Seek bar | Total */}
        <div className="mt-2.5 flex items-center gap-3">
          <span className="min-w-[40px] text-right text-[12px] font-medium tabular-nums text-fg-muted">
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
            className="group relative flex h-6 flex-1 cursor-pointer items-center touch-none"
          >
            {hoverTime !== null ? (
              <div
                className="pointer-events-none absolute -top-7 -translate-x-1/2 rounded-md border border-glass-border bg-black/80 px-2 py-0.5 text-[11px] font-medium tabular-nums text-fg shadow-md"
                style={{ left: `${hoverX}px` }}
              >
                {formatTimePadded(hoverTime)}
              </div>
            ) : null}

            <div className="relative h-[5px] w-full overflow-hidden rounded-full bg-track transition-[height] duration-150 ease-out group-hover:h-[7px]">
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
              className={`pointer-events-none absolute top-1/2 h-[17px] w-[3.5px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-playhead transition-transform duration-150 ease-out ${
                scrubbing
                  ? "scale-y-115 scale-x-110 shadow-[0_0_8px_rgba(255,255,255,0.4),0_1px_4px_rgba(0,0,0,0.55)]"
                  : "shadow-[0_1px_4px_rgba(0,0,0,0.55)] group-hover:scale-y-110"
              }`}
              style={{ left: `${progress * 100}%` }}
            />
          </div>

          <button
            type="button"
            onClick={toggleShowRemaining}
            className="min-w-[40px] text-left text-[12px] font-medium tabular-nums text-fg-muted transition-colors hover:text-fg"
          >
            {rightTimeText}
          </button>
        </div>
      </Glass>
    </div>
  );
}
