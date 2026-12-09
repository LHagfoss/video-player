import { Play } from "lucide-react";
import { useEffect, useState } from "react";
import { listenDragHover, startDragging, toggleFullscreen } from "../ipc/player";
import { useUiStore } from "../state/ui";
import { TopBar } from "./TopBar";

/** Empty-window screen: app mark, an Open button (Cmd+O) and a drop target. */
export function Welcome() {
  const [dragging, setDragging] = useState(false);
  const error = useUiStore((s) => s.openError);
  const openVideo = useUiStore((s) => s.openVideo);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    let cancelled = false;
    void listenDragHover(setDragging)
      .then((fn) => {
        if (cancelled) fn();
        else unlisten = fn;
      })
      .catch(() => {});
    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  return (
    <main
      onMouseDown={(e) => {
        if (e.button === 0 && e.detail === 1 && e.target === e.currentTarget) {
          void startDragging().catch(() => {});
        }
      }}
      onDoubleClick={(e) => {
        if (e.target === e.currentTarget) void toggleFullscreen().catch(() => {});
      }}
      className="relative flex h-full items-center justify-center bg-bg text-fg"
    >
      <TopBar />

      <div
        aria-hidden
        className={`pointer-events-none absolute inset-3 rounded-[18px] border border-dashed border-fill-strong bg-fill-subtle transition duration-300 ease-snappy ${
          dragging ? "" : "scale-[0.98] opacity-0"
        }`}
      />

      <div className="pointer-events-none relative flex animate-fade-up flex-col items-center">
        <div
          className={`grid size-16 place-items-center rounded-[20px] bg-fill ring-1 ring-fill-strong ring-inset transition duration-300 ease-snappy ${
            dragging ? "scale-110" : ""
          }`}
        >
          <Play className="ml-0.5 size-7 fill-fg" strokeWidth={1.5} />
        </div>

        <h1 className="mt-5 text-[22px] font-semibold tracking-[-0.02em]">
          {dragging ? "Drop to play" : "VidP"}
        </h1>
        <p className="mt-1 text-[13px] text-fg-muted">
          {dragging ? "Release to start watching" : "Open a video to start watching"}
        </p>

        <div
          className={`mt-7 flex flex-col items-center gap-3 transition duration-200 ease-snappy ${dragging ? "opacity-0" : ""}`}
        >
          <button
            type="button"
            onClick={() => void openVideo()}
            className="pointer-events-auto flex h-9 items-center gap-2.5 rounded-full bg-fg pr-2 pl-4 text-[13px] font-medium text-bg transition duration-200 ease-snappy hover:bg-control-hover active:scale-[0.97]"
          >
            Open Video…
            <kbd className="rounded-full bg-bg/10 px-2 py-0.5 font-sans text-[11px] text-bg/60">
              ⌘O
            </kbd>
          </button>
          <p className={`text-[12px] ${error ? "text-fg" : "text-fg-muted/70"}`}>
            {error ?? "or drop a file anywhere"}
          </p>
        </div>
      </div>
    </main>
  );
}
