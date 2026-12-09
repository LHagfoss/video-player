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
        className={`min-w-[144px] px-4 py-2.5 transition-opacity duration-200 ease-[var(--ease-snappy)] ${
          hud.visible ? "opacity-100" : "opacity-0"
        }`}
      >
        <div className="text-[22px] font-medium leading-[1.15] tracking-[-0.02em] text-control-hover/90">
          {hud.title}
        </div>
        {hud.subtitle ? (
          <div className="mt-0.5 text-[13px] font-medium tabular-nums text-fg-muted">
            {hud.subtitle}
          </div>
        ) : null}
      </Glass>
    </div>
  );
}
