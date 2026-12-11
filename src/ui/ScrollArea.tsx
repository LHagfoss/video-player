import { type PointerEvent, type ReactNode, useEffect, useRef } from "react";

const MIN_THUMB = 28;
const INSET = 8;
/** How long the thumb stays after the last scroll. */
const LINGER_MS = 900;

/** Scrolls with soft edges and a floating thumb that grows when pointed at. */
export function ScrollArea({ children }: { children: ReactNode }) {
  const view = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const thumb = useRef<HTMLDivElement>(null);
  const linger = useRef<ReturnType<typeof setTimeout>>(undefined);
  const grab = useRef<{ y: number; top: number } | null>(null);

  const measure = () => {
    const el = view.current;
    if (!el) return null;
    const room = el.scrollHeight - el.clientHeight;
    const track = el.clientHeight - INSET * 2;
    const size = Math.max(MIN_THUMB, (track * el.clientHeight) / el.scrollHeight);
    return { el, room, size, travel: track - size };
  };

  const sync = () => {
    const m = measure();
    if (!m || !thumb.current) return;
    const { el, room, size, travel } = m;
    const top = Math.min(room, Math.max(0, el.scrollTop));
    el.style.setProperty("--fade-top", `${Math.min(18, top)}px`);
    el.style.setProperty("--fade-bottom", `${Math.min(18, Math.max(0, room - top))}px`);
    const bar = thumb.current;
    bar.hidden = room < 1 || travel <= 0;
    bar.style.height = `${size}px`;
    bar.style.transform = `translateY(${INSET + (room > 0 ? top / room : 0) * travel}px)`;
  };

  const onScroll = () => {
    sync();
    const bar = thumb.current;
    if (!bar) return;
    bar.dataset.scrolling = "";
    clearTimeout(linger.current);
    linger.current = setTimeout(() => delete bar.dataset.scrolling, LINGER_MS);
  };

  // biome-ignore lint/correctness/useExhaustiveDependencies: reads only refs
  useEffect(() => {
    const observer = new ResizeObserver(sync);
    for (const el of [view.current, content.current]) if (el) observer.observe(el);
    return () => {
      observer.disconnect();
      clearTimeout(linger.current);
    };
  }, []);

  const onMove = (e: PointerEvent) => {
    const m = measure();
    if (!m || !grab.current) return;
    m.el.scrollTop = grab.current.top + ((e.clientY - grab.current.y) / m.travel) * m.room;
  };
  const release = () => {
    grab.current = null;
    if (thumb.current) delete thumb.current.dataset.grabbed;
  };

  return (
    <div className="scroll-area relative h-full min-h-0">
      <div
        ref={view}
        onScroll={onScroll}
        tabIndex={-1}
        className="scroll-view h-full overflow-y-auto overscroll-contain outline-none"
      >
        <div ref={content}>{children}</div>
      </div>
      <div
        ref={thumb}
        hidden
        aria-hidden
        className="scroll-thumb"
        onPointerDown={(e) => {
          if (e.button !== 0) return;
          e.preventDefault();
          e.currentTarget.setPointerCapture(e.pointerId);
          e.currentTarget.dataset.grabbed = "";
          grab.current = { y: e.clientY, top: view.current?.scrollTop ?? 0 };
        }}
        onPointerMove={onMove}
        onPointerUp={release}
        onPointerCancel={release}
      />
    </div>
  );
}
