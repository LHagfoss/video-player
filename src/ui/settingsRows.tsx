import type { ReactNode } from "react";
import { EASE } from "./Stepper";

/** A titled group of rows. */
export function Group({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <section className="mb-4 last:mb-0">
      {title ? <h3 className="mb-1.5 px-3 text-[11px] font-medium text-control">{title}</h3> : null}
      <div className="divide-y divide-fill-subtle rounded-[12px] bg-fill-subtle">{children}</div>
    </section>
  );
}

export function Row(props: { label: string; hint?: string; children: ReactNode }) {
  const { label, hint, children } = props;
  return (
    <div className="flex min-h-11 items-center justify-between gap-4 px-3 py-1.5 text-[13px] text-control-hover">
      <span className="min-w-0">
        {label}
        {hint ? <span className="block text-[11px] leading-4 text-control">{hint}</span> : null}
      </span>
      {children}
    </div>
  );
}

export function SwitchRow(props: {
  label: string;
  hint?: string;
  on: boolean;
  onChange: (on: boolean) => void;
}) {
  const { label, hint, on, onChange } = props;
  return (
    <Row label={label} hint={hint}>
      <button
        type="button"
        role="switch"
        aria-label={label}
        aria-checked={on}
        onClick={() => onChange(!on)}
        className={`group h-[22px] w-[38px] shrink-0 rounded-full p-0.5 ${EASE} ${on ? "bg-track-fill" : "bg-track"}`}
      >
        <span
          className={`block h-[18px] w-[18px] rounded-full bg-knob shadow-[var(--shadow-knob)] transition-[translate,width] duration-300 ease-[var(--ease-spring)] group-active:w-[21px] ${
            on ? "translate-x-4 group-active:translate-x-[13px]" : ""
          }`}
        />
      </button>
    </Row>
  );
}
