import { type PointerEvent, useEffect, useRef, useState } from "react";
import { closeThumbnails, getThumbnail } from "../ipc/playback";
import { seekAbsolute } from "../ipc/player";
import { chapterAt } from "../lib/chapters";
import { haptic } from "../lib/haptics";
import { formatTimePadded } from "../lib/time";
import { usePlayerStore } from "../state/player";
import { useUiStore } from "../state/ui";

/** The preview player is let go this long after the pointer leaves the bar. */
const PREVIEW_LINGER_MS = 15_000;
const PREVIEW_CACHE = 40;
/** Previews are this far apart at most 1/200 of the video. */
const PREVIEW_STEPS = 200;

const clamp01 = (v: number) => Math.min(1, Math.max(0, v));

/** Draws previews into a canvas: one at a time, always the latest one asked for. */
function usePreview() {
  const path = usePlayerStore((s) => s.path);
  const canvas = useRef<HTMLCanvasElement>(null);
  const [shown, setShown] = useState(false);
  const job = useRef({
    cache: new Map<number, ImageData>(),
    busy: false,
    wanted: -1,
    failed: false,
  });
  const linger = useRef<ReturnType<typeof setTimeout>>(undefined);

  // biome-ignore lint/correctness/useExhaustiveDependencies: a new video needs new previews
  useEffect(() => {
    job.current = { cache: new Map(), busy: false, wanted: -1, failed: false };
    setShown(false);
    return () => {
      clearTimeout(linger.current);
      void closeThumbnails().catch(() => {});
    };
  }, [path]);

  const draw = (image: ImageData) => {
    const el = canvas.current;
    if (!el) return;
    el.width = image.width;
    el.height = image.height;
    el.getContext("2d")?.putImageData(image, 0, 0);
    setShown(true);
  };

  const ask = (seconds: number, duration: number) => {
    clearTimeout(linger.current);
    const state = job.current;
    const step = Math.max(1, duration / PREVIEW_STEPS);
    state.wanted = Math.floor(seconds / step);
    const cached = state.cache.get(state.wanted);
    if (cached) return draw(cached);
    // A video that has no previews (audio, odd formats) won't grow any.
    if (state.busy || state.failed) return;
    state.busy = true;
    const slot = state.wanted;
    getThumbnail(slot * step)
      .then((image) => {
        if (state !== job.current) return;
        state.cache.set(slot, image);
        const oldest = state.cache.keys().next().value;
        if (state.cache.size > PREVIEW_CACHE && oldest !== undefined) state.cache.delete(oldest);
        draw(image);
        state.busy = false;
        if (state.wanted !== slot && state.wanted >= 0) ask(state.wanted * step, duration);
      })
      .catch(() => {
        state.busy = false;
        state.failed = true;
      });
  };

  const rest = () => {
    job.current.wanted = -1;
    clearTimeout(linger.current);
    linger.current = setTimeout(() => void closeThumbnails().catch(() => {}), PREVIEW_LINGER_MS);
  };

  return { canvas, shown, ask, rest };
}

/** Elapsed time, seek bar with chapters and previews, total time. */
export function SeekBar({ visible }: { visible: boolean }) {
  const timePos = usePlayerStore((s) => s.timePos);
  const lastTimeSyncMs = usePlayerStore((s) => s.lastTimeSyncMs);
  const duration = usePlayerStore((s) => s.duration);
  const paused = usePlayerStore((s) => s.paused);
  const speed = usePlayerStore((s) => s.speed);
  const chapters = usePlayerStore((s) => s.chapters);
  const [loopA, loopB] = usePlayerStore((s) => s.abLoop);
  const setLocalTimePos = usePlayerStore((s) => s.setLocalTimePos);
  const showRemaining = useUiStore((s) => s.showRemaining);
  const toggleShowRemaining = useUiStore((s) => s.toggleShowRemaining);

  const trackRef = useRef<HTMLDivElement>(null);
  const [displayTime, setDisplayTime] = useState(timePos);
  const [scrubbing, setScrubbing] = useState(false);
  const [hover, setHover] = useState<{ x: number; ratio: number; below: boolean } | null>(null);
  /** Where the last tap was felt, so each place taps once. */
  const lastPlace = useRef("");
  const preview = usePreview();

  // Smoothly interpolate the playhead between 10 Hz mpv ticks, only while playing and visible.
  useEffect(() => {
    if (scrubbing) return;
    setDisplayTime(timePos);
    if (paused || !visible || duration <= 0) return;

    let raf = 0;
    const tick = () => {
      const dt = ((performance.now() - lastTimeSyncMs) / 1000) * speed;
      setDisplayTime(Math.min(duration, Math.max(0, timePos + dt)));
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [timePos, lastTimeSyncMs, paused, visible, duration, scrubbing, speed]);

  const percent = (seconds: number) => `${clamp01(duration > 0 ? seconds / duration : 0) * 100}%`;
  const progress = percent(displayTime);

  const point = (e: PointerEvent<HTMLDivElement>) => {
    const rect = trackRef.current?.getBoundingClientRect();
    if (!rect || rect.width <= 0 || duration <= 0) return null;
    const ratio = clamp01((e.clientX - rect.left) / rect.width);
    setHover({
      x: Math.min(rect.width - 24, Math.max(24, ratio * rect.width)),
      ratio,
      // Near the window's top, previews go under the bar instead.
      below: rect.top < 300 && rect.top < window.innerHeight / 2,
    });
    return ratio * duration;
  };

  const scrubTo = (target: number) => {
    setDisplayTime(target);
    setLocalTimePos(target);
    void seekAbsolute(target).catch(() => {});
    const place =
      target <= 0 ? "start" : target >= duration ? "end" : `${chapterAt(chapters, target)}`;
    if (lastPlace.current && place !== lastPlace.current) haptic("snap");
    lastPlace.current = place;
  };

  const handlePointerMove = (e: PointerEvent<HTMLDivElement>) => {
    const target = point(e);
    if (target === null) return;
    preview.ask(target, duration);
    if (scrubbing) scrubTo(target);
  };

  const endScrub = () => {
    setScrubbing(false);
    lastPlace.current = "";
  };

  const hoverTime = hover ? hover.ratio * duration : 0;
  const chapter = hover ? chapters[chapterAt(chapters, hoverTime)]?.title : null;

  return (
    <div className="mt-1.5 flex items-center gap-2.5">
      <span className="min-w-[36px] text-right text-[11px] font-medium tabular-nums text-fg-muted">
        {formatTimePadded(displayTime)}
      </span>

      <div
        ref={trackRef}
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.currentTarget.setPointerCapture(e.pointerId);
          setScrubbing(true);
          const target = point(e);
          if (target !== null) scrubTo(target);
        }}
        onPointerMove={handlePointerMove}
        onPointerUp={endScrub}
        onPointerCancel={endScrub}
        onPointerLeave={() => {
          setHover(null);
          preview.rest();
        }}
        role="slider"
        tabIndex={0}
        aria-label="Seek"
        aria-valuemin={0}
        aria-valuemax={Math.round(duration)}
        aria-valuenow={Math.round(displayTime)}
        aria-valuetext={formatTimePadded(displayTime)}
        className="group relative flex h-5 flex-1 cursor-pointer touch-none items-center"
      >
        <div
          data-shown={hover !== null}
          className={`seek-preview pointer-events-none absolute flex -translate-x-1/2 flex-col items-center gap-1.5 ${
            hover?.below ? "top-[calc(100%+20px)]" : preview.shown ? "bottom-[78px]" : "bottom-5"
          }`}
          style={{ left: `${hover?.x ?? 0}px` }}
        >
          <canvas
            ref={preview.canvas}
            className={`max-w-40 rounded-[10px] shadow-[0_10px_28px_rgba(0,0,0,0.5)] ring-1 ring-fill-strong ${preview.shown ? "" : "hidden"}`}
          />
          <div className="flex max-w-60 gap-1.5 rounded-md bg-black/80 px-2 py-0.5 text-[11px] font-medium text-fg shadow-md">
            {chapter ? <span className="truncate text-control">{chapter}</span> : null}
            <span className="tabular-nums">{formatTimePadded(hoverTime)}</span>
          </div>
        </div>

        <div className="relative h-[4px] w-full overflow-hidden rounded-full bg-track transition-[height] duration-300 ease-[var(--ease-spring)] group-hover:h-[7px]">
          {hover ? (
            <div
              className="absolute inset-y-0 left-0 rounded-full bg-fill-strong"
              style={{ width: `${hover.ratio * 100}%` }}
            />
          ) : null}
          {loopA !== null ? (
            <div
              className="absolute inset-y-0 bg-track-fill"
              style={{
                left: percent(loopA),
                width: loopB === null ? "2px" : `calc(${percent(loopB)} - ${percent(loopA)})`,
              }}
            />
          ) : null}
          <div className="relative h-full rounded-full bg-track-fill" style={{ width: progress }} />
          {chapters.map((c) =>
            c.time > 0 ? (
              <div
                key={c.time}
                className="absolute inset-y-0 w-[2px] -translate-x-1/2 bg-bg/70"
                style={{ left: percent(c.time) }}
              />
            ) : null,
          )}
        </div>

        <div
          className={`pointer-events-none absolute top-1/2 h-[14px] w-[3px] -translate-x-1/2 -translate-y-1/2 rounded-full bg-knob transition-[scale] duration-300 ease-[var(--ease-spring)] ${
            scrubbing
              ? "scale-x-130 scale-y-130 shadow-[0_0_8px_rgba(255,255,255,0.4),0_1px_3px_rgba(0,0,0,0.55)]"
              : "shadow-[0_1px_3px_rgba(0,0,0,0.55)] group-hover:scale-y-115"
          }`}
          style={{ left: progress }}
        />
      </div>

      <button
        type="button"
        onClick={toggleShowRemaining}
        className="min-w-[36px] text-left text-[11px] font-medium tabular-nums text-fg-muted transition-colors hover:text-fg"
      >
        {showRemaining
          ? `-${formatTimePadded(Math.max(0, duration - displayTime))}`
          : formatTimePadded(duration)}
      </button>
    </div>
  );
}
