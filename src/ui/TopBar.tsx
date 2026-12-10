import { startDragging, toggleFullscreen } from "../ipc/player";
import { usePlayerStore } from "../state/player";
import { useUiStore } from "../state/ui";

export function TopBar() {
  const hasFile = usePlayerStore((s) => s.hasFile);
  const filename = usePlayerStore((s) => s.filename);
  const chromeVisible = useUiStore((s) => s.chromeVisible);
  const setHovering = useUiStore((s) => s.setHoveringChrome);
  const visible = !hasFile || chromeVisible;

  return (
    <header
      role="toolbar"
      aria-label="Window title bar"
      onMouseEnter={() => setHovering(true)}
      onMouseLeave={() => setHovering(false)}
      onMouseDown={(e) => {
        if (e.button === 0 && e.detail === 1) {
          void startDragging().catch(() => {});
        }
      }}
      onDoubleClick={() => {
        void toggleFullscreen().catch(() => {});
      }}
      className={`fixed inset-x-0 top-0 z-20 flex h-10 items-center justify-center bg-gradient-to-b from-black/55 to-transparent px-24 transition-[opacity,translate] duration-300 ease-[var(--ease-snappy)] ${
        visible
          ? "pointer-events-auto opacity-100"
          : "pointer-events-none -translate-y-1.5 opacity-0"
      }`}
    >
      <span className="truncate text-[13px] font-medium tracking-[-0.01em] text-fg/88 drop-shadow-[0_1px_2px_rgba(0,0,0,0.65)]">
        {filename ?? "VidP"}
      </span>
    </header>
  );
}
