import { Minus, Plus, X } from "lucide-react";
import { type ReactNode, useEffect, useRef, useState } from "react";
import { isDefaultPlayer, makeDefaultPlayer, setSubDelay } from "../ipc/settings";
import { usePlayerStore } from "../state/player";
import { useSettingsStore } from "../state/settings";
import { useUiStore } from "../state/ui";
import { Glass } from "./Glass";

const EASE = "transition duration-150 ease-[var(--ease-snappy)]";
const STEP_BTN = `grid size-6 place-items-center rounded-full text-control ${EASE} hover:bg-fill-strong hover:text-control-hover active:scale-90 disabled:pointer-events-none disabled:opacity-30`;
const SEEK_STEPS = [5, 10, 15, 30];

const percent = (v: number) => `${Math.round(v * 100)}%`;
const signedSeconds = (v: number) => `${v > 0 ? "+" : ""}${v.toFixed(1)}s`;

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

function StepperRow(props: {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  format: (value: number) => string;
  onChange: (value: number) => void;
}) {
  const { label, value, min, max, step, format, onChange } = props;
  const move = (delta: number) => {
    // Round away float drift (0.1 + 0.2) before it reaches the file.
    const next = Math.round((value + delta) * 100) / 100;
    onChange(Math.min(max, Math.max(min, next)));
  };
  return (
    <Row label={label}>
      <div className="flex items-center rounded-full bg-fill-subtle p-0.5">
        <button
          type="button"
          aria-label={`${label}: less`}
          disabled={value <= min}
          onClick={() => move(-step)}
          className={STEP_BTN}
        >
          <Minus className="size-3" strokeWidth={2.2} />
        </button>
        <output className="w-12 text-center text-[12px] tabular-nums">{format(value)}</output>
        <button
          type="button"
          aria-label={`${label}: more`}
          disabled={value >= max}
          onClick={() => move(step)}
          className={STEP_BTN}
        >
          <Plus className="size-3" strokeWidth={2.2} />
        </button>
      </div>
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
      className={`fixed top-12 right-4 z-30 w-[312px] transition-opacity duration-200 ease-[var(--ease-snappy)] starting:opacity-0 ${
        open ? "opacity-100" : "pointer-events-none opacity-0"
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
