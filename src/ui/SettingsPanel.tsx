import { X } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { isDefaultPlayer, makeDefaultPlayer, setSubDelay } from "../ipc/settings";
import { usePlayerStore } from "../state/player";
import { useSettingsStore } from "../state/settings";
import { useUiStore } from "../state/ui";
import { Glass } from "./Glass";
import { EASE, STEP_BTN, Stepper, type StepperProps, signedSeconds } from "./Stepper";

const SEEK_STEPS = [5, 10, 15, 30];

/** Runs in `src/lib/shortcuts.ts`. */
const SHORTCUTS: [string, string[]][] = [
  ["Slower, faster, normal speed", ["−", "+", "⌫"]],
  ["Previous or next video", ["P", "N"]],
  ["Previous or next chapter", ["⇞", "⇟"]],
  ["Step one frame", [",", "."]],
  ["Loop a part (A–B)", ["L"]],
  ["Repeat the video", ["R"]],
  ["Screenshot", ["S"]],
  ["Mini player", ["I"]],
  ["Always on top", ["T"]],
];

const percent = (v: number) => `${Math.round(v * 100)}%`;

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="mt-3">
      <h3 className="mb-1.5 px-1 text-[11px] font-medium text-control">{title}</h3>
      <div className="rounded-[11px] bg-fill-subtle px-3 py-1">{children}</div>
    </section>
  );
}

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div className="flex min-h-9 items-center justify-between gap-3 text-[13px] text-control-hover">
      <span>{label}</span>
      {children}
    </div>
  );
}

function SwitchRow(props: { label: string; on: boolean; onChange: (on: boolean) => void }) {
  const { label, on, onChange } = props;
  return (
    <Row label={label}>
      <button
        type="button"
        role="switch"
        aria-label={label}
        aria-checked={on}
        onClick={() => onChange(!on)}
        className={`h-5 w-[34px] shrink-0 rounded-full p-0.5 ${EASE} ${on ? "bg-track-fill" : "bg-track"}`}
      >
        <span
          className={`block size-4 rounded-full bg-knob shadow-[var(--shadow-knob)] ${EASE} ${on ? "translate-x-3.5" : ""}`}
        />
      </button>
    </Row>
  );
}

function StepperRow(props: StepperProps) {
  return (
    <Row label={props.label}>
      <Stepper {...props} />
    </Row>
  );
}

function DefaultPlayerRow({ open }: { open: boolean }) {
  const [isDefault, setIsDefault] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    setError(null);
    isDefaultPlayer().then(setIsDefault, () => {});
  }, [open]);

  const handleClick = async () => {
    setError(null);
    try {
      await makeDefaultPlayer();
      setIsDefault(await isDefaultPlayer());
    } catch (err) {
      setError(String(err));
    }
  };

  return (
    <>
      <Row label="Open videos with VidP">
        <button
          type="button"
          disabled={isDefault}
          onClick={handleClick}
          className={`h-6 shrink-0 rounded-full px-2.5 text-[12px] font-medium ${EASE} enabled:bg-fill-strong enabled:hover:bg-track enabled:active:scale-95 disabled:px-0 disabled:text-control`}
        >
          {isDefault ? "Default player" : "Make default"}
        </button>
      </Row>
      {error ? <p className="pb-2 text-[11px] text-control">{error}</p> : null}
    </>
  );
}

/** Settings over the video. Every change applies and saves at once. */
export default function SettingsPanel() {
  const open = useUiStore((s) => s.settingsOpen === true);
  const setOpen = useUiStore((s) => s.setSettingsOpen);
  const hasFile = usePlayerStore((s) => s.hasFile);
  const subDelay = usePlayerStore((s) => s.subDelay);
  const settings = useSettingsStore();
  const { update } = settings;
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    ref.current?.focus();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      setOpen(false);
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, setOpen]);

  return (
    <Glass
      glassId="settings"
      radius={18}
      visible={open}
      inert={!open}
      role="dialog"
      aria-label="Settings"
      onWheel={(e) => e.stopPropagation()}
      // Keep typing in here away from the player shortcuts.
      onKeyDown={(e) => {
        if (e.key !== "Escape") e.stopPropagation();
      }}
      className={`fixed top-12 right-4 z-30 w-[312px] settings-glass ${
        open ? "" : "settings-hidden pointer-events-none"
      } ${hasFile ? "" : "ring-1 ring-fill-strong ring-inset"}`}
    >
      <div
        ref={ref}
        tabIndex={-1}
        className="max-h-[calc(100vh-64px)] overflow-y-auto overscroll-contain p-3 outline-none"
      >
        <header className="flex items-center justify-between pl-1">
          <h2 className="text-[15px] font-semibold tracking-[-0.01em] text-control-hover">
            Settings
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

        <Section title="Trackpad">
          <SwitchRow
            label="Swipe sideways to seek"
            on={settings.scroll_seek}
            onChange={(scroll_seek) => update({ scroll_seek })}
          />
          <SwitchRow
            label="Swipe up or down for volume"
            on={settings.scroll_volume}
            onChange={(scroll_volume) => update({ scroll_volume })}
          />
          <StepperRow
            label="Swipe speed"
            value={settings.scroll_speed}
            min={0.25}
            max={3}
            step={0.25}
            format={percent}
            onChange={(scroll_speed) => update({ scroll_speed })}
          />
        </Section>

        <Section title="Feedback">
          <SwitchRow
            label="Trackpad taps on controls"
            on={settings.haptics}
            onChange={(haptics) => update({ haptics })}
          />
        </Section>

        <Section title="Keyboard">
          <Row label="Arrow keys skip">
            <div className="flex rounded-full bg-fill-subtle p-0.5">
              {SEEK_STEPS.map((sec) => (
                <button
                  key={sec}
                  type="button"
                  aria-label={`${sec} seconds`}
                  aria-pressed={settings.seek_step === sec}
                  onClick={() => update({ seek_step: sec })}
                  className={`h-6 min-w-8 rounded-full px-1.5 text-[12px] tabular-nums ${EASE} active:scale-95 ${
                    settings.seek_step === sec
                      ? "bg-fill-strong"
                      : "text-control hover:text-control-hover"
                  }`}
                >
                  {sec}s
                </button>
              ))}
            </div>
          </Row>
          {SHORTCUTS.map(([label, keys]) => (
            <Row key={label} label={label}>
              <span className="flex gap-1">
                {keys.map((key) => (
                  <kbd
                    key={key}
                    className="grid h-5 min-w-5 place-items-center rounded-[5px] bg-fill px-1.5 font-sans text-[11px] text-control"
                  >
                    {key}
                  </kbd>
                ))}
              </span>
            </Row>
          ))}
        </Section>

        <Section title="Subtitles">
          <StepperRow
            label="Size"
            value={settings.sub_scale}
            min={0.5}
            max={3}
            step={0.1}
            format={percent}
            onChange={(sub_scale) => update({ sub_scale })}
          />
          {hasFile ? (
            <StepperRow
              label="Delay for this video"
              value={subDelay}
              min={-60}
              max={60}
              step={0.1}
              format={signedSeconds}
              onChange={(next) => {
                usePlayerStore.setState({ subDelay: next });
                void setSubDelay(next).catch(() => {});
              }}
            />
          ) : null}
        </Section>

        <Section title="System">
          <DefaultPlayerRow open={open} />
        </Section>

        {settings.saveError ? (
          <p role="alert" className="mt-2 px-1 text-[11px] text-control">
            {settings.saveError}
          </p>
        ) : null}
      </div>
    </Glass>
  );
}
