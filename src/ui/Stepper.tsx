import { Minus, Plus } from "lucide-react";

export const EASE = "transition duration-300 ease-[var(--ease-spring)]";
export const STEP_BTN = `grid size-6 place-items-center rounded-full text-control ${EASE} hover:bg-fill-strong hover:text-control-hover active:scale-[0.82] disabled:pointer-events-none disabled:opacity-30`;

export const signedSeconds = (v: number) => `${v > 0 ? "+" : ""}${v.toFixed(1)}s`;

export interface StepperProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  format: (value: number) => string;
  onChange: (value: number) => void;
}

/** Moves one step, rounding away float drift (0.1 + 0.2). */
export function stepped({ value, min, max, step }: StepperProps, direction: 1 | -1): number {
  const next = Math.round((value + step * direction) * 100) / 100;
  return Math.min(max, Math.max(min, next));
}

/** A value between − and + buttons. */
export function Stepper(props: StepperProps & { tabIndex?: number }) {
  const { label, value, min, max, format, onChange, tabIndex } = props;
  return (
    <div className="flex items-center rounded-full bg-fill-subtle p-0.5">
      <button
        type="button"
        tabIndex={tabIndex}
        aria-label={`${label}: less`}
        disabled={value <= min}
        onClick={() => onChange(stepped(props, -1))}
        className={STEP_BTN}
      >
        <Minus className="size-3" strokeWidth={2.2} />
      </button>
      <output className="w-12 text-center text-[12px] tabular-nums">{format(value)}</output>
      <button
        type="button"
        tabIndex={tabIndex}
        aria-label={`${label}: more`}
        disabled={value >= max}
        onClick={() => onChange(stepped(props, 1))}
        className={STEP_BTN}
      >
        <Plus className="size-3" strokeWidth={2.2} />
      </button>
    </div>
  );
}
