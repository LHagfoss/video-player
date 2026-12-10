import { useUiStore } from "../state/ui";
import { Glass } from "./Glass";

export function HudPill() {
  const hud = useUiStore((s) => s.hud);
  if (!hud) return null;

  return (
    <div className="pointer-events-none fixed top-14 left-6 z-30">
      <Glass
        glassId="hud"
        radius={16}
        visible={hud.visible}
        className={`hud-glass min-w-[144px] px-4 py-2.5 ${hud.visible ? "" : "hud-hidden"}`}
      >
        <div className="text-[22px] font-medium leading-[1.15] tracking-[-0.02em] text-control-hover/90">
          {hud.title}
        </div>
        {hud.subtitle ? (
          <div className="mt-0.5 text-[13px] font-medium tabular-nums text-fg-muted">
            {hud.subtitle}
          </div>
        ) : null}
        {hud.progress !== undefined ? (
          <div className="mt-2 h-[3px] overflow-hidden rounded-full bg-track">
            <div
              className="h-full origin-left rounded-full bg-control-hover transition-transform duration-150 ease-[var(--ease-snappy)]"
              style={{ transform: `scaleX(${hud.progress})` }}
            />
          </div>
        ) : null}
      </Glass>
    </div>
  );
}
