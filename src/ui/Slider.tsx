import type { CSSProperties } from "react";
import { haptic } from "../lib/haptics";

interface SliderProps {
  label: string;
  value: number;
  min: number;
  max: number;
  step: number;
  /** The value taps the trackpad here, and a double-click returns to it. */
  normal: number;
  format: (value: number) => string;
  onChange: (value: number) => void;
}

/** A slider whose knob pops out when pointed at, with its value beside it. */
export function Slider({ label, value, min, max, step, normal, format, onChange }: SliderProps) {
  const at = (v: number) => (v - min) / (max - min);
  return (
    <div className="flex min-w-0 items-center gap-3">
      <span
        className="pop-range"
        style={{ "--at": at(value), "--normal": at(normal) } as CSSProperties}
      >
        <input
          type="range"
          aria-label={label}
          aria-valuetext={format(value)}
          title="Double-click to reset"
          min={min}
          max={max}
          step={step}
          value={value}
          onChange={(e) => {
            const next = Number(e.target.value);
            if (next === normal || next === min || next === max) haptic("snap");
            onChange(next);
          }}
          onDoubleClick={() => onChange(normal)}
        />
      </span>
      <output className="w-11 shrink-0 text-right text-[12px] text-control tabular-nums">
        {format(value)}
      </output>
    </div>
  );
}
