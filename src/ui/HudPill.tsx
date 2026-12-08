import { useUiStore } from "../state/ui";
import { Glass } from "./Glass";

export function HudPill() {
  const hud = useUiStore((s) => s.hud);
  if (!hud) return null;

  return (
    <div className="pointer-events-none fixed top-14 left-6 z-30">
      <Glass
        glassId="hud"
        radius={20}
        visible={hud.visible}
        className={`min-w-[152px] px-5 py-3 transition-[opacity,transform] duration-200 ease-[cubic-bezier(0.16,1,0.3,1)] ${
          hud.visible
            ? "translate-y-0 scale-100 opacity-100"
            : "-translate-y-1 scale-[0.97] opacity-0"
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
