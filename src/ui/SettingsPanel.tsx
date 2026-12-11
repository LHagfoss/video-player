import { getVersion } from "@tauri-apps/api/app";
import { Captions, Hand, Keyboard, type LucideIcon, Settings2, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useRef, useState } from "react";
import { useUiStore } from "../state/ui";
import { Glass } from "./Glass";
import { ScrollArea } from "./ScrollArea";
import { EASE, STEP_BTN } from "./Stepper";
import { General, Shortcuts, Subtitles, Trackpad } from "./settingsPanes";

const PANES: {
  title: string;
  icon: LucideIcon;
  Pane: (p: { open: boolean }) => React.ReactNode;
}[] = [
  { title: "General", icon: Settings2, Pane: General },
  { title: "Trackpad", icon: Hand, Pane: Trackpad },
  { title: "Subtitles", icon: Captions, Pane: Subtitles },
  { title: "Shortcuts", icon: Keyboard, Pane: Shortcuts },
];

/** Settings over the video. Every change applies and saves at once. */
export default function SettingsPanel() {
  const open = useUiStore((s) => s.settingsOpen === true);
  const setOpen = useUiStore((s) => s.setSettingsOpen);
  const [index, setIndex] = useState(0);
  const [version, setVersion] = useState("");
  const ref = useRef<HTMLDivElement>(null);
  const tabs = useRef<HTMLDivElement>(null);

  useEffect(() => {
    getVersion().then(setVersion, () => {});
  }, []);

  useEffect(() => {
    if (!open) return;
    ref.current?.focus();
    const onKeyDown = (e: globalThis.KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      setOpen(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, setOpen]);

  const onTabKey = (e: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key];
    if (!step) return;
    e.preventDefault();
    const next = (index + step + PANES.length) % PANES.length;
    setIndex(next);
    tabs.current?.querySelectorAll<HTMLElement>("[role=tab]")[next]?.focus();
  };

  const { title, Pane } = PANES[index] ?? { title: "General", Pane: General };

  return (
    <>
      {/* Clicking next to the panel closes it. */}
      <div
        aria-hidden
        onMouseDown={() => setOpen(false)}
        onWheel={(e) => e.stopPropagation()}
        className={`fixed inset-x-0 top-10 bottom-0 z-20 ${open ? "" : "hidden"}`}
      />
      <Glass
        glassId="settings"
        radius={20}
        visible={open}
        inert={!open}
        role="dialog"
        aria-label="Settings"
        onWheel={(e) => e.stopPropagation()}
        // Keep typing in here away from the player shortcuts.
        onKeyDown={(e) => {
          if (e.key !== "Escape") e.stopPropagation();
        }}
        className={`settings-panel @container fixed inset-0 z-30 m-auto settings-glass ${
          open ? "" : "settings-hidden pointer-events-none"
        }`}
      >
        <div ref={ref} tabIndex={-1} className="flex h-full outline-none">
          <nav className="flex w-[52px] shrink-0 flex-col border-fill-subtle border-r p-2 @lg:w-44">
            <div
              ref={tabs}
              role="tablist"
              aria-label="Settings"
              aria-orientation="vertical"
              onKeyDown={onTabKey}
              className="relative"
            >
              <span
                aria-hidden
                className={`absolute inset-x-0 top-0 h-9 rounded-[10px] bg-fill-strong ${EASE}`}
                style={{ translate: `0 ${index * 36}px` }}
              />
              {PANES.map(({ title, icon: Icon }, i) => (
                <button
                  key={title}
                  type="button"
                  role="tab"
                  aria-label={title}
                  aria-selected={i === index}
                  aria-controls="settings-pane"
                  tabIndex={i === index ? 0 : -1}
                  onClick={() => setIndex(i)}
                  className={`relative flex h-9 w-full items-center gap-2.5 rounded-[10px] px-2.5 text-[13px] transition-colors duration-150 hover:text-control-hover ${
                    i === index ? "font-medium text-control-hover" : "text-control"
                  }`}
                >
                  <Icon className="size-4 shrink-0" strokeWidth={1.8} />
                  <span className="hidden @lg:inline">{title}</span>
                </button>
              ))}
            </div>
            <p className="mt-auto hidden px-2.5 pb-1 text-[11px] text-control tabular-nums @lg:block">
              VidP {version}
            </p>
          </nav>

          <div className="flex min-w-0 flex-1 flex-col">
            <header className="flex h-12 shrink-0 items-center justify-between pr-3 pl-7">
              <h2 className="text-[15px] font-semibold tracking-[-0.01em] text-control-hover">
                {title}
              </h2>
              <button
                type="button"
                aria-label="Close settings"
                onClick={() => setOpen(false)}
                className={STEP_BTN}
              >
                <X className="size-3.5" strokeWidth={2} />
              </button>
            </header>
            <div id="settings-pane" role="tabpanel" aria-label={title} className="min-h-0 flex-1">
              {/* A new pane starts at the top. */}
              <ScrollArea key={title}>
                <div className="animate-fade-up px-4 pb-4">
                  <Pane open={open} />
                </div>
              </ScrollArea>
            </div>
          </div>
        </div>
      </Glass>
    </>
  );
}
