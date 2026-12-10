import { type HTMLAttributes, type ReactNode, useEffect, useRef } from "react";
import { registerGlass, syncGlassNow, unregisterGlass } from "../lib/glassRegistry";

interface GlassProps extends HTMLAttributes<HTMLDivElement> {
  glassId: string;
  radius: number;
  visible: boolean;
  children: ReactNode;
}

/**
 * Native-blurred glass surface.
 * Reports its rect, radius, and animated opacity to Rust (NSVisualEffectView on macOS)
 * and renders only the translucent tint + 1px inner highlight. Never uses CSS backdrop-filter.
 */
export function Glass({
  glassId,
  radius,
  visible,
  className = "",
  style,
  children,
  ...rest
}: GlassProps) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const el = ref.current;
    if (!el) return;

    registerGlass(glassId, el, radius, visible);

    const ro = new ResizeObserver(() => {
      syncGlassNow();
    });
    ro.observe(el);

    return () => {
      ro.disconnect();
      unregisterGlass(glassId);
    };
  }, [glassId, radius, visible]);

  return (
    <div
      ref={ref}
      data-visible={visible}
      className={`bg-glass-tint shadow-[0_14px_38px_rgba(0,0,0,0.42)] ${className}`}
      style={{ borderRadius: `${radius}px`, ...style }}
      {...rest}
    >
      {children}
    </div>
  );
}
