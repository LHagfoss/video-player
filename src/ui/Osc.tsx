import { ListVideo, PictureInPicture2, Settings } from "lucide-react";
import { type CSSProperties, lazy, type PointerEvent, Suspense, useEffect, useRef } from "react";
import { setVolume } from "../ipc/player";
import { changeSpeedHud, jump, miniPlayer, speedLabel } from "../lib/actions";
import { scheduleGlassSync } from "../lib/glassRegistry";
import { haptic } from "../lib/haptics";
import {
  installResumeHud,
  installShortcuts,
  mute,
  nextAspectRatio,
  playPause,
} from "../lib/shortcuts";
import { installSurface } from "../lib/surface";
import { usePlayerStore } from "../state/player";
import { aspectRatioLabel, useUiStore } from "../state/ui";
import { Glass } from "./Glass";
import { ForwardGlyph, PlayPauseGlyph, RewindGlyph, SpeakerGlyph } from "./glyphs";
import { SeekBar } from "./SeekBar";

const loadTracksMenu = () => import("./TracksMenu");
const TracksMenu = lazy(loadTracksMenu);

const CHROME_BTN =
  "inline-flex shrink-0 items-center justify-center rounded-md text-control springy hover:bg-fill hover:text-control-hover active:bg-fill-strong";

const SNAP_DISTANCE = 16;

export default function Osc() {
  const paused = usePlayerStore((s) => s.paused);
  const eof = usePlayerStore((s) => s.eof);
  const volume = usePlayerStore((s) => s.volume);
  const muted = usePlayerStore((s) => s.muted);
  const speed = usePlayerStore((s) => s.speed);
  const setLocalVolume = usePlayerStore((s) => s.setLocalVolume);

  // Settings can overlap the bar, and its controls would show through the glass.
  const visible = useUiStore((s) => s.chromeVisible && !s.settingsOpen);
  const aspectRatio = useUiStore((s) => s.aspectRatio);
  const setHovering = useUiStore((s) => s.setHoveringChrome);
  const setSettingsOpen = useUiStore((s) => s.setSettingsOpen);

  const tracksOpen = useUiStore((s) => s.tracksOpen);
  const setTracksOpen = useUiStore((s) => s.setTracksOpen);
  const tracksButton = (
    <button
      type="button"
      aria-label="Audio, subtitles and speed"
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

  const panelRef = useRef<HTMLDivElement>(null);
  const drag = useRef<{
    startX: number;
    startY: number;
    x: number;
    y: number;
    moved: boolean;
    snapX: boolean;
    snapY: boolean;
  }>(null);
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
      // Already there counts as snapped, so only arriving taps.
      snapX: true,
      snapY: true,
    };
  };

  const move = (e: PointerEvent<HTMLButtonElement>) => {
    const start = drag.current;
    if (!start || !e.currentTarget.hasPointerCapture(e.pointerId)) return;
    if (!start.moved && Math.hypot(e.clientX - start.startX, e.clientY - start.startY) < 4) return;
    start.moved = true;
    const x = e.clientX - start.x - window.innerWidth / 2;
    const y = e.clientY - start.y - window.innerHeight + 24;
    const snapX = Math.abs(x) <= SNAP_DISTANCE;
    const snapY = Math.abs(y) <= SNAP_DISTANCE;
    if ((snapX && !start.snapX) || (snapY && !start.snapY)) haptic("snap");
    start.snapX = snapX;
    start.snapY = snapY;
    movePanel(snapX ? 0 : x, snapY ? 0 : y);
  };

  const volValue = muted ? 0 : Math.round(Math.min(100, Math.max(0, volume)));

  // Here rather than in App: this chunk loads with the first video.
  useEffect(() => installShortcuts(), []);
  useEffect(() => installSurface(), []);
  useEffect(() => installResumeHud(), []);

  return (
    <div ref={panelRef} className="osc-panel pointer-events-none fixed bottom-6 left-1/2 z-20">
      <Glass
        glassId="osc"
        radius={15}
        visible={visible}
        onMouseEnter={() => setHovering(true)}
        onMouseLeave={() => setHovering(false)}
        inert={!visible}
        className={`@container relative w-full px-3.5 pt-3.5 pb-2 osc-glass @sm:px-4 ${
          visible ? "pointer-events-auto" : "osc-hidden"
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
              onClick={mute}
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
                if (next === 0 || next === 100) haptic("snap");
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
              onClick={() => jump(-10)}
              aria-label="Rewind 10 seconds"
              className={`${CHROME_BTN} nudge-left size-8`}
            >
              <RewindGlyph />
            </button>
            <button
              type="button"
              onClick={playPause}
              aria-label={eof ? "Replay" : paused ? "Play" : "Pause"}
              className={`${CHROME_BTN} size-9 rounded-lg`}
            >
              <PlayPauseGlyph paused={paused || eof} />
            </button>
            <button
              type="button"
              onClick={() => jump(10)}
              aria-label="Forward 10 seconds"
              className={`${CHROME_BTN} nudge-right size-8`}
            >
              <ForwardGlyph />
            </button>
          </div>

          {/* Right utilities */}
          <div className="flex min-w-0 items-center justify-end gap-0.5">
            {speed !== 1 ? (
              <button
                type="button"
                onClick={() => changeSpeedHud(1)}
                aria-label={`Speed ${speedLabel(speed)}, click for normal speed`}
                title="Back to normal speed"
                className="springy hidden h-6 shrink-0 animate-pop items-center rounded-full bg-fill-strong px-2 text-[11px] font-medium text-control-hover tabular-nums hover:bg-track @md:inline-flex"
              >
                {speedLabel(speed)}
              </button>
            ) : null}
            <button
              type="button"
              onClick={nextAspectRatio}
              aria-label={`Aspect ratio: ${aspectRatioLabel(aspectRatio)}`}
              title="Cycle aspect ratio (A)"
              className={`inline-flex h-6 shrink-0 items-center justify-center rounded-full px-2 text-[11px] font-medium tabular-nums whitespace-nowrap springy hover:bg-fill-strong hover:text-control-hover ${
                aspectRatio !== "auto"
                  ? "bg-fill-strong text-control-hover"
                  : "bg-fill-subtle text-control"
              }`}
            >
              {aspectRatioLabel(aspectRatio)}
            </button>
            <button
              type="button"
              onClick={miniPlayer}
              aria-label="Mini player"
              title="Mini player (I)"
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

        <SeekBar visible={visible} />
      </Glass>
    </div>
  );
}
